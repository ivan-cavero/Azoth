//! Read and decode one New World PAK entry, verifying its CRC-32.
//!
//! Methods: 0 stored, 8 raw deflate, 15 RAD Oodle Kraken (type 6 only; all
//! 1,322,802 method-15 entries on client 1.460.6033.6024067 carry decoder
//! type 6 with no checksums). Every decoded payload is checked against the
//! central-directory size and CRC-32.

use std::fs;
use std::io::Write;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::crc32;
use crate::error::{Error, Result};
use crate::inflate;
use crate::kraken;
use crate::paths;
use crate::pyjson::{self, Json};
use crate::zip;

/// Ground truth entry measured on the installed client.
pub(crate) const GROUND_TRUTH: (&str, &str) = ("Engine.pak", "config/game.xml");
/// Ground truth CRC-32.
pub(crate) const GROUND_TRUTH_CRC: u32 = 0xf8ed_6f3c;
/// Ceiling that bounds allocations from untrusted central-directory sizes;
/// exceeds the largest shipped entry (measured 521,951,088 bytes).
pub(crate) const MAX_DECODED_BYTES: usize = 1 << 30;

const USAGE: &str = r"Read and decode a single entry from a New World PAK.

Usage:
    everfall-pak pak-read selftest
    everfall-pak pak-read read <pak> <entry> [--out FILE]
    everfall-pak pak-read info <pak> <entry>";

/// Metadata printed for one entry.
#[derive(Debug, Clone)]
pub(crate) struct EntryMeta {
    /// PAK relative name.
    pub(crate) pak: String,
    /// Entry path.
    pub(crate) path: String,
    /// Compression method.
    pub(crate) method: u16,
    /// Compressed size.
    pub(crate) csize: u64,
    /// Uncompressed size.
    pub(crate) usize: u64,
    /// CRC-32 formatted as eight lowercase hex digits.
    pub(crate) crc: String,
}

impl EntryMeta {
    fn to_json(&self) -> Json {
        Json::object(vec![
            ("pak", Json::Str(self.pak.clone())),
            ("path", Json::Str(self.path.clone())),
            ("method", Json::from(u64::from(self.method))),
            ("csize", Json::from(self.csize)),
            ("usize", Json::from(self.usize)),
            ("crc", Json::Str(self.crc.clone())),
        ])
    }
}

/// Decode one entry payload with method 0, 8 or 15 and verify size and CRC.
pub(crate) fn decode(
    payload: &[u8],
    method: u16,
    usize: u64,
    crc: u32,
    label: &str,
) -> Result<Vec<u8>> {
    if method == 0 {
        let got = crc32::checksum(payload);
        if payload.len() as u64 != usize || got != crc {
            return Err(Error::invalid(format!(
                "{label}: decode FAILED (got {} B crc={got:08x}, expected {usize} B crc={crc:08x})",
                payload.len()
            )));
        }
        return Ok(payload.to_vec());
    }
    let expected = usize::try_from(usize)
        .ok()
        .filter(|size| *size <= MAX_DECODED_BYTES)
        .ok_or_else(|| Error::invalid("entry too large"))?;
    let output = match method {
        8 => inflate::inflate_raw(payload, expected)?,
        15 => kraken::decompress(payload, expected)?,
        other => {
            return Err(Error::invalid(format!(
                "compression method {other} not supported"
            )));
        }
    };
    let got = crc32::checksum(&output);
    if output.len() as u64 != usize || got != crc {
        return Err(Error::invalid(format!(
            "{label}: decode FAILED (got {} B crc={got:08x}, expected {usize} B crc={crc:08x})",
            output.len()
        )));
    }
    Ok(output)
}

/// Read and decode one entry from a specific PAK file.
pub(crate) fn read_entry_from_pak_path(
    pak_path: &Path,
    pak_rel: String,
    entry: &str,
) -> Result<(Vec<u8>, EntryMeta)> {
    let entries = zip::read_central_directory(pak_path)?;
    let info = zip::find_entry(&entries, entry).ok_or_else(|| {
        Error::not_found(format!("{}::{entry}: entry not found", pak_path.display()))
    })?;
    let payload = zip::read_payload(pak_path, info)?;
    let label = format!("{pak_rel}::{entry}");
    let data = decode(&payload, info.method, info.usize, info.crc, &label)?;
    let meta = EntryMeta {
        pak: pak_rel,
        path: entry.to_owned(),
        method: info.method,
        csize: info.csize,
        usize: info.usize,
        crc: format!("{:08x}", info.crc),
    };
    Ok((data, meta))
}

/// Read and decode an entry from `<install>/assets/<pak>`.
pub(crate) fn read_entry(pak_rel: &str, entry: &str) -> Result<(Vec<u8>, EntryMeta)> {
    let paths = paths::default_paths();
    let pak_path = paths::assets_dir(&paths).join(pak_rel);
    read_entry_from_pak_path(&pak_path, pak_rel.to_owned(), entry)
}

/// SHA-256 hex digest.
pub(crate) fn sha256_hex(data: &[u8]) -> String {
    let mut digest = Sha256::new();
    digest.update(data);
    crate::util::hex_lower(&digest.finalize())
}

fn read_command(pak: &str, entry: &str, out: Option<&str>) -> Result<i32> {
    let (data, meta) = read_entry(pak, entry)?;
    let mut report = meta.to_json();
    report.set("sha256", Json::Str(sha256_hex(&data)));
    if let Some(path) = out {
        fs::write(path, &data)?;
        println!("{}", pyjson::dumps_indent(&report, 1, true));
    } else {
        std::io::stdout().write_all(&data)?;
    }
    Ok(0)
}

fn info_command(pak: &str, entry: &str) -> Result<i32> {
    let (data, meta) = read_entry(pak, entry)?;
    let mut report = meta.to_json();
    report.set("decoded_bytes", Json::from(data.len()));
    println!("{}", pyjson::dumps_indent(&report, 1, true));
    Ok(0)
}

fn first_method8() -> Result<Option<(String, String)>> {
    let paths = paths::default_paths();
    let assets = paths::assets_dir(&paths);
    for pak_path in paths::list_paks(&assets)? {
        let entries = zip::read_central_directory(&pak_path)?;
        if let Some(entry) = entries.iter().find(|entry| entry.method == 8) {
            let pak_rel = paths::pak_relative(&assets, &pak_path);
            return Ok(Some((pak_rel, entry.name.clone())));
        }
    }
    Ok(None)
}

fn selftest() -> Result<i32> {
    let mut checks: Vec<(String, bool)> = Vec::new();
    let (data, meta) = read_entry(GROUND_TRUTH.0, GROUND_TRUTH.1)?;
    checks.push((
        "ground truth decodes (game.xml, method 15)".to_owned(),
        data.starts_with(b"<ObjectStream"),
    ));
    checks.push((
        "ground truth CRC matches".to_owned(),
        meta.crc == format!("{GROUND_TRUTH_CRC:08x}"),
    ));
    let (perks, pmeta) = read_entry(
        "SharedDataStrm-part6.pak",
        "sharedassets/springboardentitites/datatables/javelindata_perks.datasheet",
    )?;
    checks.push((
        "perks datasheet decodes (wheel-crasher regression)".to_owned(),
        perks.len() == 305_638 && pmeta.crc == "5c661d7f",
    ));
    let (dds, _) = read_entry("Engine.pak", "engineassets/animated/watervolume.dds")?;
    checks.push((
        "dds header-exception decodes".to_owned(),
        dds.len() == 524_416,
    ));
    match first_method8()? {
        None => checks.push((
            "method-8 sample (run pak-index build first)".to_owned(),
            false,
        )),
        Some((pak, entry)) => match read_entry(&pak, &entry) {
            Ok(_) => checks.push((format!("method-8 entry decodes ({pak}::{entry})"), true)),
            Err(error) => {
                println!("  {error}");
                checks.push(("method-8 entry decodes".to_owned(), false));
            }
        },
    }
    let ok = checks.iter().all(|(_, value)| *value);
    for (name, value) in &checks {
        println!("{} {name}", if *value { "PASS" } else { "FAIL" });
    }
    println!("selftest: {}", if ok { "OK" } else { "FAIL" });
    Ok(i32::from(!ok))
}

/// Run the `pak-read` command.
pub(crate) fn run(args: &[String]) -> i32 {
    let Some(command) = args.first().map(String::as_str) else {
        println!("{USAGE}");
        return 2;
    };
    let result = match command {
        "selftest" => selftest(),
        "read" if args.len() >= 3 => {
            let out = args
                .iter()
                .position(|arg| arg == "--out")
                .and_then(|index| args.get(index + 1))
                .map(String::as_str);
            read_command(&args[1], &args[2], out)
        }
        "info" if args.len() >= 3 => info_command(&args[1], &args[2]),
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
