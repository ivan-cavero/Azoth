//! The client map's data: the 612k-candidate function sweep and the named entries, read
//! from disk and rebuilt only when their source files change. The function sweep's own
//! jsonl is parsed once into a compact on-disk cache (`.azoth/`, git-ignored) so a restart
//! of the site does not re-read 126 MB before the first `/map` request can answer.

use crate::Failure;
use serde::Deserialize;
use serde_json::Value;
use std::{collections::BTreeMap, fs, io::Write as _, path::Path, time::UNIX_EPOCH};

/// The whole-image sweep, local only: see `reverse/client-map/README.md`.
pub(crate) const FUNCTIONS_JSONL: &str = ".azoth/client-map/functions.jsonl";
/// The named inventory this map's second mode shows.
pub(crate) const ENTRIES_JSONL: &str = "research/atlas/map/entries.jsonl";
/// What is known about each entry, including a handful of raw sweep addresses.
pub(crate) const NOTES_JSONL: &str = "research/atlas/map/notes.jsonl";
/// The curated, confirmed functions that give some sweep candidates a name.
const CLIENT_FUNCTIONS_JSON: &str = "research/atlas/client-functions.json";

const CACHE_PATH: &str = ".azoth/client-map/functions.map-cache";
const CACHE_MAGIC: &[u8; 8] = b"EFMAPC1\0";

/// The size and modification time of one file, cheap to read and compare.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Stamp {
    bytes: u64,
    modified_secs: i64,
}

impl Stamp {
    pub(crate) fn read(path: &Path) -> Option<Self> {
        let metadata = fs::metadata(path).ok()?;
        let modified = metadata.modified().ok()?;
        let modified_secs = modified
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        Some(Self {
            bytes: metadata.len(),
            // Only ever compared to another reading of the same clock.
            modified_secs: modified_secs.cast_signed(),
        })
    }

    /// A short token safe in a URL and stable only while the file does not change, so a
    /// browser can cache the bytes at that URL for as long as it likes.
    pub(crate) fn token(self) -> String {
        format!("{:x}-{:x}", self.bytes, self.modified_secs)
    }
}

/// How well a function sweep candidate's body is understood.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Body {
    /// Zword could not decompile all of it.
    Partial,
    /// Fully decompiled; the area and state above still speak to its meaning, not this.
    Complete,
}

/// One candidate function start from the whole-image sweep.
#[derive(Debug, Clone)]
pub(crate) struct FunctionRecord {
    pub(crate) va: u64,
    pub(crate) size: u32,
    pub(crate) area: u16,
    /// A real function start, confirmed by the executable's own `.pdata`.
    pub(crate) pdata: bool,
    pub(crate) body: Body,
    /// 1 (most useful) to 5 (`unsorted`/`engine`/`library`/`shared-helper`, or not a real start).
    pub(crate) priority: u8,
    pub(crate) callers: u32,
    /// Why `map functions build` put it in its area.
    pub(crate) reason: Box<str>,
}

/// A curated, named function, or a sweep candidate a note already explains a little.
#[derive(Debug, Clone, Default)]
pub(crate) struct KnownFunction {
    pub(crate) name: Option<String>,
    /// The first line of a `function:0x<va>` note's `what`, if one exists.
    pub(crate) note: Option<String>,
}

/// The function sweep, indexed for the map: every record, and the small set this project
/// has actually put a name or a note to.
#[derive(Debug, Default)]
pub(crate) struct FunctionsIndex {
    pub(crate) areas: Vec<String>,
    /// Sorted by `va`.
    pub(crate) records: Vec<FunctionRecord>,
    /// The 13-byte-per-record binary this index's `wire` endpoint sends as-is.
    pub(crate) wire: Vec<u8>,
    pub(crate) known: BTreeMap<u64, KnownFunction>,
    pub(crate) stamp: Stamp,
}

fn area_id(areas: &mut Vec<String>, name: &str) -> u16 {
    if let Some(at) = areas.iter().position(|known| known == name) {
        return at as u16;
    }
    areas.push(name.to_owned());
    (areas.len() - 1) as u16
}

#[derive(Deserialize)]
struct RawFunction {
    va: String,
    end: String,
    status: String,
    pdata: bool,
    area: String,
    reason: String,
    priority: u8,
    callers: u32,
}

fn hex_address(text: &str) -> Option<u64> {
    u64::from_str_radix(text.strip_prefix("0x")?, 16).ok()
}

/// Builds the 13 bytes one record sends to the browser: `va`(8) `size`(2, clamped)
/// `area`(1, clamped) `flags`(1: bit0 pdata, bits1-2 body, bits3-5 priority) `callers`(1,
/// clamped, 255 means "255 or more").
fn wire_record(record: &FunctionRecord) -> [u8; 13] {
    let mut bytes = [0u8; 13];
    bytes[0..8].copy_from_slice(&record.va.to_le_bytes());
    bytes[8..10].copy_from_slice(&u16::try_from(record.size).unwrap_or(u16::MAX).to_le_bytes());
    bytes[10] = u8::try_from(record.area).unwrap_or(u8::MAX);
    let body = match record.body {
        Body::Partial => 1u8,
        Body::Complete => 2,
    };
    bytes[11] = u8::from(record.pdata) | (body << 1) | (record.priority.min(7) << 3);
    bytes[12] = u8::try_from(record.callers).unwrap_or(u8::MAX);
    bytes
}

impl FunctionsIndex {
    /// `None` when the sweep has not been built on this computer yet (requirement 7:
    /// the map still works, with the named entries and a note on how to make the file).
    pub(crate) fn load(root: &Path) -> Result<Option<Self>, Failure> {
        let path = root.join(FUNCTIONS_JSONL);
        let Some(stamp) = Stamp::read(&path) else {
            return Ok(None);
        };
        let cache_path = root.join(CACHE_PATH);
        if let Some(mut cached) = read_cache(&cache_path, stamp)? {
            cached.known = load_known(root)?;
            return Ok(Some(cached));
        }
        let mut index = Self::parse(&path, stamp)?;
        write_cache(&cache_path, &index)?;
        index.known = load_known(root)?;
        Ok(Some(index))
    }

    fn parse(path: &Path, stamp: Stamp) -> Result<Self, Failure> {
        let cannot = |error: std::io::Error| {
            Failure::new(format!("cannot read {}: {error}", path.display()))
        };
        let text = fs::read_to_string(path).map_err(cannot)?;
        let mut areas = Vec::new();
        let mut records = Vec::with_capacity(text.lines().count());
        for (number, line) in text.lines().enumerate() {
            if line.is_empty() {
                continue;
            }
            let raw: RawFunction = serde_json::from_str(line).map_err(|error| {
                Failure::new(format!("{}:{}: {error}", path.display(), number + 1))
            })?;
            let va = hex_address(&raw.va).ok_or_else(|| {
                Failure::new(format!("{}:{}: bad va", path.display(), number + 1))
            })?;
            let end = hex_address(&raw.end).unwrap_or(va);
            records.push(FunctionRecord {
                va,
                size: u32::try_from(end.saturating_sub(va)).unwrap_or(u32::MAX),
                area: area_id(&mut areas, &raw.area),
                pdata: raw.pdata,
                body: if raw.status == "complete" {
                    Body::Complete
                } else {
                    Body::Partial
                },
                priority: raw.priority,
                callers: raw.callers,
                reason: raw.reason.into_boxed_str(),
            });
        }
        records.sort_by_key(|record| record.va);
        let wire = records.iter().flat_map(wire_record).collect();
        Ok(Self {
            areas,
            records,
            wire,
            known: BTreeMap::new(),
            stamp,
        })
    }

    pub(crate) fn find(&self, va: u64) -> Option<&FunctionRecord> {
        self.records
            .binary_search_by_key(&va, |record| record.va)
            .ok()
            .map(|at| &self.records[at])
    }

    /// The function immediately before and after this one, by address.
    pub(crate) fn neighbours(&self, va: u64) -> (Option<&FunctionRecord>, Option<&FunctionRecord>) {
        match self.records.binary_search_by_key(&va, |record| record.va) {
            Ok(at) => (
                at.checked_sub(1).map(|at| &self.records[at]),
                self.records.get(at + 1),
            ),
            Err(at) => (
                at.checked_sub(1).map(|at| &self.records[at]),
                self.records.get(at),
            ),
        }
    }
}

/// The client whose functions the sweep lists (SHA-256 of its stock executable).
const SWEPT_BUILD: &str = "30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033";

/// Reads `client-functions.json`'s named, located functions, and any note a background
/// agent already wrote for a bare sweep address (`function:0x<va>`).
fn load_known(root: &Path) -> Result<BTreeMap<u64, KnownFunction>, Failure> {
    let mut known: BTreeMap<u64, KnownFunction> = BTreeMap::new();
    if let Ok(text) = fs::read_to_string(root.join(CLIENT_FUNCTIONS_JSON)) {
        let landmarks: BTreeMap<String, Value> = serde_json::from_str(&text)
            .map_err(|error| Failure::new(format!("{CLIENT_FUNCTIONS_JSON}: {error}")))?;
        for (name, landmark) in &landmarks {
            let field = |key: &str| landmark.get(key).and_then(Value::as_str);
            // The file also keeps the functions of older clients, whose addresses mean nothing here.
            if field("build_sha256") != Some(SWEPT_BUILD) {
                continue;
            }
            // "0x1400" or "0x1400-0x1500": the start is what names the cell.
            let start = field("va").and_then(|va| va.split('-').next());
            if let Some(va) = start.and_then(hex_address) {
                let found = known.entry(va).or_default();
                found.name = Some(name.clone());
                found.note = field("what").and_then(first_line);
            }
        }
    }
    if let Ok(text) = fs::read_to_string(root.join(NOTES_JSONL)) {
        for line in text.lines().filter(|line| !line.is_empty()) {
            let Ok(note) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            let Some(id) = note.get("id").and_then(Value::as_str) else {
                continue;
            };
            let Some(va) = id.strip_prefix("function:").and_then(hex_address) else {
                continue;
            };
            if let Some(what) = note
                .get("what")
                .and_then(Value::as_str)
                .and_then(first_line)
            {
                known.entry(va).or_default().note = Some(what);
            }
        }
    }
    Ok(known)
}

fn first_line(text: &str) -> Option<String> {
    let line = text.lines().next()?.trim();
    (!line.is_empty()).then(|| line.to_owned())
}

/// A byte-at-a-time reader over a loaded cache file, so one short read fails cleanly
/// instead of panicking on a slice index.
struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let slice = self.bytes.get(self.at..self.at + count)?;
        self.at += count;
        Some(slice)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|bytes| bytes[0])
    }

    fn u16(&mut self) -> Option<u16> {
        self.take(2)
            .map(|bytes| u16::from_le_bytes(bytes.try_into().unwrap_or_default()))
    }

    fn u32(&mut self) -> Option<u32> {
        self.take(4)
            .map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap_or_default()))
    }

    fn u64(&mut self) -> Option<u64> {
        self.take(8)
            .map(|bytes| u64::from_le_bytes(bytes.try_into().unwrap_or_default()))
    }

    fn i64(&mut self) -> Option<i64> {
        self.u64().map(u64::cast_signed)
    }

    fn text(&mut self) -> Option<String> {
        let len = self.u16()?;
        let bytes = self.take(usize::from(len))?;
        String::from_utf8(bytes.to_vec()).ok()
    }
}

fn read_cache(path: &Path, stamp: Stamp) -> Result<Option<FunctionsIndex>, Failure> {
    let Ok(bytes) = fs::read(path) else {
        return Ok(None);
    };
    let mut cursor = Cursor::new(&bytes);
    let broken = || Failure::new("the function map cache is corrupt and will be rebuilt");
    if cursor.take(CACHE_MAGIC.len()) != Some(&CACHE_MAGIC[..]) {
        return Ok(None);
    }
    let cached_stamp = Stamp {
        bytes: cursor.u64().ok_or_else(broken)?,
        modified_secs: cursor.i64().ok_or_else(broken)?,
    };
    if cached_stamp != stamp {
        return Ok(None);
    }
    let area_count = cursor.u16().ok_or_else(broken)?;
    let areas = (0..area_count)
        .map(|_| cursor.text().ok_or_else(broken))
        .collect::<Result<Vec<_>, _>>()?;
    let record_count = cursor.u64().ok_or_else(broken)?;
    let mut records = Vec::with_capacity(record_count as usize);
    for _ in 0..record_count {
        let va = cursor.u64().ok_or_else(broken)?;
        let size = cursor.u32().ok_or_else(broken)?;
        let area = cursor.u16().ok_or_else(broken)?;
        let flags = cursor.u8().ok_or_else(broken)?;
        let priority = cursor.u8().ok_or_else(broken)?;
        let callers = cursor.u32().ok_or_else(broken)?;
        let reason = cursor.text().ok_or_else(broken)?;
        records.push(FunctionRecord {
            va,
            size,
            area,
            pdata: flags & 1 != 0,
            body: if flags & 0b10 != 0 {
                Body::Complete
            } else {
                Body::Partial
            },
            priority,
            callers,
            reason: reason.into_boxed_str(),
        });
    }
    let wire = records.iter().flat_map(wire_record).collect();
    Ok(Some(FunctionsIndex {
        areas,
        records,
        wire,
        known: BTreeMap::new(),
        stamp,
    }))
}

fn write_cache(path: &Path, index: &FunctionsIndex) -> Result<(), Failure> {
    let cannot =
        |error: std::io::Error| Failure::new(format!("cannot write {}: {error}", path.display()));
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(cannot)?;
    }
    let mut out = Vec::with_capacity(index.records.len() * 48 + 64);
    out.extend_from_slice(CACHE_MAGIC);
    out.extend_from_slice(&index.stamp.bytes.to_le_bytes());
    out.extend_from_slice(&(index.stamp.modified_secs as u64).to_le_bytes());
    out.extend_from_slice(
        &u16::try_from(index.areas.len())
            .unwrap_or(u16::MAX)
            .to_le_bytes(),
    );
    for area in &index.areas {
        out.extend_from_slice(&u16::try_from(area.len()).unwrap_or(u16::MAX).to_le_bytes());
        out.extend_from_slice(area.as_bytes());
    }
    out.extend_from_slice(&(index.records.len() as u64).to_le_bytes());
    for record in &index.records {
        out.extend_from_slice(&record.va.to_le_bytes());
        out.extend_from_slice(&record.size.to_le_bytes());
        out.extend_from_slice(&record.area.to_le_bytes());
        let body = u8::from(matches!(record.body, Body::Complete)) << 1;
        out.push(u8::from(record.pdata) | body);
        out.push(record.priority);
        out.extend_from_slice(&record.callers.to_le_bytes());
        out.extend_from_slice(
            &u16::try_from(record.reason.len())
                .unwrap_or(u16::MAX)
                .to_le_bytes(),
        );
        out.extend_from_slice(record.reason.as_bytes());
    }
    // A reader that crashes mid-write must still find yesterday's good cache.
    let temp = path.with_extension("tmp");
    fs::File::create(&temp)
        .and_then(|mut file| file.write_all(&out))
        .map_err(cannot)?;
    fs::rename(&temp, path).map_err(cannot)
}

/// How well one named entry is understood, as `research/atlas/map/README.md` defines it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum NoteState {
    Unseen,
    Read,
    Checked,
    Proven,
}

impl NoteState {
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Unseen => "unseen",
            Self::Read => "read",
            Self::Checked => "checked",
            Self::Proven => "proven",
        }
    }
}

/// One row of `research/atlas/map/entries.jsonl`, with its note's state if it has one.
#[derive(Debug, Clone)]
pub(crate) struct MapEntry {
    pub(crate) id: String,
    pub(crate) kind: String,
    pub(crate) name: String,
    pub(crate) area: String,
    pub(crate) state: NoteState,
    /// The first line of the note's `what`, empty when there is no note.
    pub(crate) summary: String,
}

/// The named inventory and what is known about it, kept as the two source files' own
/// parsed JSON so a detail page can show a note in full without a second file read.
#[derive(Debug, Default)]
pub(crate) struct EntriesIndex {
    pub(crate) entries: Vec<MapEntry>,
    pub(crate) raw_entries: BTreeMap<String, Value>,
    pub(crate) raw_notes: BTreeMap<String, Value>,
    pub(crate) stamp: (Stamp, Stamp),
}

fn read_jsonl(path: &Path) -> Result<BTreeMap<String, Value>, Failure> {
    let Ok(text) = fs::read_to_string(path) else {
        return Ok(BTreeMap::new());
    };
    text.lines()
        .filter(|line| !line.is_empty())
        .map(|line| {
            let value: Value = serde_json::from_str(line)
                .map_err(|error| Failure::new(format!("{}: {error}", path.display())))?;
            let id = value
                .get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| Failure::new(format!("{}: a row with no id", path.display())))?
                .to_owned();
            Ok((id, value))
        })
        .collect()
}

fn note_state(note: Option<&Value>) -> (NoteState, String) {
    let Some(note) = note else {
        return (NoteState::Unseen, String::new());
    };
    let state = match note.get("state").and_then(Value::as_str) {
        Some("proven") => NoteState::Proven,
        Some("checked") => NoteState::Checked,
        _ => NoteState::Read,
    };
    let what = note.get("what").and_then(Value::as_str).unwrap_or_default();
    (state, what.lines().next().unwrap_or_default().to_owned())
}

impl EntriesIndex {
    pub(crate) fn load(root: &Path) -> Result<Self, Failure> {
        let raw_entries = read_jsonl(&root.join(ENTRIES_JSONL))?;
        let raw_notes = read_jsonl(&root.join(NOTES_JSONL))?;
        let entries = raw_entries
            .values()
            .map(|entry| {
                let (state, summary) = note_state(
                    raw_notes.get(entry.get("id").and_then(Value::as_str).unwrap_or_default()),
                );
                MapEntry {
                    id: text_of(entry, "id"),
                    kind: text_of(entry, "kind"),
                    name: text_of(entry, "name"),
                    area: text_of(entry, "area"),
                    state,
                    summary,
                }
            })
            .collect();
        let stamp = (
            Stamp::read(&root.join(ENTRIES_JSONL)).unwrap_or_default(),
            Stamp::read(&root.join(NOTES_JSONL)).unwrap_or_default(),
        );
        Ok(Self {
            entries,
            raw_entries,
            raw_notes,
            stamp,
        })
    }

    /// A short token that changes exactly when either source file does.
    pub(crate) fn version(&self) -> String {
        format!("{}-{}", self.stamp.0.token(), self.stamp.1.token())
    }
}

fn text_of(value: &Value, field: &str) -> String {
    value
        .get(field)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A small, disposable folder shaped like the repository root the map index reads.
    struct Scratch(std::path::PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!(
                "everfall-intranet-map-{name}-{}",
                std::process::id()
            ));
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        fn write(&self, path: &str, text: &str) {
            let full = self.0.join(path);
            fs::create_dir_all(full.parent().unwrap()).unwrap();
            fs::write(full, text).unwrap();
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    #[test]
    fn an_address_needs_its_0x_and_only_hex_digits() {
        assert_eq!(hex_address("0x140001030"), Some(0x0001_4000_1030));
        assert_eq!(hex_address("140001030"), None);
        assert_eq!(hex_address("0xzz"), None);
    }

    #[test]
    fn a_wire_record_round_trips_through_its_own_bytes() {
        let record = FunctionRecord {
            va: 0x0001_4000_1030,
            size: 513,
            area: 3,
            pdata: true,
            body: Body::Complete,
            priority: 2,
            callers: 9,
            reason: "anchor".into(),
        };
        let bytes = wire_record(&record);
        assert_eq!(
            u64::from_le_bytes(bytes[0..8].try_into().unwrap()),
            record.va
        );
        assert_eq!(u16::from_le_bytes(bytes[8..10].try_into().unwrap()), 513);
        assert_eq!(bytes[10], 3);
        let flags = bytes[11];
        assert_eq!(flags & 1, 1, "pdata bit");
        assert_eq!((flags >> 1) & 3, 2, "body bits say complete");
        assert_eq!((flags >> 3) & 7, 2, "priority bits");
        assert_eq!(bytes[12], 9);
    }

    #[test]
    fn a_wire_record_clamps_what_does_not_fit_in_its_byte() {
        let record = FunctionRecord {
            va: 0,
            size: u32::MAX,
            area: 1000,
            pdata: false,
            body: Body::Partial,
            priority: 200,
            callers: 1000,
            reason: String::new().into_boxed_str(),
        };
        let bytes = wire_record(&record);
        assert_eq!(
            u16::from_le_bytes(bytes[8..10].try_into().unwrap()),
            u16::MAX
        );
        assert_eq!(bytes[10], u8::MAX, "area clamps to the wire byte");
        assert_eq!((bytes[11] >> 3) & 7, 7, "priority clamps to 3 bits");
        assert_eq!(bytes[12], u8::MAX, "255 means 255 or more callers");
    }

    #[test]
    fn the_sweep_is_found_by_address_and_knows_its_neighbours() {
        let scratch = Scratch::new("sweep");
        scratch.write(
            ".azoth/client-map/functions.jsonl",
            "{\"va\":\"0x100\",\"end\":\"0x120\",\"status\":\"complete\",\"pdata\":true,\
             \"area\":\"combat\",\"reason\":\"anchor\",\"priority\":1,\"callers\":2}\n\
             {\"va\":\"0x200\",\"end\":\"0x210\",\"status\":\"partial\",\"pdata\":false,\
             \"area\":\"combat\",\"reason\":\"no anchor\",\"priority\":5,\"callers\":0}\n\
             {\"va\":\"0x300\",\"end\":\"0x310\",\"status\":\"partial\",\"pdata\":true,\
             \"area\":\"movement\",\"reason\":\"string match\",\"priority\":3,\"callers\":1}\n",
        );
        let index = FunctionsIndex::load(&scratch.0).unwrap().unwrap();
        assert_eq!(index.records.len(), 3);
        assert_eq!(
            index.areas,
            vec!["combat".to_owned(), "movement".to_owned()]
        );
        assert_eq!(index.wire.len(), 3 * 13);

        let middle = index.find(0x200).unwrap();
        assert_eq!(middle.area, 0);
        assert!(index.find(0x999).is_none());

        let (before, after) = index.neighbours(0x200);
        assert_eq!(before.unwrap().va, 0x100);
        assert_eq!(after.unwrap().va, 0x300);
    }

    #[test]
    fn a_missing_sweep_is_none_not_an_error() {
        let scratch = Scratch::new("missing");
        assert!(FunctionsIndex::load(&scratch.0).unwrap().is_none());
    }

    #[test]
    fn the_cache_is_reused_until_the_source_changes() {
        let scratch = Scratch::new("cache");
        scratch.write(
            ".azoth/client-map/functions.jsonl",
            "{\"va\":\"0x100\",\"end\":\"0x120\",\"status\":\"complete\",\"pdata\":true,\
             \"area\":\"combat\",\"reason\":\"anchor\",\"priority\":1,\"callers\":2}\n",
        );
        let first = FunctionsIndex::load(&scratch.0).unwrap().unwrap();
        assert!(
            scratch.0.join(CACHE_PATH).is_file(),
            "a cache file was written"
        );
        let second = FunctionsIndex::load(&scratch.0).unwrap().unwrap();
        assert_eq!(first.wire, second.wire);
        assert_eq!(second.records.len(), 1);
    }

    #[test]
    fn a_note_on_a_bare_address_names_a_sweep_candidate() {
        let scratch = Scratch::new("known");
        scratch.write(
            "research/atlas/map/notes.jsonl",
            "{\"id\":\"function:0x140001030\",\"what\":\"Builds the camera matrix.\\nMore here.\",\"state\":\"proven\"}\n",
        );
        let known = load_known(&scratch.0).unwrap();
        let entry = known.get(&0x0001_4000_1030).unwrap();
        assert_eq!(entry.note.as_deref(), Some("Builds the camera matrix."));
        assert_eq!(entry.name, None);
    }

    #[test]
    fn a_named_function_counts_only_for_the_client_that_was_swept() {
        let scratch = Scratch::new("named");
        scratch.write(
            CLIENT_FUNCTIONS_JSON,
            &format!(
                "{{\"_comment\":\"text\",\
                 \"now\":{{\"va\":\"0x140001030\",\"build_sha256\":\"{SWEPT_BUILD}\",\"what\":\"Reads.\"}},\
                 \"old\":{{\"va\":\"0x140002000\",\"build_sha256\":\"8654\",\"what\":\"Old.\"}}}}"
            ),
        );
        let known = load_known(&scratch.0).unwrap();
        assert_eq!(known.len(), 1);
        assert_eq!(known[&0x0001_4000_1030].name.as_deref(), Some("now"));
        assert_eq!(known[&0x0001_4000_1030].note.as_deref(), Some("Reads."));
    }

    #[test]
    fn a_notes_state_reads_as_the_readme_defines_it() {
        let proven = serde_json::json!({"state": "proven", "what": "a\nb"});
        let checked = serde_json::json!({"state": "checked", "what": "c"});
        let read = serde_json::json!({"what": "d"});
        assert_eq!(
            note_state(Some(&proven)),
            (NoteState::Proven, "a".to_owned())
        );
        assert_eq!(
            note_state(Some(&checked)),
            (NoteState::Checked, "c".to_owned())
        );
        assert_eq!(note_state(Some(&read)), (NoteState::Read, "d".to_owned()));
        assert_eq!(note_state(None), (NoteState::Unseen, String::new()));
    }

    #[test]
    fn entries_carry_their_notes_state_and_summary() {
        let scratch = Scratch::new("entries");
        scratch.write(
            "research/atlas/map/entries.jsonl",
            "{\"id\":\"wire:1\",\"kind\":\"wire\",\"name\":\"Login\",\"area\":\"gateway-login\"}\n\
             {\"id\":\"wire:2\",\"kind\":\"wire\",\"name\":\"Unseen\",\"area\":\"combat\"}\n",
        );
        scratch.write(
            "research/atlas/map/notes.jsonl",
            "{\"id\":\"wire:1\",\"state\":\"checked\",\"what\":\"Starts a session.\"}\n",
        );
        let index = EntriesIndex::load(&scratch.0).unwrap();
        assert_eq!(index.entries.len(), 2);
        let login = index
            .entries
            .iter()
            .find(|entry| entry.id == "wire:1")
            .unwrap();
        assert_eq!(login.state, NoteState::Checked);
        assert_eq!(login.summary, "Starts a session.");
        let unseen = index
            .entries
            .iter()
            .find(|entry| entry.id == "wire:2")
            .unwrap();
        assert_eq!(unseen.state, NoteState::Unseen);
        assert_eq!(unseen.summary, "");
    }

    #[test]
    fn map_data_still_loads_entries_without_a_sweep() {
        let scratch = Scratch::new("mapdata");
        scratch.write(
            "research/atlas/map/entries.jsonl",
            "{\"id\":\"wire:1\",\"kind\":\"wire\",\"name\":\"Login\",\"area\":\"gateway-login\"}\n",
        );
        let data = MapData::load(&scratch.0).unwrap();
        assert!(data.functions.is_none());
        assert_eq!(data.entries.entries.len(), 1);
    }
}

/// Everything `/map` shows: the function sweep, when this computer has built one, and
/// the named entries, which always load.
#[derive(Debug, Default)]
pub(crate) struct MapData {
    pub(crate) functions: Option<FunctionsIndex>,
    pub(crate) entries: EntriesIndex,
}

impl MapData {
    pub(crate) fn load(root: &Path) -> Result<Self, Failure> {
        Ok(Self {
            functions: FunctionsIndex::load(root)?,
            entries: EntriesIndex::load(root)?,
        })
    }

    /// The stamps that decide whether `Site` must call `load` again.
    pub(crate) fn stamps(root: &Path) -> (Option<Stamp>, (Stamp, Stamp)) {
        (
            Stamp::read(&root.join(FUNCTIONS_JSONL)),
            (
                Stamp::read(&root.join(ENTRIES_JSONL)).unwrap_or_default(),
                Stamp::read(&root.join(NOTES_JSONL)).unwrap_or_default(),
            ),
        )
    }
}
