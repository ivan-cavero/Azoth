//! Small formatting and date helpers shared by the record generators.

use std::fmt::Write as _;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

/// Local yyyy-mm-dd date, matching Python `time.strftime("%Y-%m-%d")`.
pub(crate) fn today() -> String {
    if cfg!(windows)
        && let Ok(output) = Command::new("powershell")
            .args(["-NoProfile", "-Command", "Get-Date -Format yyyy-MM-dd"])
            .output()
        && output.status.success()
    {
        let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        if text.len() == 10 && text.chars().all(|c| c.is_ascii_digit() || c == '-') {
            return text;
        }
    }
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs());
    let days = (seconds / 86_400).cast_signed();
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    (year, m as u32, d as u32)
}

/// Python `f"{value:,}"` comma grouping.
pub(crate) fn comma(value: u64) -> String {
    let text = value.to_string();
    let mut out = String::with_capacity(text.len() + text.len() / 3);
    for (index, ch) in text.chars().enumerate() {
        if index > 0 && (text.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Write text with Python `Path.write_text` newline translation (CRLF on Windows).
pub(crate) fn write_text(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        let translated = text.replace('\n', "\r\n");
        std::fs::write(path, translated.as_bytes())
    }
    #[cfg(not(windows))]
    {
        std::fs::write(path, text.as_bytes())
    }
}

/// Lowercase hex bytes, as Python `bytes.hex()`.
pub(crate) fn hex_lower(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len() * 2);
    for byte in data {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Python `f"{value:+d}"`.
pub(crate) fn signed(value: i64) -> String {
    if value >= 0 {
        format!("+{value}")
    } else {
        value.to_string()
    }
}
