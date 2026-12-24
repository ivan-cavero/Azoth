//! Read, parse and re-serialize New World `LyShine` UI canvases (AZ `ObjectStream`).
//!
//! The container is AZ `ObjectStream` v3 (public O3DE format): 5-byte header
//! [u8 0][u32 BE 3], then elements: flags u8 (upper 5 bits; low 3 bits inline
//! value size or extra-size-field width), optional nameCrc u32 BE when 0x40,
//! optional version u8 when 0x80, always a 16-byte `AZ::Uuid` type id, optional
//! value when 0x10 (inline length < 8 or extra size field when 0x20 with width
//! 1, 2 or 4), child elements, and a 0x00 close byte. Every element including
//! leaves is closed by its own 0x00; the stream ends with one more 0x00 after
//! the root. Unnamed bytes are carried verbatim so untouched canvases
//! round-trip byte-for-byte.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::error::{Error, Result};
use crate::pakread;
use crate::pyjson::{self, Json};

const STREAM_TAG: u8 = 0;
const STREAM_VERSION: u32 = 3;
pub(crate) const VALUE_SIZE_MASK: u8 = 0x07;
pub(crate) const FLAG_HAS_VALUE: u8 = 1 << 4;
pub(crate) const FLAG_EXTRA_SIZE_FIELD: u8 = 1 << 5;
pub(crate) const FLAG_HAS_NAME: u8 = 1 << 6;
const FLAG_HAS_VERSION: u8 = 1 << 7;
const FLAG_ELEMENT_END: u8 = 0;
const MAX_DEPTH: usize = 512;

const SELFTEST_CANVASES: [(&str, &str, usize); 3] = [
    (
        "DataStrm-part3.pak",
        "lyshineui/benchmark/fpsscreen.dynamicuicanvas",
        7314,
    ),
    (
        "DataStrm-part3.pak",
        "lyshineui/_debug/fullscreenassert.dynamicuicanvas",
        8903,
    ),
    (
        "DataStrm-part3.pak",
        "lyshineui/buildbanner/buildbanner.dynamicuicanvas",
        10483,
    ),
];

/// One `ObjectStream` element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Element {
    /// Raw flags byte.
    pub(crate) flags: u8,
    /// Optional name CRC.
    pub(crate) name_crc: Option<u32>,
    /// Optional element version.
    pub(crate) version: Option<u8>,
    /// 16-byte type GUID.
    pub(crate) type_id: [u8; 16],
    /// Optional leaf value.
    pub(crate) value: Option<Vec<u8>>,
    /// Ordered children.
    pub(crate) children: Vec<Element>,
}

/// A parsed `ObjectStream` canvas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Canvas {
    /// Stream version (3).
    pub(crate) stream_version: u32,
    /// Root element.
    pub(crate) root: Element,
}

/// Format a 16-byte GUID as a lowercase dashed UUID.
pub(crate) fn uuid_string(bytes: &[u8; 16]) -> String {
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0],
        bytes[1],
        bytes[2],
        bytes[3],
        bytes[4],
        bytes[5],
        bytes[6],
        bytes[7],
        bytes[8],
        bytes[9],
        bytes[10],
        bytes[11],
        bytes[12],
        bytes[13],
        bytes[14],
        bytes[15]
    )
}

fn read_be(data: &[u8], offset: &mut usize, width: usize) -> Result<u32> {
    let end = offset
        .checked_add(width)
        .ok_or_else(|| Error::invalid("Canvas offset overflow"))?;
    let slice = data
        .get(*offset..end)
        .ok_or_else(|| Error::invalid("truncated stream: header field runs past the buffer"))?;
    *offset = end;
    let mut value = 0u32;
    for &byte in slice {
        value = (value << 8) | u32::from(byte);
    }
    Ok(value)
}

fn read_element(data: &[u8], offset: &mut usize, depth: usize) -> Result<Option<Element>> {
    if depth > MAX_DEPTH {
        return Err(Error::invalid(format!(
            "element nesting exceeds {MAX_DEPTH} levels"
        )));
    }
    if *offset >= data.len() {
        return Err(Error::invalid(
            "truncated stream: expected an element header",
        ));
    }
    let flags = data[*offset];
    *offset += 1;
    if flags == FLAG_ELEMENT_END {
        return Ok(None);
    }
    let name_crc = if flags & FLAG_HAS_NAME != 0 {
        Some(read_be(data, offset, 4)?)
    } else {
        None
    };
    let version = if flags & FLAG_HAS_VERSION != 0 {
        let slice = data
            .get(*offset..*offset + 1)
            .ok_or_else(|| Error::invalid("truncated stream: expected element version"))?;
        *offset += 1;
        Some(slice[0])
    } else {
        None
    };
    let uuid_end = offset
        .checked_add(16)
        .ok_or_else(|| Error::invalid("Canvas offset overflow"))?;
    let uuid_slice = data
        .get(*offset..uuid_end)
        .ok_or_else(|| Error::invalid("truncated stream: type id runs past the buffer"))?;
    let mut type_id = [0u8; 16];
    type_id.copy_from_slice(uuid_slice);
    *offset = uuid_end;
    let value = if flags & FLAG_HAS_VALUE != 0 {
        let size = if flags & FLAG_EXTRA_SIZE_FIELD != 0 {
            let width = usize::from(flags & VALUE_SIZE_MASK);
            if width != 1 && width != 2 && width != 4 {
                return Err(Error::invalid(format!("invalid size-field width {width}")));
            }
            read_be(data, offset, width)? as usize
        } else {
            usize::from(flags & VALUE_SIZE_MASK)
        };
        let end = offset
            .checked_add(size)
            .ok_or_else(|| Error::invalid("Canvas offset overflow"))?;
        let bytes = data
            .get(*offset..end)
            .ok_or_else(|| Error::invalid("truncated stream: value runs past the buffer"))?;
        *offset = end;
        Some(bytes.to_vec())
    } else {
        None
    };
    let mut children = Vec::new();
    while let Some(child) = read_element(data, offset, depth + 1)? {
        children.push(child);
    }
    Ok(Some(Element {
        flags,
        name_crc,
        version,
        type_id,
        value,
        children,
    }))
}

/// Parse a v3 AZ `ObjectStream` into its IR.
pub(crate) fn parse(data: &[u8]) -> Result<Canvas> {
    if data.len() < 5 {
        return Err(Error::invalid("stream too short for a 5-byte header"));
    }
    if data[0] != STREAM_TAG {
        return Err(Error::invalid(format!(
            "not a binary ObjectStream (tag byte 0x{:02x}, expected 0x00)",
            data[0]
        )));
    }
    let stream_version = u32::from_be_bytes([data[1], data[2], data[3], data[4]]);
    if stream_version != STREAM_VERSION {
        return Err(Error::invalid(format!(
            "unsupported ObjectStream version {stream_version} (only 3 is known)"
        )));
    }
    let mut offset = 5usize;
    let root = read_element(data, &mut offset, 1)?
        .ok_or_else(|| Error::invalid("stream has no root element"))?;
    if offset >= data.len() || data[offset] != FLAG_ELEMENT_END {
        return Err(Error::invalid(
            "missing the stream terminator after the root element",
        ));
    }
    offset += 1;
    if offset != data.len() {
        return Err(Error::invalid(format!(
            "trailing bytes after the stream terminator ({} left)",
            data.len() - offset
        )));
    }
    Ok(Canvas {
        stream_version,
        root,
    })
}

/// Recompute the value-size encoding for a value of `length` bytes.
pub(crate) fn value_size_encoding(flags: u8, length: usize) -> Result<(u8, Vec<u8>)> {
    let base = flags & !(FLAG_EXTRA_SIZE_FIELD | VALUE_SIZE_MASK);
    if length < 8 {
        return Ok((base | (length as u8), Vec::new()));
    }
    let width: u8 = if length < 0x100 {
        1
    } else if length < 0x10000 {
        2
    } else if length <= 0xffff_ffff {
        4
    } else {
        return Err(Error::invalid("value too large for ObjectStream"));
    };
    let bytes = match width {
        1 => vec![length as u8],
        2 => (length as u16).to_be_bytes().to_vec(),
        _ => (length as u32).to_be_bytes().to_vec(),
    };
    Ok((base | FLAG_EXTRA_SIZE_FIELD | width, bytes))
}

fn write_element(element: &Element, out: &mut Vec<u8>) -> Result<()> {
    let mut flags = element.flags;
    let value = element.value.as_deref();
    let mut size_prefix = Vec::new();
    if flags & FLAG_HAS_VALUE != 0 {
        let Some(value) = value else {
            return Err(Error::invalid("value flag set without value bytes"));
        };
        let (new_flags, prefix) = value_size_encoding(flags, value.len())?;
        flags = new_flags;
        size_prefix = prefix;
    }
    out.push(flags);
    if flags & FLAG_HAS_NAME != 0 {
        let crc = element
            .name_crc
            .ok_or_else(|| Error::invalid("name flag set without name_crc"))?;
        out.extend_from_slice(&crc.to_be_bytes());
    }
    if flags & FLAG_HAS_VERSION != 0 {
        let version = element
            .version
            .ok_or_else(|| Error::invalid("version flag set without version"))?;
        out.push(version);
    }
    out.extend_from_slice(&element.type_id);
    if flags & FLAG_HAS_VALUE != 0 {
        out.extend_from_slice(&size_prefix);
        if let Some(value) = value {
            out.extend_from_slice(value);
        }
    }
    for child in &element.children {
        write_element(child, out)?;
    }
    out.push(FLAG_ELEMENT_END);
    Ok(())
}

/// Re-serialize an IR back to bytes.
pub(crate) fn serialize(canvas: &Canvas) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    out.push(STREAM_TAG);
    out.extend_from_slice(&canvas.stream_version.to_be_bytes());
    write_element(&canvas.root, &mut out)?;
    out.push(FLAG_ELEMENT_END);
    Ok(out)
}

/// Total element count, root included.
pub(crate) fn count_elements(canvas: &Canvas) -> usize {
    fn walk(element: &Element) -> usize {
        1 + element.children.iter().map(walk).sum::<usize>()
    }
    walk(&canvas.root)
}

/// Compact JSON-friendly summary of the tree.
pub(crate) fn summarize(canvas: &Canvas) -> Json {
    let mut classes: BTreeMap<String, usize> = BTreeMap::new();
    let mut named = 0usize;
    let mut valued = 0usize;
    let mut max_depth = 0usize;
    fn walk(
        element: &Element,
        depth: usize,
        classes: &mut BTreeMap<String, usize>,
        named: &mut usize,
        valued: &mut usize,
        max_depth: &mut usize,
    ) {
        *max_depth = (*max_depth).max(depth);
        let key = uuid_string(&element.type_id);
        *classes.entry(key).or_insert(0) += 1;
        if element.name_crc.is_some() {
            *named += 1;
        }
        if element.value.is_some() {
            *valued += 1;
        }
        for child in &element.children {
            walk(child, depth + 1, classes, named, valued, max_depth);
        }
    }
    walk(
        &canvas.root,
        1,
        &mut classes,
        &mut named,
        &mut valued,
        &mut max_depth,
    );
    let mut class_items: Vec<(String, usize)> = classes.into_iter().collect();
    class_items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Json::object(vec![
        ("stream_version", Json::from(canvas.stream_version)),
        ("root_class", Json::Str(uuid_string(&canvas.root.type_id))),
        ("elements", Json::from(count_elements(canvas))),
        ("named", Json::from(named)),
        ("with_value", Json::from(valued)),
        ("max_depth", Json::from(max_depth)),
        (
            "classes",
            Json::Object(
                class_items
                    .into_iter()
                    .map(|(name, count)| (name, Json::from(count)))
                    .collect(),
            ),
        ),
    ])
}

/// IR as JSON-safe data.
pub(crate) fn to_jsonable(canvas: &Canvas) -> Json {
    fn convert(element: &Element) -> Json {
        Json::object(vec![
            ("flags", Json::from(u64::from(element.flags))),
            ("name_crc", Json::from(element.name_crc.map(u64::from))),
            ("version", Json::from(element.version.map(u64::from))),
            ("type_id", Json::Str(uuid_string(&element.type_id))),
            (
                "value",
                Json::from(element.value.as_deref().map(crate::util::hex_lower)),
            ),
            (
                "children",
                Json::Array(element.children.iter().map(convert).collect()),
            ),
        ])
    }
    Json::object(vec![
        ("stream_version", Json::from(canvas.stream_version)),
        ("root", convert(&canvas.root)),
    ])
}

fn cmd_read(pak: &str, entry: &str, out: Option<&str>, ir_out: Option<&str>) -> Result<i32> {
    let (data, _) = pakread::read_entry(pak, entry)?;
    let tree = parse(&data)?;
    let mut report = summarize(&tree);
    report.set("sha256", Json::Str(pakread::sha256_hex(&data)));
    println!("{}", pyjson::dumps_indent(&report, 1, true));
    if let Some(path) = out {
        fs::write(path, &data)?;
    }
    if let Some(path) = ir_out {
        crate::util::write_text(
            Path::new(path),
            &pyjson::dumps_compact(&to_jsonable(&tree), true),
        )?;
    }
    Ok(0)
}

fn cmd_roundtrip(pak: &str, entry: &str) -> Result<i32> {
    let (data, _) = pakread::read_entry(pak, entry)?;
    let tree = parse(&data)?;
    let again = serialize(&tree)?;
    let ok = again == data;
    println!(
        "{} {pak}::{entry} ({} B in, {} B out, {} elements)",
        if ok { "OK" } else { "FAIL" },
        data.len(),
        again.len(),
        count_elements(&tree)
    );
    Ok(i32::from(!ok))
}

fn selftest() -> i32 {
    let mut checks: Vec<(String, bool)> = Vec::new();
    for (pak, entry, usize) in SELFTEST_CANVASES {
        match (|| -> Result<()> {
            let (data, _) = pakread::read_entry(pak, entry)?;
            let tree = parse(&data)?;
            checks.push((format!("{entry} decodes ({usize} B)"), data.len() == usize));
            checks.push((
                format!("{entry} round-trips byte-exact"),
                serialize(&tree)? == data,
            ));
            checks.push((format!("{entry} has elements"), count_elements(&tree) > 1));
            Ok(())
        })() {
            Ok(()) => {}
            Err(error) => {
                println!("  {entry}: {error}");
                checks.push((format!("{entry} parsed"), false));
            }
        }
    }
    let ok = checks.iter().all(|(_, value)| *value);
    for (name, value) in checks {
        println!("{} {name}", if value { "PASS" } else { "FAIL" });
    }
    println!("selftest: {}", if ok { "OK" } else { "FAIL" });
    i32::from(!ok)
}

const USAGE: &str = r"Usage:
    everfall-pak uicanvas read <pak> <entry> [--out FILE] [--ir FILE]
    everfall-pak uicanvas roundtrip <pak> <entry>
    everfall-pak uicanvas selftest";

/// Run the `uicanvas` command.
pub(crate) fn run(args: &[String]) -> i32 {
    if args.is_empty() {
        println!("{USAGE}");
        return 2;
    }
    let option = |name: &str| -> Option<&str> {
        args.iter()
            .position(|arg| arg == name)
            .and_then(|index| args.get(index + 1))
            .map(String::as_str)
    };
    let result = match args[0].as_str() {
        "selftest" => Ok(selftest()),
        "read" if args.len() >= 3 => {
            let out = option("--out");
            let ir = option("--ir");
            cmd_read(&args[1], &args[2], out, ir)
        }
        "roundtrip" if args.len() >= 3 => cmd_roundtrip(&args[1], &args[2]),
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

    const ROOT_UUID: [u8; 16] = [
        0x75, 0x65, 0x16, 0x58, 0x86, 0x63, 0x47, 0x8d, 0x90, 0x90, 0x24, 0x32, 0xdf, 0xca, 0xfa,
        0x44,
    ];

    fn synthetic_stream() -> Vec<u8> {
        let mut out = Vec::new();
        out.push(0);
        out.extend_from_slice(&3u32.to_be_bytes());
        out.push(FLAG_HAS_VERSION | 1 << 3);
        out.push(2);
        out.extend_from_slice(&ROOT_UUID);
        out.push(FLAG_HAS_NAME | FLAG_HAS_VALUE | 1 << 3 | 4);
        out.extend_from_slice(&0xdead_beefu32.to_be_bytes());
        for byte in 0u8..16 {
            out.push(byte);
        }
        out.extend_from_slice(&[1, 2, 3, 4]);
        out.push(FLAG_ELEMENT_END);
        out.push(FLAG_HAS_VALUE | FLAG_EXTRA_SIZE_FIELD | 1 << 3 | 2);
        for byte in 16u8..32 {
            out.push(byte);
        }
        out.extend_from_slice(&300u16.to_be_bytes());
        out.extend_from_slice(&[9u8; 300]);
        out.push(FLAG_ELEMENT_END);
        out.push(FLAG_ELEMENT_END);
        out.push(FLAG_ELEMENT_END);
        out
    }

    #[test]
    fn synthetic_round_trips_byte_exact() {
        let data = synthetic_stream();
        assert_eq!(
            serialize(&parse(&data).expect("parse")).expect("serialize"),
            data
        );
    }

    #[test]
    fn header_and_tree_shape() {
        let canvas = parse(&synthetic_stream()).expect("parse");
        assert_eq!(canvas.stream_version, 3);
        assert_eq!(canvas.root.type_id, ROOT_UUID);
        assert!(canvas.root.value.is_none());
        assert_eq!(canvas.root.children.len(), 2);
        assert_eq!(canvas.root.children[0].name_crc, Some(0xdead_beef));
        assert_eq!(
            canvas.root.children[0].value.as_deref(),
            Some(&[1u8, 2, 3, 4][..])
        );
        assert_eq!(
            canvas.root.children[1].value.as_ref().map(Vec::len),
            Some(300)
        );
        assert_eq!(count_elements(&canvas), 3);
        assert_eq!(
            uuid_string(&ROOT_UUID),
            "75651658-8663-478d-9090-2432dfcafa44"
        );
    }

    #[test]
    fn inline_size_leaf_without_name_round_trips() {
        let mut data = vec![0];
        data.extend_from_slice(&3u32.to_be_bytes());
        data.push(FLAG_HAS_VERSION | 1 << 3);
        data.push(2);
        data.extend_from_slice(&ROOT_UUID);
        data.push(FLAG_HAS_VALUE | 1 << 3 | 3);
        for byte in 0u8..16 {
            data.push(byte);
        }
        data.extend_from_slice(&[0xaa, 0xbb, 0xcc]);
        data.push(FLAG_ELEMENT_END);
        data.push(FLAG_ELEMENT_END);
        data.push(FLAG_ELEMENT_END);
        let canvas = parse(&data).expect("parse");
        assert_eq!(
            canvas.root.children[0].value.as_deref(),
            Some(&[0xaa, 0xbb, 0xcc][..])
        );
        assert_eq!(serialize(&canvas).expect("serialize"), data);
    }

    #[test]
    fn value_size_encoding_recomputes_from_length() {
        let (flags, prefix) =
            value_size_encoding(FLAG_HAS_VALUE | FLAG_HAS_NAME | 3, 5).expect("enc");
        assert_eq!(flags & FLAG_EXTRA_SIZE_FIELD, 0);
        assert_eq!(flags & VALUE_SIZE_MASK, 5);
        assert_ne!(flags & FLAG_HAS_NAME, 0);
        assert!(prefix.is_empty());
        let (flags, prefix) =
            value_size_encoding(FLAG_HAS_VALUE | FLAG_HAS_NAME | 3, 10).expect("enc");
        assert_ne!(flags & FLAG_EXTRA_SIZE_FIELD, 0);
        assert_eq!(flags & VALUE_SIZE_MASK, 1);
        assert_ne!(flags & FLAG_HAS_NAME, 0);
        assert_eq!(prefix, vec![10]);
        for (length, width) in [(300usize, 2u8), (70_000, 4)] {
            let (flags, prefix) =
                value_size_encoding(FLAG_HAS_VALUE | FLAG_HAS_VERSION | 4, length).expect("enc");
            assert_ne!(flags & FLAG_EXTRA_SIZE_FIELD, 0);
            assert_eq!(flags & VALUE_SIZE_MASK, width);
            assert_ne!(flags & FLAG_HAS_VERSION, 0);
            assert_eq!(prefix.len(), usize::from(width));
        }
    }

    #[test]
    fn length_changing_edit_re_parses() {
        let mut canvas = parse(&synthetic_stream()).expect("parse");
        canvas.root.children[0].value = Some(b"0123456789".to_vec());
        let bytes = serialize(&canvas).expect("serialize");
        let again = parse(&bytes).expect("parse");
        assert_eq!(
            again.root.children[0].value.as_deref(),
            Some(&b"0123456789"[..])
        );
        assert_eq!(
            again.root.children[1].value.as_deref(),
            Some(&[9u8; 300][..])
        );
    }

    #[test]
    fn malformed_streams_are_rejected() {
        let mut data = synthetic_stream();
        data[0] = 0x3c;
        assert!(parse(&data).is_err());
        let mut data = synthetic_stream();
        data[1..5].copy_from_slice(&99u32.to_be_bytes());
        assert!(parse(&data).is_err());
        let data = synthetic_stream();
        assert!(parse(&data[..data.len() - 3]).is_err());
    }
}
