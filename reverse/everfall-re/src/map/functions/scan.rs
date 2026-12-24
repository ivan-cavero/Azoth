//! Reading one function's own `.text` bytes for what zword's bulk answers
//! do not give in bulk: its direct calls and the strings it addresses
//! rip-relative. This is a byte scan, not a disassembly: it looks for the
//! two opcode shapes that matter (a near call, a rip-relative lea) at every
//! offset, and keeps a match only when the target lands somewhere real (a
//! known candidate address for a call, an exact string start for a lea), so
//! a false opcode read inside unrelated bytes almost never survives the
//! check that follows it.

use std::collections::HashSet;

use crate::map::functions::strings_table::StringsTable;
use crate::pe::Section;

/// Calls and string references kept per function; a function with more than
/// this many is a hub, not a case the owner needs the full list for.
const MAX_PER_FUNCTION: usize = 24;

/// `0xE8 rel32`: call near, relative, the one direct-call shape x86-64 has.
const CALL_OPCODE: u8 = 0xE8;
const CALL_LEN: usize = 5;

/// `REX.W/WR 0x8D /r` with mod=00 rm=101: `lea reg, [rip+disp32]`.
const LEA_LEN: usize = 7;

fn is_rex_w(byte: u8) -> bool {
    byte & 0xF8 == 0x48
}

fn is_rip_lea_modrm(byte: u8) -> bool {
    byte & 0xC7 == 0x05
}

/// One function's direct callees (filtered to known candidate addresses)
/// and the strings it addresses rip-relative (filtered to exact matches in
/// `strings`), scanned from `[va, end)` clipped to the `.text` section.
pub(crate) fn scan_function(
    text: &Section,
    text_bytes: &[u8],
    va: u64,
    end: u64,
    address_set: &HashSet<u64>,
    strings: &StringsTable,
) -> (Vec<String>, Vec<String>) {
    let mut callees = Vec::new();
    let mut string_refs = Vec::new();
    if end <= va || va < text.va {
        return (callees, string_refs);
    }
    let start_off = (va - text.va) as usize;
    let end_off = ((end - text.va) as usize).min(text_bytes.len());
    if start_off >= end_off {
        return (callees, string_refs);
    }
    let body = &text_bytes[start_off..end_off];

    let mut i = 0;
    while i < body.len() {
        if callees.len() >= MAX_PER_FUNCTION && string_refs.len() >= MAX_PER_FUNCTION {
            break;
        }
        if body[i] == CALL_OPCODE && i + CALL_LEN <= body.len() && callees.len() < MAX_PER_FUNCTION
        {
            let rel = i32::from_le_bytes(body[i + 1..i + CALL_LEN].try_into().expect("4 bytes"));
            let next_ip = va + (i + CALL_LEN) as u64;
            let target = next_ip.wrapping_add_signed(i64::from(rel));
            if address_set.contains(&target) {
                let text = format!("0x{target:x}");
                if !callees.contains(&text) {
                    callees.push(text);
                }
            }
        }
        if i + LEA_LEN <= body.len()
            && is_rex_w(body[i])
            && body[i + 1] == 0x8D
            && is_rip_lea_modrm(body[i + 2])
            && string_refs.len() < MAX_PER_FUNCTION
        {
            let disp = i32::from_le_bytes(body[i + 3..i + LEA_LEN].try_into().expect("4 bytes"));
            let next_ip = va + (i + LEA_LEN) as u64;
            let target = next_ip.wrapping_add_signed(i64::from(disp));
            if let Some(found) = strings.at(target) {
                let text = found.to_owned();
                if !string_refs.contains(&text) {
                    string_refs.push(text);
                }
            }
        }
        i += 1;
    }
    (callees, string_refs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pe::synthetic::{BASE, pe};

    #[test]
    fn finds_a_direct_call_to_a_known_address_and_ignores_an_unknown_one() {
        let callee_offset_known: i32 = 0x100;
        let callee_offset_unknown: i32 = 0x200;
        let mut body = vec![0x90; 0x10];
        body.push(CALL_OPCODE);
        body.extend((callee_offset_known - 5_i32).to_le_bytes());
        body.push(CALL_OPCODE);
        body.extend((callee_offset_unknown - 5_i32).to_le_bytes());
        let image = pe(&[(".text", 0x1000, body.clone())]);
        let text = image.section(".text").expect("has text");
        let bytes = image.bytes_of(text);
        let known_target = BASE + 0x1010 + callee_offset_known as u64;
        let address_set: HashSet<u64> = [known_target].into_iter().collect();
        let strings = StringsTable::default();
        let (callees, refs) = scan_function(
            text,
            bytes,
            BASE + 0x1010,
            BASE + 0x1010 + body.len() as u64,
            &address_set,
            &strings,
        );
        assert_eq!(callees, [format!("0x{known_target:x}")]);
        assert!(refs.is_empty());
    }

    #[test]
    fn finds_a_rip_relative_string_reference() {
        let mut data = b"junk\0".to_vec();
        data.extend(b"CombatComponent\0");
        let string_va = BASE + 0x2000 + 5;
        let mut body = vec![0x90; 4];
        body.push(0x48);
        body.push(0x8D);
        body.push(0x05);
        let next_ip = BASE + 0x1004 + LEA_LEN as u64;
        let disp = (string_va.cast_signed() - next_ip.cast_signed()) as i32;
        body.extend(disp.to_le_bytes());
        let image = pe(&[(".text", 0x1000, body.clone()), (".rdata", 0x2000, data)]);
        let text = image.section(".text").expect("has text");
        let bytes = image.bytes_of(text);
        let strings = StringsTable::build(&image);
        let address_set = HashSet::new();
        let (callees, refs) = scan_function(
            text,
            bytes,
            BASE + 0x1004,
            BASE + 0x1004 + body.len() as u64,
            &address_set,
            &strings,
        );
        assert!(callees.is_empty());
        assert_eq!(refs, ["CombatComponent"]);
    }

    #[test]
    fn an_empty_or_backwards_range_finds_nothing() {
        let image = pe(&[(".text", 0x1000, vec![0x90; 0x10])]);
        let text = image.section(".text").expect("has text");
        let bytes = image.bytes_of(text);
        let strings = StringsTable::default();
        let address_set = HashSet::new();
        assert_eq!(
            scan_function(
                text,
                bytes,
                BASE + 0x1005,
                BASE + 0x1005,
                &address_set,
                &strings
            ),
            (Vec::new(), Vec::new())
        );
        assert_eq!(
            scan_function(
                text,
                bytes,
                BASE + 0x1005,
                BASE + 0x1000,
                &address_set,
                &strings
            ),
            (Vec::new(), Vec::new())
        );
    }
}
