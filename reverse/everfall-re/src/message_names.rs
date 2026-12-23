//! Wire type to message name, through the client's own registration hook.
//!
//! The chain: wire type, type table GUID, the GUID's text in the image, the
//! `lea` that loads it, that per-message record function, the `call` sites that
//! reach it, the calling lambda, a pointer to the lambda (its table record), and
//! the record's thunks, one of which loads the `TypeDescriptor` that spells
//! `InstallRegistrationHook@V<Message>@<Trait>`. A type with no such chain gets
//! no name: silence, never a guess.

use std::collections::{BTreeSet, HashMap, HashSet};

use serde::Serialize;

use crate::bytes::{GUID_LEN, find_all, guid_at, i32_at, latin1, u64_at};
use crate::error::{Error, Result};
use crate::pe::Pe;
use crate::typeindex;

/// Proven before this method existed (findings/2026-10-28-wire-label-audit.md).
pub(crate) const CONTROLS: [(usize, &str); 2] = [
    (0x663, "LevelInfoChangedMsg"),
    (0x65C, "PlayerManagerSelfIdentificationMsg"),
];
const HOOK: &str = "InstallRegistrationHook";
/// A registration table row: the lambda at +0, its descriptor thunk at +8.
const ROW: usize = 48;
const ROWS: usize = 64;
/// Qwords from a record searched for descriptor thunks.
const SLOTS: usize = 8;

#[derive(Serialize)]
pub(crate) struct Row {
    wire: String,
    index: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) guid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    guid_strings: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    resolution: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    candidates: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) names: Option<Vec<Name>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) result: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<&'static str>,
}

/// One step-by-step trail from a GUID to a name.
#[derive(Serialize, Clone)]
#[expect(clippy::struct_field_names, reason = "the recorded artifact's keys")]
pub(crate) struct Name {
    pub(crate) name: String,
    #[serde(rename = "trait")]
    trait_name: String,
    guid_string: String,
    guid_form: String,
    record_fn: String,
    lambda: String,
    record: String,
    /// Qword of the record that held the thunk; -1 for the lambda's own row.
    slot: i64,
    thunk: String,
    type_descriptor: String,
    mangled: String,
}

/// What every wire type shares, gathered in one pass each over the image.
struct Index {
    /// First offset of each GUID text, plain (`false`) or in braces.
    texts: HashMap<(bool, Vec<u8>), usize>,
    /// Address of a GUID text to the `lea` sites that load it.
    loads: HashMap<u64, Vec<(u8, u64)>>,
    /// Function to the `call` sites that reach it.
    calls: HashMap<u64, Vec<u64>>,
    /// Lambda to the addresses outside `.text` that hold a pointer to it.
    pointers: HashMap<u64, Vec<u64>>,
}

/// First occurrence of every dashed GUID, plain and braced.
fn guid_texts(data: &[u8], wanted: &HashSet<Vec<u8>>) -> HashMap<(bool, Vec<u8>), usize> {
    let mut found = HashMap::new();
    for dash in find_all(data, b"-") {
        let Some(at) = dash.checked_sub(8) else {
            continue;
        };
        if !guid_at(data, at) {
            continue;
        }
        let text = &data[at..at + GUID_LEN];
        if !wanted.contains(&text.to_ascii_lowercase()) {
            continue;
        }
        found.entry((false, text.to_vec())).or_insert(at);
        if at > 0 && data[at - 1] == b'{' && data.get(at + GUID_LEN) == Some(&b'}') {
            found.entry((true, text.to_vec())).or_insert(at - 1);
        }
    }
    found
}

/// Every `lea r64,[rip+d32]` in `.text` whose target is wanted.
fn loads(pe: &Pe, wanted: &HashSet<u64>) -> Result<HashMap<u64, Vec<(u8, u64)>>> {
    let text = pe.section(".text")?;
    let code = pe.bytes_of(text);
    let mut found: HashMap<u64, Vec<(u8, u64)>> = HashMap::new();
    for (i, w) in code.windows(7).enumerate() {
        if matches!(w[0], 0x48 | 0x49 | 0x4C | 0x4D) && w[1] == 0x8D && w[2] & 0xC7 == 0x05 {
            let site = text.va + i as u64;
            let displacement = i64::from(i32::from_le_bytes([w[3], w[4], w[5], w[6]]));
            if let Some(target) = (site + 7).checked_add_signed(displacement)
                && wanted.contains(&target)
            {
                found.entry(target).or_default().push((w[0], site));
            }
        }
    }
    // The order the sites are tried in: by prefix byte, then by address.
    for sites in found.values_mut() {
        sites.sort_unstable();
    }
    Ok(found)
}

/// Every direct `call` in `.text` to a wanted function.
pub(crate) fn calls(pe: &Pe, wanted: &HashSet<u64>) -> Result<HashMap<u64, Vec<u64>>> {
    let text = pe.section(".text")?;
    let mut found: HashMap<u64, Vec<u64>> = HashMap::new();
    for (i, w) in pe.bytes_of(text).windows(5).enumerate() {
        if w[0] == 0xE8 {
            let site = text.va + i as u64;
            let displacement = i64::from(i32::from_le_bytes([w[1], w[2], w[3], w[4]]));
            if let Some(target) = (site + 5).checked_add_signed(displacement)
                && wanted.contains(&target)
            {
                found.entry(target).or_default().push(site);
            }
        }
    }
    Ok(found)
}

/// Where each wanted value is stored as a qword, at any alignment, outside `.text`.
fn pointers(pe: &Pe, wanted: &HashSet<u64>) -> Result<HashMap<u64, Vec<u64>>> {
    let text = pe.section(".text")?;
    // Testing the upper half first skips almost every position.
    let high: HashSet<u32> = wanted.iter().map(|v| (v >> 32) as u32).collect();
    let high: Vec<u32> = high.into_iter().collect();
    let mut found: HashMap<u64, Vec<u64>> = HashMap::new();
    for (at, w) in pe.data().windows(8).enumerate() {
        if !high.contains(&u32::from_le_bytes([w[4], w[5], w[6], w[7]])) {
            continue;
        }
        let value = u64::from_le_bytes([w[0], w[1], w[2], w[3], w[4], w[5], w[6], w[7]]);
        if wanted.contains(&value)
            && let Some(va) = pe.va_of(at)
            && !text.contains_va(va)
        {
            found.entry(value).or_default().push(va);
        }
    }
    Ok(found)
}

/// The texts a GUID is stored as, in the order they are tried.
fn forms(dashed: &str) -> [(bool, String); 5] {
    let (lower, upper) = (dashed.to_ascii_lowercase(), dashed.to_ascii_uppercase());
    [
        (false, dashed.to_owned()),
        (false, lower.clone()),
        (false, upper.clone()),
        (true, upper),
        (true, lower),
    ]
}

/// `lea rax,[rip+d32]`: the address it loads.
fn thunk_target(pe: &Pe, va: u64) -> Option<u64> {
    let code = pe.read_va(va, 7);
    if code.len() == 7 && code[0] == 0x48 && code[1] == 0x8D && code[2] & 0xC7 == 0x05 {
        (va + 7).checked_add_signed(i32_at(code, 3)?.into())
    } else {
        None
    }
}

/// A `TypeDescriptor` is vftable, spare, then the decorated name.
fn descriptor_name(pe: &Pe, va: u64) -> Option<String> {
    let at = pe.offset_of(va)?;
    let raw = pe.data().get(at.checked_add(16)?..)?;
    let raw = &raw[..raw.len().min(512)];
    let name = raw.split(|&b| b == 0).next()?;
    (!name.is_empty()).then(|| latin1(name))
}

/// `(message, trait)` of a registration hook's decorated name.
fn message_of(mangled: &str) -> Option<(&str, &str)> {
    let mut parts = mangled[mangled.find(HOOK)?..].split('@');
    let message = parts.by_ref().find(|p| p.starts_with('V') && p.len() > 1)?;
    Some((&message[1..], parts.next().unwrap_or_default()))
}

/// The descriptor thunk of the one table row that starts with `lambda`. Reading
/// neighbouring rows gave 796 of 7052 types two or more names on 1.460.
fn own_thunk(pe: &Pe, record: u64, lambda: u64) -> Option<u64> {
    let start = pe.offset_of(record)?;
    (0..ROWS)
        .map(|row| start + ROW * row)
        .take_while(|&at| at + ROW <= pe.data().len())
        .find(|&at| u64_at(pe.data(), at) == Some(lambda))
        .and_then(|at| u64_at(pe.data(), at + 8))
        .filter(|&thunk| thunk != 0)
}

fn unique(names: Vec<Name>) -> Vec<Name> {
    let mut seen = BTreeSet::new();
    names
        .into_iter()
        .filter(|n| seen.insert(n.name.clone()))
        .collect()
}

/// Resolve each wire type in `wires` against the type table.
pub(crate) fn resolve(pe: &Pe, table: &[String], wires: &[usize]) -> Result<Vec<Row>> {
    let dashed = |wire: usize| {
        table
            .get(wire)
            .map(|g| typeindex::dashed(&g.to_ascii_uppercase()))
    };
    let wanted = wires
        .iter()
        .filter_map(|&w| dashed(w))
        .map(|g| g.to_ascii_lowercase().into_bytes())
        .collect();
    let texts = guid_texts(pe.data(), &wanted);
    let text_vas: HashSet<u64> = texts.values().filter_map(|&at| pe.va_of(at)).collect();
    let loads = loads(pe, &text_vas)?;

    let mut records = HashSet::new();
    for &(_, site) in loads.values().flatten() {
        if let Some((start, _)) = pe.function_at(site)? {
            records.insert(start);
        }
    }
    let calls = calls(pe, &records)?;
    let mut lambdas = HashSet::new();
    for &site in calls.values().flatten() {
        if let Some((start, _)) = pe.function_at(site)? {
            lambdas.insert(start);
        }
    }
    let pointers = pointers(pe, &lambdas)?;
    let index = Index {
        texts,
        loads,
        calls,
        pointers,
    };
    wires
        .iter()
        .map(|&wire| row(pe, &index, wire, dashed(wire)))
        .collect()
}

fn row(pe: &Pe, index: &Index, wire: usize, guid: Option<String>) -> Result<Row> {
    let mut row = Row {
        wire: format!("{wire:#x}"),
        index: wire,
        guid: guid.clone(),
        guid_strings: None,
        resolution: None,
        candidates: None,
        names: None,
        result: None,
        error: None,
    };
    let Some(guid) = guid else {
        row.error = Some("index out of range for this type table");
        return Ok(row);
    };
    let hits: Vec<(u64, String)> = forms(&guid)
        .into_iter()
        .filter_map(|(braced, text)| {
            let at = *index.texts.get(&(braced, text.clone().into_bytes()))?;
            let text = if braced { format!("{{{text}}}") } else { text };
            Some((pe.va_of(at)?, text))
        })
        .collect();
    row.guid_strings = Some(hits.iter().map(|(va, _)| format!("{va:#x}")).collect());
    if hits.is_empty() {
        row.result = Some("no-guid-string");
        return Ok(row);
    }

    let (mut scanned, mut owned) = (Vec::new(), Vec::new());
    for (guid_va, form) in &hits {
        for &(_, site) in index.loads.get(guid_va).into_iter().flatten() {
            let Some((record_fn, _)) = pe.function_at(site)? else {
                continue;
            };
            for &call in index.calls.get(&record_fn).into_iter().flatten() {
                let Some((lambda, _)) = pe.function_at(call)? else {
                    continue;
                };
                for &record in index.pointers.get(&lambda).into_iter().flatten() {
                    let at = pe
                        .offset_of(record)
                        .filter(|at| at + SLOTS * 8 <= pe.data().len())
                        .ok_or_else(|| Error::new(format!("record {record:#x} is cut short")))?;
                    let name = |thunk: u64, slot: i64| {
                        let descriptor = thunk_target(pe, thunk)?;
                        let mangled = descriptor_name(pe, descriptor)?;
                        let (message, trait_name) = message_of(&mangled)?;
                        Some(Name {
                            name: message.to_owned(),
                            trait_name: trait_name.to_owned(),
                            guid_string: format!("{guid_va:#x}"),
                            guid_form: form.clone(),
                            record_fn: format!("{record_fn:#x}"),
                            lambda: format!("{lambda:#x}"),
                            record: format!("{record:#x}"),
                            slot,
                            thunk: format!("{thunk:#x}"),
                            type_descriptor: format!("{descriptor:#x}"),
                            mangled,
                        })
                    };
                    for slot in 0..SLOTS {
                        let thunk = u64_at(pe.data(), at + 8 * slot).unwrap_or(0);
                        if thunk != 0 {
                            scanned.extend(name(thunk, i64::try_from(slot).unwrap_or(i64::MAX)));
                        }
                    }
                    owned.extend(own_thunk(pe, record, lambda).and_then(|thunk| name(thunk, -1)));
                }
            }
        }
    }
    let scanned = unique(scanned);
    let mut owned = unique(owned);
    // One owner beats the neighbour scan; otherwise the candidates are honest.
    if owned.len() == 1 {
        row.resolution = Some("entry-match");
        row.candidates = Some(scanned.iter().map(|n| n.name.clone()).collect());
    } else {
        row.resolution = Some(if scanned.is_empty() {
            "none"
        } else {
            "slot-scan"
        });
        owned = scanned;
    }
    row.result = Some(if owned.is_empty() {
        "no-hook-record"
    } else {
        "named"
    });
    row.names = Some(owned);
    Ok(row)
}

impl Row {
    pub(crate) fn index(&self) -> usize {
        self.index
    }
}

/// The recorded artifact.
#[derive(Serialize)]
pub(crate) struct Table {
    build_sha256: String,
    wire_types: usize,
    pub(crate) named: usize,
    pub(crate) rows: Vec<Row>,
}

pub(crate) fn table(pe: &Pe, type_table: &[String]) -> Result<Table> {
    let wires: Vec<usize> = (0..type_table.len()).collect();
    let rows = resolve(pe, type_table, &wires)?;
    Ok(Table {
        build_sha256: pe.sha256().to_owned(),
        wire_types: rows.len(),
        named: rows.iter().filter(|r| r.result == Some("named")).count(),
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pe::synthetic::{BASE, pe};

    const GUID: &str = "0bcab3ac-6abb-4462-9253-44565e6bd8d8";

    fn relative(from_end: u64, to: u64) -> [u8; 4] {
        (to.wrapping_sub(from_end) as i32).to_le_bytes()
    }

    #[test]
    fn walks_from_a_wire_type_to_the_hook_name() {
        const TEXT: u64 = BASE + 0x1000;
        const DATA: u64 = BASE + 0x3000;
        let (record_fn, lambda, thunk) = (TEXT, TEXT + 0x20, TEXT + 0x40);
        let descriptor = DATA + 0x80;

        let mut code = vec![0xCC_u8; 0x60];
        code[0..3].copy_from_slice(&[0x48, 0x8D, 0x0D]);
        code[3..7].copy_from_slice(&relative(record_fn + 7, DATA));
        code[0x20] = 0xE8;
        code[0x21..0x25].copy_from_slice(&relative(lambda + 5, record_fn));
        code[0x40..0x43].copy_from_slice(&[0x48, 0x8D, 0x05]);
        code[0x43..0x47].copy_from_slice(&relative(thunk + 7, descriptor));

        let mut data = vec![0_u8; 0x140];
        data[..36].copy_from_slice(GUID.as_bytes());
        data[0x40..0x48].copy_from_slice(&lambda.to_le_bytes());
        data[0x48..0x50].copy_from_slice(&thunk.to_le_bytes());
        let mangled = b".?AV<lambda_1>@?1???$InstallRegistrationHook@VPingMsg@Trait@@@Ns@@YA_NXZ@";
        data[0x90..0x90 + mangled.len()].copy_from_slice(mangled);

        let pdata = [(0x1000_u32, 0x1010_u32), (0x1020, 0x1030)]
            .into_iter()
            .flat_map(|(a, b)| [a, b, 0].into_iter().flat_map(u32::to_le_bytes))
            .collect();
        let pe = pe(&[
            (".text", 0x1000, code),
            (".pdata", 0x2000, pdata),
            (".rdata", 0x3000, data),
        ]);
        let table = [typeindex::bare(GUID), "0".repeat(32)];
        let rows = resolve(&pe, &table, &[0, 1, 9]).expect("resolves");

        assert_eq!(rows[0].result, Some("named"));
        assert_eq!(rows[0].resolution, Some("entry-match"));
        let name = &rows[0].names.as_ref().expect("named")[0];
        assert_eq!(
            (name.name.as_str(), name.trait_name.as_str()),
            ("PingMsg", "Trait")
        );
        assert_eq!((name.slot, name.guid_form.as_str()), (-1, GUID));
        assert_eq!(rows[1].result, Some("no-guid-string"));
        assert!(rows[2].guid.is_none() && rows[2].error.is_some());
    }
}
