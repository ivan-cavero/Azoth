//! Read PAK central directories directly; build summary, stats, find and selftest.
//!
//! No SQLite index: every query scans `.pak` central directories. Measured
//! baseline 2026-10-01: 123 paks, 1,413,205 entries, methods 0/8/15. Current
//! install measured 2026-12-23: 123 paks, 1,414,367 entries (methods 0:
//! 90,982, 8: 583, 15: 1,322,802; SharedDataStrm-part12/13 are bare EOCD
//! archives). Disk only; never touches a running process.

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Instant;

use sha2::{Digest, Sha256};

use crate::error::{Error, Result};
use crate::paths;
use crate::pyjson::{self, Json};
use crate::util;
use crate::zip::{self, ZipEntry};

/// Current-install baseline pinned by selftest.
pub(crate) const BASELINE_ENTRIES: u64 = 1_414_367;
/// PAK count including the two empty archives.
pub(crate) const BASELINE_PAKS: usize = 123;
/// Empty PAK archives.
pub(crate) const BASELINE_EMPTY_PAKS: usize = 2;
/// Method histogram pinned by selftest.
pub(crate) const BASELINE_METHODS: [(u16, u64); 3] = [(0, 90_982), (8, 583), (15, 1_322_802)];

/// One PAK file and its assets-relative name.
#[derive(Debug, Clone)]
pub(crate) struct PakFile {
    /// Absolute or root-relative path.
    pub(crate) path: PathBuf,
    /// Display name relative to the assets directory.
    pub(crate) rel: String,
}

/// Sorted PAK files under `assets`.
pub(crate) fn pak_files(assets: &Path) -> Result<Vec<PakFile>> {
    let mut out = Vec::new();
    for path in paths::list_paks(assets)? {
        let rel = paths::pak_relative(assets, &path);
        out.push(PakFile { path, rel });
    }
    Ok(out)
}

/// Visit every central-directory entry in PAK order; return false to stop.
pub(crate) fn for_each_entry<F>(assets: &Path, mut visit: F) -> Result<()>
where
    F: FnMut(&str, &ZipEntry) -> Result<bool>,
{
    for pak in pak_files(assets)? {
        let entries = zip::read_central_directory(&pak.path)?;
        for entry in &entries {
            if !visit(&pak.rel, entry)? {
                return Ok(());
            }
        }
    }
    Ok(())
}

fn extension(filename: &str) -> String {
    let base = filename.rsplit(['/', '\\']).next().unwrap_or(filename);
    let suffix = match base.rfind('.') {
        Some(index) if index > 0 && index + 1 < base.len() => &base[index + 1..],
        _ => "",
    };
    let lower = suffix.to_lowercase();
    if lower.is_empty() {
        "(none)".to_owned()
    } else {
        lower
    }
}

/// First `length` hex characters of the executable SHA-256, or None if missing.
pub(crate) fn exe_sha256_prefix(exe: &Path, length: usize) -> Option<String> {
    let mut file = File::open(exe).ok()?;
    let mut digest = Sha256::new();
    let mut buffer = vec![0u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer).ok()?;
        if read == 0 {
            break;
        }
        digest.update(&buffer[..read]);
    }
    Some(
        util::hex_lower(&digest.finalize())
            .chars()
            .take(length)
            .collect(),
    )
}

struct SummaryScan {
    methods: BTreeMap<u16, u64>,
    extensions: Vec<(String, u64)>,
    entries_per_pak: Vec<(String, u64)>,
    entries: u64,
}

fn scan_summary(assets: &Path) -> Result<SummaryScan> {
    let paks = pak_files(assets)?;
    let mut methods: BTreeMap<u16, u64> = BTreeMap::new();
    let mut extension_index: HashMap<String, usize> = HashMap::new();
    let mut extensions: Vec<(String, u64)> = Vec::new();
    let mut entries_per_pak = Vec::with_capacity(paks.len());
    let mut entries = 0u64;
    for pak in &paks {
        let directory = zip::read_central_directory(&pak.path)?;
        let count = directory.len() as u64;
        for entry in &directory {
            *methods.entry(entry.method).or_insert(0) += 1;
            let ext = extension(&entry.name);
            if let Some(&slot) = extension_index.get(&ext) {
                extensions[slot].1 += 1;
            } else {
                extension_index.insert(ext.clone(), extensions.len());
                extensions.push((ext, 1));
            }
        }
        entries += count;
        println!("  {}: {count} entries", pak.rel);
        entries_per_pak.push((pak.rel.clone(), count));
    }
    Ok(SummaryScan {
        methods,
        extensions,
        entries_per_pak,
        entries,
    })
}

fn build_summary(assets: &Path, exe: &Path) -> Result<Json> {
    let start = Instant::now();
    let paks = pak_files(assets)?;
    if paks.is_empty() {
        return Err(Error::invalid(format!(
            "no paks found under {}",
            assets.display()
        )));
    }
    let scan = scan_summary(assets)?;
    let elapsed = start.elapsed().as_secs_f64();
    let build_seconds = (elapsed * 10.0).round_ties_even() / 10.0;
    let mut top = scan.extensions;
    top.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    top.truncate(20);
    let summary = Json::object(vec![
        ("generated", Json::Str(util::today())),
        (
            "exe_sha256_prefix",
            Json::from(exe_sha256_prefix(exe, 16)),
        ),
        ("paks", Json::from(paks.len())),
        ("entries", Json::from(scan.entries)),
        (
            "methods",
            Json::Object(
                scan.methods
                    .iter()
                    .map(|(method, count)| (method.to_string(), Json::from(*count)))
                    .collect(),
            ),
        ),
        (
            "extensions_top20",
            Json::Object(
                top.into_iter()
                    .map(|(name, count)| (name, Json::from(count)))
                    .collect(),
            ),
        ),
        (
            "entries_per_pak",
            Json::Object(
                scan.entries_per_pak
                    .into_iter()
                    .map(|(name, count)| (name, Json::from(count)))
                    .collect(),
            ),
        ),
        ("build_seconds", Json::from(build_seconds)),
        (
            "note",
            Json::Str(
                "Central directories only. Full index at .azoth/cache/pak-index/pakindex.db (gitignored)."
                    .to_owned(),
            ),
        ),
    ]);
    Ok(summary)
}

fn build_command(out: Option<&str>) -> Result<i32> {
    let paths = paths::default_paths();
    let assets = paths::assets_dir(&paths);
    let start = Instant::now();
    let summary = build_summary(&assets, &paths.exe)?;
    let elapsed = start.elapsed().as_secs_f64();
    let target = out.map_or_else(
        || paths.research.join("derived").join("pak-summary.json"),
        PathBuf::from,
    );
    if let Some(parent) = target
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)?;
    }
    let text = pyjson::dumps_indent(&summary, 2, true);
    util::write_text(&target, &format!("{text}\n"))?;
    let entries = summary.get("entries").and_then(Json::as_u64).unwrap_or(0);
    let paks = summary.get("paks").and_then(Json::as_u64).unwrap_or(0);
    println!(
        "indexed {} entries across {paks} paks in {elapsed:.1}s",
        util::comma(entries)
    );
    println!("summary -> {}", target.display());
    Ok(0)
}

fn stats_command() -> Result<i32> {
    let paths = paths::default_paths();
    let assets = paths::assets_dir(&paths);
    let mut total = 0u64;
    let mut methods: BTreeMap<u16, u64> = BTreeMap::new();
    for_each_entry(&assets, |_pak, entry| {
        total += 1;
        *methods.entry(entry.method).or_insert(0) += 1;
        Ok(true)
    })?;
    println!("{} entries", util::comma(total));
    for (method, count) in methods {
        println!("  method {method}: {}", util::comma(count));
    }
    Ok(0)
}

fn sql_like(text: &str, pattern: &str) -> bool {
    let text: Vec<char> = text.chars().map(|c| c.to_ascii_lowercase()).collect();
    let pattern: Vec<char> = pattern.chars().map(|c| c.to_ascii_lowercase()).collect();
    let mut previous = vec![false; text.len() + 1];
    previous[0] = true;
    for &token in &pattern {
        let mut current = vec![false; text.len() + 1];
        if token == '%' {
            current[0] = previous[0];
            for index in 1..=text.len() {
                current[index] = previous[index] || current[index - 1];
            }
        } else {
            for index in 1..=text.len() {
                current[index] = previous[index - 1] && (token == '_' || token == text[index - 1]);
            }
        }
        previous = current;
    }
    previous[text.len()]
}

fn find_command(needle: &str, limit: usize) -> Result<i32> {
    let paths = paths::default_paths();
    let assets = paths::assets_dir(&paths);
    let pattern = format!("%{needle}%");
    let mut shown = 0usize;
    for_each_entry(&assets, |pak, entry| {
        if shown >= limit {
            return Ok(false);
        }
        if sql_like(&entry.name, &pattern) {
            println!(
                "{pak}::{} method={} {}->{} crc={:08x}",
                entry.name, entry.method, entry.csize, entry.usize, entry.crc
            );
            shown += 1;
            if shown >= limit {
                return Ok(false);
            }
        }
        Ok(true)
    })?;
    println!("{shown} shown (limit {limit})");
    Ok(0)
}

fn selftest() -> Result<i32> {
    let paths = paths::default_paths();
    let assets = paths::assets_dir(&paths);
    let paks = pak_files(&assets)?;
    let mut total = 0u64;
    let mut methods: BTreeMap<u16, u64> = BTreeMap::new();
    let mut non_empty_paks = 0usize;
    let mut has_method8 = false;
    for pak in &paks {
        let entries = zip::read_central_directory(&pak.path)?;
        if !entries.is_empty() {
            non_empty_paks += 1;
        }
        for entry in &entries {
            total += 1;
            *methods.entry(entry.method).or_insert(0) += 1;
            if entry.method == 8 {
                has_method8 = true;
            }
        }
    }
    let mut checks: Vec<(String, bool)> = Vec::new();
    checks.push((
        "total entries match baseline".to_owned(),
        total == BASELINE_ENTRIES,
    ));
    checks.push((
        "pak count matches baseline (total minus empty paks)".to_owned(),
        non_empty_paks == BASELINE_PAKS - BASELINE_EMPTY_PAKS && paks.len() == BASELINE_PAKS,
    ));
    let baseline: BTreeMap<u16, u64> = BASELINE_METHODS.into_iter().collect();
    checks.push((
        "method histogram matches baseline".to_owned(),
        methods == baseline,
    ));
    checks.push(("method-8 entries present".to_owned(), has_method8));
    let ok = checks.iter().all(|(_, value)| *value);
    for (name, value) in checks {
        println!("{} {name}", if value { "PASS" } else { "FAIL" });
    }
    let method_text: String = methods
        .iter()
        .map(|(method, count)| format!("{method}: {count}"))
        .collect::<Vec<_>>()
        .join(", ");
    println!(
        "selftest: {} ({} entries, {non_empty_paks} paks, methods {{{method_text}}})",
        if ok { "OK" } else { "FAIL" },
        util::comma(total)
    );
    Ok(i32::from(!ok))
}

const USAGE: &str = r"Usage:
    everfall-pak pak-index build [--out FILE]
    everfall-pak pak-index stats
    everfall-pak pak-index find <needle>
    everfall-pak pak-index selftest";

/// Run the `pak-index` command.
pub(crate) fn run(args: &[String]) -> i32 {
    let command = args.first().map_or("selftest", String::as_str);
    let result = match command {
        "build" => {
            let out = args
                .iter()
                .position(|arg| arg == "--out")
                .and_then(|index| args.get(index + 1))
                .map(String::as_str);
            build_command(out)
        }
        "stats" => stats_command(),
        "find" => find_command(args.get(1).map_or("", String::as_str), 40),
        "selftest" => selftest(),
        _ => {
            println!("{USAGE}");
            return 2;
        }
    };
    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;
    use sha2::{Digest, Sha256};

    fn expected_prefix(payload: &[u8]) -> String {
        let mut digest = Sha256::new();
        digest.update(payload);
        util::hex_lower(&digest.finalize())[..16].to_owned()
    }

    #[test]
    fn exe_prefix_reports_hash_of_the_file_it_is_given() {
        let temp = TempDir::new("pakindex-sha");
        let exe = temp.path().join("NewWorld.exe");
        let payload = b"not a real executable, but its hash is what matters";
        std::fs::write(&exe, payload).expect("write");
        assert_eq!(
            exe_sha256_prefix(&exe, 16).as_deref(),
            Some(expected_prefix(payload).as_str())
        );
    }

    #[test]
    fn two_different_files_give_different_prefixes() {
        let temp = TempDir::new("pakindex-diff");
        let a = temp.path().join("a.exe");
        let b = temp.path().join("b.exe");
        std::fs::write(&a, b"build one").expect("write");
        std::fs::write(&b, b"build two").expect("write");
        assert_ne!(exe_sha256_prefix(&a, 16), exe_sha256_prefix(&b, 16));
    }

    #[test]
    fn missing_file_does_not_claim_a_build() {
        let temp = TempDir::new("pakindex-missing");
        assert_eq!(exe_sha256_prefix(&temp.path().join("absent.exe"), 16), None);
    }

    #[test]
    fn sql_like_matches_case_insensitive_wildcards() {
        assert!(sql_like("Coatlicue/Textures/Rock.DDS", "%rock.dds"));
        assert!(sql_like("abc", "a_c"));
        assert!(!sql_like("abc", "a_d"));
        assert!(sql_like("", "%"));
        assert!(!sql_like("abc", "abcd"));
        assert!(sql_like("abcd", "ab%"));
    }

    #[test]
    fn extension_matches_path_suffix_rules() {
        assert_eq!(extension("objects/foo.dds.1a"), "1a");
        assert_eq!(extension("CoatlicueStrm.pak"), "pak");
        assert_eq!(extension("README"), "(none)");
        assert_eq!(extension("dir\\file.DDS"), "dds");
    }
}
