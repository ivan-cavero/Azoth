//! Write a one-entry patch PAK with method 8 (raw deflate) or 0 (stored).
//!
//! Repacking never needs the Oodle encoder: the client reads methods 8 and 0.
//! Placement (documented, not applied here): copy the patch next to the other
//! PAKs and add `Assets/<name>.pak` as the FIRST line of PaksList.lst; put the
//! patch first so lookup order makes it win. Every write is verified by
//! re-reading through the PAK decoder and checking CRC and byte equality.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::inflate;
use crate::pakread;
use crate::paths;
use crate::zip;

const USAGE: &str = r"Usage:
    everfall-pak pakwrite selftest
    everfall-pak pakwrite make <pak> <entry> <out.pak> [--method 8] [--replace OLD=NEW]";

fn replace_bytes(data: &[u8], old: &[u8], new: &[u8]) -> (Vec<u8>, usize) {
    if old.is_empty() {
        let mut out = Vec::with_capacity(data.len() + (data.len() + 1) * new.len());
        for &byte in data {
            out.extend_from_slice(new);
            out.push(byte);
        }
        out.extend_from_slice(new);
        return (out, data.len() + 1);
    }
    let mut out = Vec::with_capacity(data.len());
    let mut count = 0usize;
    let mut pos = 0usize;
    while pos + old.len() <= data.len() {
        if &data[pos..pos + old.len()] == old {
            out.extend_from_slice(new);
            count += 1;
            pos += old.len();
        } else {
            out.push(data[pos]);
            pos += 1;
        }
    }
    out.extend_from_slice(&data[pos..]);
    (out, count)
}

fn write_verified(entry: &str, data: &[u8], out: &Path, method: u16) -> Result<()> {
    if let Some(parent) = out.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    zip::write_one_entry(out, entry, data, method)?;
    let entries = zip::read_central_directory(out)?;
    let info = zip::find_entry(&entries, entry).ok_or_else(|| {
        Error::invalid(format!("patch pak {} has no entry {entry}", out.display()))
    })?;
    if info.method != method {
        return Err(Error::invalid("method mismatch in written pak"));
    }
    let payload = zip::read_payload(out, info)?;
    let roundtrip = match method {
        8 => inflate::inflate_raw(&payload, data.len())?,
        0 => payload,
        other => {
            return Err(Error::invalid(format!(
                "method {other} not supported for writing"
            )));
        }
    };
    if roundtrip != data || crate::crc32::checksum(&roundtrip) != info.crc {
        return Err(Error::invalid(format!(
            "patch pak {} failed round-trip verification",
            out.display()
        )));
    }
    Ok(())
}

/// Extract, transform and write a one-entry patch PAK; verifies by re-reading.
pub(crate) fn make<F>(
    src_pak: &str,
    entry: &str,
    out: &Path,
    method: u16,
    transform: F,
) -> Result<Vec<u8>>
where
    F: FnOnce(&[u8]) -> Result<Vec<u8>>,
{
    let (data, _meta) = pakread::read_entry(src_pak, entry)?;
    let transformed = transform(&data)?;
    write_verified(entry, &transformed, out, method)?;
    Ok(transformed)
}

/// Write an already transformed entry into a verified patch PAK.
pub(crate) fn write_patch(entry: &str, data: &[u8], out: &Path, method: u16) -> Result<()> {
    write_verified(entry, data, out, method)
}

fn make_command(args: &[String]) -> Result<i32> {
    if args.len() < 3 {
        println!("{USAGE}");
        return Ok(2);
    }
    let src_pak = &args[0];
    let entry = &args[1];
    let out = PathBuf::from(&args[2]);
    let mut rest: Vec<String> = args[3..].to_vec();
    let mut method = 8u16;
    if let Some(index) = rest.iter().position(|arg| arg == "--method") {
        let value = rest
            .get(index + 1)
            .ok_or_else(|| Error::invalid("--method requires a value"))?;
        method = value
            .parse::<u16>()
            .map_err(|_| Error::invalid(format!("invalid method {value}")))?;
        rest.drain(index..index + 2);
    }
    if let Some(index) = rest.iter().position(|arg| arg == "--replace") {
        let value = rest
            .get(index + 1)
            .ok_or_else(|| Error::invalid("--replace requires OLD=NEW"))?
            .clone();
        let (old, new) = value
            .split_once('=')
            .ok_or_else(|| Error::invalid("--replace expects OLD=NEW"))?;
        let old = old.to_owned();
        let new = new.to_owned();
        rest.drain(index..index + 2);
        if !rest.is_empty() {
            eprintln!("unused args: {rest:?}");
        }
        let old_bytes = old.as_bytes().to_vec();
        let new_bytes = new.as_bytes().to_vec();
        let old_text = old.clone();
        let mut count = 0usize;
        let payload = make(src_pak, entry, &out, method, |data| {
            if !old_bytes.is_empty()
                && !data
                    .windows(old_bytes.len())
                    .any(|window| window == old_bytes.as_slice())
            {
                return Err(Error::invalid(format!(
                    "--replace target not found in entry: {old_text:?}"
                )));
            }
            let (result, occurrences) = replace_bytes(data, &old_bytes, &new_bytes);
            count = occurrences;
            Ok(result)
        })?;
        println!("patch pak written: {}", out.display());
        println!("  entry: {entry}");
        println!("  replaced {count} occurrence(s) of {old:?}");
        println!("  {} bytes, method {method}", payload.len());
        println!("next step (client-owned, see PAK-FORMAT.md / DECOMP-BACKLOG 2.4):");
        println!("  1. copy {} to <install>/Assets/", out.display());
        if let Some(name) = out.file_name().map(|name| name.to_string_lossy()) {
            println!(
                "  2. add the line 'Assets/{name}' as the FIRST line of <install>/PaksList.lst"
            );
        }
        println!("  3. launch the private client and check the string in game");
        return Ok(0);
    }
    let payload = make(src_pak, entry, &out, method, |data| Ok(data.to_vec()))?;
    println!(
        "patch pak written: {} ({} bytes, method {method})",
        out.display(),
        payload.len()
    );
    Ok(0)
}

fn selftest() -> Result<i32> {
    let paths = paths::default_paths();
    let tmp = paths.state.join("tmp");
    std::fs::create_dir_all(&tmp)?;
    let mut checks: Vec<(String, bool)> = Vec::new();
    let out1 = tmp.join("pakwrite_test1.pak");
    let data = make("Engine.pak", "config/game.xml", &out1, 8, |data| {
        Ok(data.to_vec())
    })?;
    let back = pakread::read_entry_from_pak_path(&out1, "Engine.pak".to_owned(), "config/game.xml")
        .map(|(bytes, _)| bytes);
    checks.push((
        "game.xml repack round-trip".to_owned(),
        back.is_ok_and(|back| back == data && data.len() == 7046),
    ));
    let _ = std::fs::remove_file(&out1);
    let out2 = tmp.join("pakwrite_test2.pak");
    let old = "Corsario inglés".as_bytes();
    let new = "Corsario de Azoth".as_bytes();
    let data2 = make(
        "DataStrm-part3.pak",
        "localization/es-es/0c_01_npcmisc.loc.xml",
        &out2,
        8,
        |data| Ok(replace_bytes(data, old, new).0),
    )?;
    checks.push((
        "edit applied exactly once".to_owned(),
        data2.windows(new.len()).filter(|w| *w == new).count() == 1
            && !data2.windows(old.len()).any(|w| w == old),
    ));
    let back = pakread::read_entry_from_pak_path(
        &out2,
        "DataStrm-part3.pak".to_owned(),
        "localization/es-es/0c_01_npcmisc.loc.xml",
    )
    .map(|(bytes, _)| bytes);
    checks.push((
        "edited loc.xml round-trips".to_owned(),
        back.is_ok_and(|back| back == data2),
    ));
    checks.push((
        "edited loc.xml is well-formed".to_owned(),
        data2.windows(10).any(|window| window == b"<resources")
            && data2
                .iter()
                .rev()
                .find(|byte| !byte.is_ascii_whitespace())
                .copied()
                == Some(b'>')
            && data2.windows(12).any(|window| window == b"</resources>"),
    ));
    let _ = std::fs::remove_file(&out2);
    let ok = checks.iter().all(|(_, value)| *value);
    for (name, value) in checks {
        println!("{} {name}", if value { "PASS" } else { "FAIL" });
    }
    println!("selftest: {}", if ok { "OK" } else { "FAIL" });
    Ok(i32::from(!ok))
}

/// Run the `pakwrite` command.
pub(crate) fn run(args: &[String]) -> i32 {
    if args.is_empty() {
        println!("{USAGE}");
        return 2;
    }
    let result = match args[0].as_str() {
        "selftest" => selftest(),
        "make" => make_command(&args[1..]),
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

    #[test]
    fn replace_counts_non_overlapping_and_preserves_rest() {
        let (out, count) = replace_bytes(b"a-b-a-b", b"b", b"X");
        assert_eq!(count, 2);
        assert_eq!(out, b"a-X-a-X");
        let (out, count) = replace_bytes(b"hello", b"zz", b"x");
        assert_eq!(count, 0);
        assert_eq!(out, b"hello");
        // A search longer than the data once read past its end.
        assert_eq!(replace_bytes(b"ab", b"abc", b"X"), (b"ab".to_vec(), 0));
        let (out, count) = replace_bytes(b"ab", b"", b"X");
        assert_eq!(count, 3);
        assert_eq!(out, b"XaXbX");
    }

    #[test]
    fn patch_method8_and_method0_round_trip() {
        let temp = TempDir::new("pakwrite");
        for method in [8u16, 0u16] {
            let out = temp.path().join(format!("patch{method}.pak"));
            let data = b"hello patch world".repeat(100);
            write_patch("some/entry.bin", &data, &out, method).expect("write patch");
            let entries = zip::read_central_directory(&out).expect("central");
            let info = zip::find_entry(&entries, "some/entry.bin").expect("entry");
            assert_eq!(info.method, method);
            let payload = zip::read_payload(&out, info).expect("payload");
            let roundtrip = match method {
                8 => inflate::inflate_raw(&payload, data.len()).expect("inflate"),
                _ => payload,
            };
            assert_eq!(roundtrip, data);
        }
        let out = temp.path().join("bad.pak");
        assert!(write_patch("e", b"x", &out, 15).is_err());
        assert!(!out.exists());
    }

    #[test]
    fn replace_command_refuses_missing_target() {
        let temp = TempDir::new("pakwrite-cmd");
        let out = temp.path().join("unused.pak");
        let args = vec![
            "Engine.pak".to_owned(),
            "config/game.xml".to_owned(),
            out.to_string_lossy().to_string(),
            "--replace".to_owned(),
            "definitely-not-present=replacement".to_owned(),
        ];
        let result = make_command(&args);
        assert!(result.is_err());
        assert!(!out.exists());
    }
}
