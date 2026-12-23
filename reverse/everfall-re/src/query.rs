//! Questions about one address: its function, its callers, its text.

use std::collections::HashSet;

use crate::bytes::{find_all, latin1};
use crate::error::Result;
use crate::message_names::calls;
use crate::pe::Pe;

/// Addresses of direct `call` instructions to `target`.
pub(crate) fn callers(pe: &Pe, target: u64) -> Result<Vec<u64>> {
    Ok(calls(pe, &HashSet::from([target]))?
        .remove(&target)
        .unwrap_or_default())
}

/// The NUL-terminated text at `va`, up to `limit` bytes.
fn text_at(pe: &Pe, va: u64, limit: usize) -> String {
    let raw = pe.read_va(va, limit);
    latin1(raw.split(|&b| b == 0).next().unwrap_or_default())
}

/// A quoted string when `va` points at text, else the function, else `?`.
pub(crate) fn resolve(pe: &Pe, va: u64) -> Result<String> {
    let text = text_at(pe, va, 80);
    if !text.is_empty() && text.bytes().all(|b| (32..127).contains(&b)) {
        let quote = if text.contains('\'') && !text.contains('"') {
            '"'
        } else {
            '\''
        };
        let escaped = text.replace('\\', "\\\\");
        let escaped = escaped.replace(quote, &format!("\\{quote}"));
        return Ok(format!("{quote}{escaped}{quote}"));
    }
    Ok(pe
        .function_at(va)?
        .map_or_else(|| "?".to_owned(), |(start, _)| format!("FUN_{start:x}")))
}

/// Addresses where `needle` is stored, NUL included.
pub(crate) fn find_string(pe: &Pe, needle: &str) -> Vec<u64> {
    let mut raw: Vec<u8> = needle
        .chars()
        .map(|c| u8::try_from(c).unwrap_or(b'?'))
        .collect();
    raw.push(0);
    find_all(pe.data(), &raw)
        .filter_map(|at| pe.va_of(at))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pe::synthetic::{BASE, pe};

    #[test]
    fn answers_about_callers_and_text() {
        let mut code = vec![0x90_u8; 0x20];
        code[0x10] = 0xE8;
        code[0x11..0x15].copy_from_slice(&(-0x15_i32).to_le_bytes());
        let pdata = [0x1010_u32, 0x1020, 0]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
        let pe = pe(&[
            (".text", 0x1000, code),
            (".pdata", 0x2000, pdata),
            (".rdata", 0x3000, b"name\0\x01\0".to_vec()),
        ]);
        assert_eq!(callers(&pe, BASE + 0x1000).expect("scans"), [BASE + 0x1010]);
        assert_eq!(find_string(&pe, "name"), [BASE + 0x3000]);
        assert_eq!(resolve(&pe, BASE + 0x3000).expect("resolves"), "'name'");
        assert_eq!(
            resolve(&pe, BASE + 0x1012).expect("resolves"),
            format!("FUN_{:x}", BASE + 0x1010)
        );
        assert_eq!(resolve(&pe, BASE + 0x3005).expect("resolves"), "?");
    }
}
