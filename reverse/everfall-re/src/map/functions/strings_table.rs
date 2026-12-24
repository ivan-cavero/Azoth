//! A table of every printable string zword's own section data holds, so a
//! rip-relative reference inside a function can be resolved to the text it
//! points at without invoking zword again.

use std::collections::BTreeMap;

use crate::pe::{Pe, Section};

/// Shortest string worth keeping; shorter runs are mostly stray bytes.
const MIN_LEN: usize = 4;
/// Longest string kept whole; a longer one is truncated with an ellipsis,
/// since the index only needs enough text to classify, not to quote.
const MAX_LEN: usize = 200;

fn is_ascii_text(byte: u8) -> bool {
    (0x20..=0x7e).contains(&byte)
}

fn push_ascii_runs(bytes: &[u8], base: u64, out: &mut BTreeMap<u64, String>) {
    let mut start = None;
    for (i, &byte) in bytes.iter().enumerate() {
        if is_ascii_text(byte) {
            start.get_or_insert(i);
            continue;
        }
        if let Some(from) = start.take()
            && i - from >= MIN_LEN
        {
            let text = String::from_utf8_lossy(&bytes[from..i]).into_owned();
            out.insert(base + from as u64, truncate(&text));
        }
    }
}

/// A run of UTF-16LE code units whose low byte is printable ASCII and whose
/// high byte is zero: every class name, source path and log message this
/// client stores as a wide string takes this shape.
fn push_utf16_runs(bytes: &[u8], base: u64, out: &mut BTreeMap<u64, String>) {
    let mut start = None;
    let mut i = 0;
    while i + 1 < bytes.len() {
        let is_char = bytes[i + 1] == 0 && is_ascii_text(bytes[i]);
        // A run may only start right after a zero byte (data start, padding,
        // or the previous wide char's high byte): otherwise a plain ASCII
        // string's own NUL terminator, paired with the ASCII byte before it,
        // reads as one coincidental wide char and drags the run's start back
        // into unrelated bytes.
        let can_start = i == 0 || bytes[i - 1] == 0;
        if is_char && (start.is_some() || can_start) {
            start.get_or_insert(i);
            i += 2;
            continue;
        }
        if let Some(from) = start.take() {
            let chars = (i - from) / 2;
            if chars >= MIN_LEN {
                let text: String = bytes[from..i]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|pair| pair[0] as char)
                    .collect();
                out.insert(base + from as u64, truncate(&text));
            }
        }
        i += 1;
    }
}

fn truncate(text: &str) -> String {
    if text.chars().count() <= MAX_LEN {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(MAX_LEN - 1).collect();
    cut.push('\u{2026}');
    cut
}

/// Every string start address found in `.rdata` and `.data`, mapped to its
/// text. A rip-relative reference almost always lands exactly on a start, so
/// an exact-address lookup is enough.
#[derive(Debug, Default)]
pub(crate) struct StringsTable {
    by_va: BTreeMap<u64, String>,
}

impl StringsTable {
    pub(crate) fn build(pe: &Pe) -> Self {
        let mut by_va = BTreeMap::new();
        for name in [".rdata", ".data"] {
            if let Ok(section) = pe.section(name) {
                scan_section(pe, section, &mut by_va);
            }
        }
        Self { by_va }
    }

    pub(crate) fn at(&self, va: u64) -> Option<&str> {
        self.by_va.get(&va).map(String::as_str)
    }
}

fn scan_section(pe: &Pe, section: &Section, out: &mut BTreeMap<u64, String>) {
    let bytes = pe.bytes_of(section);
    push_ascii_runs(bytes, section.va, out);
    push_utf16_runs(bytes, section.va, out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pe::synthetic::{BASE, pe};

    #[test]
    fn finds_ascii_and_utf16_strings_at_their_start_address() {
        let mut data = b"abc\0CombatComponent\0".to_vec();
        data.extend("Paperdoll".encode_utf16().flat_map(u16::to_le_bytes));
        data.extend([0, 0]);
        let image = pe(&[(".rdata", 0x1000, data)]);
        let table = StringsTable::build(&image);
        assert_eq!(table.at(BASE + 0x1004), Some("CombatComponent"));
        assert_eq!(table.at(BASE + 0x1000), None, "shorter than MIN_LEN");
        assert_eq!(table.at(BASE + 0x1014), Some("Paperdoll"));
    }

    #[test]
    fn truncates_a_very_long_run() {
        let text = "x".repeat(MAX_LEN + 50);
        let mut data = text.as_bytes().to_vec();
        data.push(0);
        let image = pe(&[(".rdata", 0x1000, data)]);
        let table = StringsTable::build(&image);
        let found = table.at(BASE + 0x1000).expect("found");
        assert_eq!(found.chars().count(), MAX_LEN);
        assert!(found.ends_with('\u{2026}'));
    }
}
