//! Keeps chosen pictures for notes: lossless WebP under `.azoth/history/<note id>/`,
//! one line each in `pictures.jsonl`. Raw captures are temporary.

use crate::{
    capture,
    client::{self, Result},
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// One kept picture, as recorded in `pictures.jsonl`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Kept {
    pub(crate) file: String,
    pub(crate) date: String,
    pub(crate) note: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) original_sha256: String,
}

impl Kept {
    /// The exact Markdown line to paste into the note.
    pub(crate) fn markdown(&self, id: &str) -> String {
        format!("![{}](history:{id}/{})", self.note, self.file)
    }
}

/// The root of the kept pictures: `<repository>/.azoth/history`.
fn history_root() -> PathBuf {
    client::repo().join(".azoth").join("history")
}

/// Parses `efm keep PICTURE --for ID --note TEXT` (`--run` is accepted for `--for`).
pub(crate) fn keep_cli(args: &[&str]) -> Result<String> {
    const USAGE: &str =
        "Usage: efm keep PICTURE --for ID --note \"what it shows\" (--run ID is accepted)";
    let mut words = args.iter();
    let picture = words.next().ok_or(USAGE)?;
    let (mut id, mut note) = (None, None);
    while let Some(word) = words.next() {
        match *word {
            "--for" | "--run" => {
                let value = words.next().ok_or("--for needs a note id")?;
                if id.replace(value).is_some() {
                    return Err("Give the note id once".into());
                }
            }
            "--note" => {
                let value = words.next().ok_or("--note needs what the picture shows")?;
                if note.replace(value).is_some() {
                    return Err("Give the note once".into());
                }
            }
            other => return Err(format!("Unknown option {other}. {USAGE}").into()),
        }
    }
    let id = id.ok_or("Missing --for ID. Use --for ID --note TEXT")?;
    let note = note.ok_or("Missing --note TEXT")?;
    let kept = keep(Path::new(picture), &history_root(), id, note)?;
    Ok(kept.markdown(id))
}

/// Converts one picture to lossless WebP, verifies every pixel, saves it and appends
/// its line to `pictures.jsonl`. Never overwrites a picture with different pixels.
/// Keeping the same picture again returns the existing entry.
pub(crate) fn keep(source: &Path, history: &Path, id: &str, note: &str) -> Result<Kept> {
    if !is_safe_id(id) {
        return Err(format!(
            "Note id {id:?} must be plain letters, digits, '.', '-' or '_', with no path"
        )
        .into());
    }
    if note.trim().is_empty() || note.contains(['\n', '\r', ']']) {
        return Err("Note must be one plain line without ']'".into());
    }
    let (width, height, rgba) = read_rgba(source)?;
    let original = client::digest(&fs::read(source)?)?;
    let mut webp = Vec::new();
    image_webp::WebPEncoder::new(&mut webp)
        .encode(&rgba, width, height, image_webp::ColorType::Rgba8)
        .map_err(|e| format!("Could not encode {}: {e}", source.display()))?;
    verify_pixels(&webp, width, height, &rgba, source)?;

    let folder = history.join(id);
    fs::create_dir_all(&folder)?;
    let lists = folder.join("pictures.jsonl");
    let records = read_records(&lists);
    let base = picture_name(source);
    for copy in 1.. {
        let file = if copy == 1 {
            format!("{base}.webp")
        } else {
            format!("{base}-{copy}.webp")
        };
        let dest = folder.join(&file);
        if dest.exists() {
            let existing = fs::read(&dest)?;
            if let Ok((w, h, pixels)) = decode_rgba(&existing)
                && (w, h) == (width, height)
                && pixels == rgba
            {
                if let Some(kept) = records.iter().find(|k| k.file == file) {
                    return Ok(kept.clone());
                }
                let kept = Kept {
                    file: file.clone(),
                    date: today_utc(),
                    note: note.to_owned(),
                    width,
                    height,
                    original_sha256: original,
                };
                append_record(&lists, &kept)?;
                return Ok(kept);
            }
            continue;
        }
        let kept = Kept {
            file: file.clone(),
            date: today_utc(),
            note: note.to_owned(),
            width,
            height,
            original_sha256: original.clone(),
        };
        let mut created = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&dest)?;
        if let Err(e) = created.write_all(&webp) {
            return Err(e.into());
        }
        drop(created);
        // Read the saved file back, not the buffer in memory, and compare every pixel.
        let saved = fs::read(&dest)?;
        verify_pixels(&saved, width, height, &rgba, &dest)?;
        append_record(&lists, &kept)?;
        return Ok(kept);
    }
    unreachable!("the loop returns or continues until a free name is found")
}

/// Reads a picture as RGBA, whatever GDI+ reads (PNG, BMP).
fn read_rgba(path: &Path) -> Result<(u32, u32, Vec<u8>)> {
    let (w, h, pixels) = capture::image::read(path)?;
    if w <= 0 || h <= 0 {
        return Err(format!("{} has no pixels", path.display()).into());
    }
    let (width, height) = (u32::try_from(w)?, u32::try_from(h)?);
    if pixels.len() != width as usize * height as usize * 4 {
        return Err("Picture size does not match its pixels".into());
    }
    let mut rgba = Vec::with_capacity(pixels.len());
    for px in pixels.as_chunks::<4>().0 {
        rgba.extend_from_slice(&[px[2], px[1], px[0], 255]);
    }
    Ok((width, height, rgba))
}

fn decode_rgba(webp: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
    let (w, h) = webp_size(webp)?;
    let (w, h, pixels) = rune::raster_rgba_contain(webp, w, h, rune::ImageLimits::new())
        .map_err(|e| format!("Could not decode WebP: {e}"))?;
    Ok((w, h, pixels))
}

/// Width and height from the lossless WebP (VP8L) header.
fn webp_size(webp: &[u8]) -> Result<(u32, u32)> {
    let header = webp
        .get(12..25)
        .filter(|header| webp.starts_with(b"RIFF") && &header[..4] == b"VP8L" && header[8] == 0x2f)
        .ok_or("Not a lossless WebP")?;
    let bits = u32::from_le_bytes(header[9..13].try_into()?);
    Ok(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1))
}

fn verify_pixels(webp: &[u8], width: u32, height: u32, rgba: &[u8], source: &Path) -> Result<()> {
    let (w, h, pixels) = decode_rgba(webp)?;
    if (w, h) != (width, height) || pixels != rgba {
        return Err(format!("Kept picture differs from {}", source.display()).into());
    }
    Ok(())
}

fn read_records(path: &Path) -> Vec<Kept> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

fn append_record(path: &Path, kept: &Kept) -> Result<()> {
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    let line = serde_json::to_string(kept)?;
    writeln!(file, "{line}")?;
    Ok(())
}

/// A plain file name from the source's stem, so a kept picture keeps its name.
fn picture_name(source: &Path) -> String {
    let stem = source
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("picture");
    let name: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = name.trim_matches('.');
    if trimmed.is_empty() {
        "picture".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// True for a plain note id or file name: no separators and no `..`.
pub(crate) fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id != "."
        && id != ".."
        && !id.contains("..")
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// Today's date in UTC, written YYYY-MM-DD.
fn today_utc() -> String {
    let days = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400);
    let (year, month, day) = civil_from_days(days.cast_signed());
    format!("{year:04}-{month:02}-{day:02}")
}

/// Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn scratch(name: &str) -> PathBuf {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("efm-history-{}-{name}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch folder");
        dir
    }

    fn write_png(path: &Path, width: i32, height: i32, seed: u32) -> (u32, u32, Vec<u8>) {
        let mut bgrx = Vec::with_capacity((width * height * 4) as usize);
        let mut state = seed;
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for _ in 0..width * height {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let [r, g, b, _] = state.to_be_bytes();
            bgrx.extend_from_slice(&[b, g, r, 0]);
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
        capture::image::write(path, width, height, &bgrx).expect("write PNG");
        (width as u32, height as u32, rgba)
    }

    #[test]
    #[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
    fn keeping_a_picture_verifies_every_pixel_and_prints_its_line() -> Result<()> {
        let dir = scratch("keep");
        let source = dir.join("shot-before.png");
        let (width, height, rgba) = write_png(&source, 32, 24, 7);
        let original = fs::read(&source)?;
        let kept = keep(&source, &dir.join("history"), "finding-x", "the door opens")?;
        assert_eq!(kept.file, "shot-before.webp");
        assert_eq!(kept.note, "the door opens");
        assert_eq!((kept.width, kept.height), (width, height));
        assert_eq!(kept.original_sha256, client::digest(&original)?);
        assert_eq!(
            kept.markdown("finding-x"),
            "![the door opens](history:finding-x/shot-before.webp)"
        );
        let saved = dir.join("history/finding-x/shot-before.webp");
        let decoded = decode_rgba(&fs::read(&saved)?)?;
        assert_eq!(decoded, (width, height, rgba));
        assert_eq!(fs::read(&source)?, original);

        // Keeping the same picture again is a duplicate: same file, one line, no new file.
        let again = keep(&source, &dir.join("history"), "finding-x", "the door opens")?;
        assert_eq!(again, kept);
        let lines = fs::read_to_string(dir.join("history/finding-x/pictures.jsonl"))?;
        assert_eq!(lines.lines().count(), 1);
        let record: Kept = serde_json::from_str(lines.trim())?;
        assert_eq!(record, kept);
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    #[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
    fn a_different_picture_with_the_same_name_never_overwrites() -> Result<()> {
        let dir = scratch("duplicate");
        let one = dir.join("one/shot.png");
        let two = dir.join("two/shot.png");
        fs::create_dir_all(one.parent().expect("folder"))?;
        fs::create_dir_all(two.parent().expect("folder"))?;
        write_png(&one, 16, 16, 1);
        write_png(&two, 16, 16, 2);
        let history = dir.join("history");
        let first = keep(&one, &history, "run-a", "first")?;
        let first_bytes = fs::read(history.join("run-a").join(&first.file))?;
        let second = keep(&two, &history, "run-a", "second")?;
        assert_eq!(first.file, "shot.webp");
        assert_eq!(second.file, "shot-2.webp");
        assert_eq!(
            fs::read(history.join("run-a").join(&first.file))?,
            first_bytes
        );
        assert_eq!(
            fs::read_to_string(history.join("run-a/pictures.jsonl"))?
                .lines()
                .count(),
            2
        );
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn bad_ids_and_notes_are_refused() {
        let dir = scratch("ids");
        let source = dir.join("p.png");
        write_png(&source, 4, 4, 3);
        let history = dir.join("history");
        for bad in ["", ".", "..", "a/b", "a\\b", "a..b"] {
            assert!(keep(&source, &history, bad, "ok").is_err(), "{bad:?}");
        }
        for bad in ["", "a\nb", "a] b"] {
            assert!(keep(&source, &history, "note", bad).is_err(), "{bad:?}");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_date_round_trips() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_712), (2026, 9, 16));
        assert_eq!(civil_from_days(20_814), (2026, 12, 27));
    }
}
