//! MSVC RTTI names and complete object locators.
//!
//! Measured: the game is built without vftable RTTI. Every locator belongs to an
//! imported CRT class, so this is a pool of type names, not of game classes.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::bytes::{find_all, latin1, u32_at};
use crate::error::{Error, Result};
use crate::pe::{Pe, Section};

const CONCLUSION: &str = "Game code is compiled without vftable RTTI (/GR-): 4,820 TypeDescriptors exist but all 1,959 COLs belong to imported-CRT classes (0 vftable entries inside .text). RTTI class recovery cannot name game classes on this build; use the AZ reflection registry and string references instead.";
const NOTE: &str = "Candidate pool only (regenerable with everfall-re rtti). Names are RTTI metadata from the exe; a name is CONFIRMED into research/atlas/client-functions.json only with a second agreeing signal.";

#[derive(Serialize, Deserialize)]
pub(crate) struct Scan {
    pub(crate) exe_sha256_prefix: String,
    measured_conclusion: String,
    pub(crate) td_names: Vec<TypeName>,
    pub(crate) classes: Vec<Class>,
    note: String,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct TypeName {
    pub(crate) td_va: String,
    pub(crate) name: String,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Class {
    name: String,
    td_va: String,
    col_va: String,
    vftable_va: String,
    slots_in_text: usize,
}

/// `GridMate@@` part of `.?AVReplicaChunk@GridMate@@` becomes `GridMate::ReplicaChunk`.
fn demangle(body: &[u8]) -> String {
    let body = latin1(body);
    let body = body.strip_suffix("@@").unwrap_or(&body);
    let parts: Vec<&str> = body.split('@').filter(|p| !p.is_empty()).rev().collect();
    if parts.is_empty() {
        body.to_owned()
    } else {
        parts.join("::")
    }
}

/// `(offset of ".?A", decorated name)` for every `.?A[VUW]<digit>?<name>@@\0`.
fn decorated_names(data: &[u8]) -> Vec<(usize, &[u8])> {
    let mut found = Vec::new();
    let mut consumed = 0;
    for at in find_all(data, b".?A") {
        if at < consumed || !matches!(data.get(at + 3), Some(b'V' | b'U' | b'W')) {
            continue;
        }
        let Some(length) = data[at + 4..].iter().position(|&b| b == 0) else {
            continue;
        };
        let end = at + 4 + length;
        let mut body = &data[at + 4..end];
        // An optional digit belongs to the prefix when a name remains after it.
        if body.len() > 3 && body[0].is_ascii_digit() {
            body = &body[1..];
        }
        if body.len() >= 3 && body.ends_with(b"@@") {
            found.push((at, body));
            consumed = end + 1;
        }
    }
    found
}

/// File offset of `va`, counting only bytes that are also loaded.
fn offset(pe: &Pe, va: u64) -> Result<usize> {
    pe.sections
        .iter()
        .find(|s| s.contains_va(va) && va - s.va < s.rsize as u64)
        .map(|s| s.raw + (va - s.va) as usize)
        .ok_or_else(|| Error::new(format!("address {va:#x} has no bytes on disk")))
}

/// For each wanted value found at a `width`-aligned offset, the addresses that
/// hold it; values in the order first met.
fn holders(
    pe: &Pe,
    sections: &[&Section],
    width: usize,
    wanted: &HashSet<u64>,
) -> Vec<(u64, Vec<u64>)> {
    let mut slot: HashMap<u64, usize> = HashMap::new();
    let mut found: Vec<(u64, Vec<u64>)> = Vec::new();
    for section in sections {
        for (index, word) in pe.bytes_of(section).chunks_exact(width).enumerate() {
            let mut bytes = [0; 8];
            bytes[..width].copy_from_slice(word);
            let value = u64::from_le_bytes(bytes);
            if wanted.contains(&value) {
                let at = *slot.entry(value).or_insert_with(|| {
                    found.push((value, Vec::new()));
                    found.len() - 1
                });
                found[at].1.push(section.va + (index * width) as u64);
            }
        }
    }
    found
}

pub(crate) fn scan(pe: &Pe) -> Result<Scan> {
    let sections: Vec<&Section> = pe
        .sections
        .iter()
        .filter(|s| matches!(s.name.as_str(), ".rdata" | ".data" | "_RDATA") && s.rsize > 0)
        .collect();
    let base = pe.image_base;
    let text = pe.section(".text")?;

    // A TypeDescriptor is vftable, spare, name.
    let mut descriptors: Vec<(u64, String)> = Vec::new();
    let mut by_va: HashMap<u64, usize> = HashMap::new();
    for section in &sections {
        for (at, body) in decorated_names(pe.bytes_of(section)) {
            let Some(va) = (section.va + at as u64).checked_sub(0x10) else {
                continue;
            };
            by_va.entry(va).or_insert_with(|| {
                descriptors.push((va, demangle(body)));
                descriptors.len() - 1
            });
        }
    }

    // A locator is six u32: signature 1, two offsets, descriptor RVA, ...
    let rvas = by_va.keys().filter_map(|va| va.checked_sub(base)).collect();
    let mut locators: Vec<(u64, u64)> = Vec::new();
    let mut known = HashSet::new();
    for (rva, spots) in holders(pe, &sections, 4, &rvas) {
        for spot in spots {
            let Some(locator) = spot.checked_sub(0xC) else {
                continue;
            };
            if u32_at(pe.data(), offset(pe, locator)?) == Some(1) && known.insert(locator) {
                locators.push((locator, base + rva));
            }
        }
    }
    let descriptor_of: HashMap<u64, u64> = locators.iter().copied().collect();

    let mut classes = Vec::new();
    for (locator, spots) in holders(pe, &sections, 8, &known) {
        let (Some(&spot), Some(&descriptor)) = (spots.first(), descriptor_of.get(&locator)) else {
            continue;
        };
        let vftable = spot + 8;
        let start = offset(pe, vftable)?;
        let slots_in_text = (0..256)
            .map_while(|k| u32_at(pe.data(), start + k * 4))
            .take_while(|&rva| {
                base.checked_add(rva.into())
                    .is_some_and(|va| text.contains_va(va))
            })
            .count();
        let name = by_va
            .get(&descriptor)
            .map(|&i| descriptors[i].1.clone())
            .ok_or_else(|| Error::new("a locator names an unknown descriptor"))?;
        classes.push(Class {
            name,
            td_va: format!("{descriptor:#x}"),
            col_va: format!("{locator:#x}"),
            vftable_va: format!("{vftable:#x}"),
            slots_in_text,
        });
    }

    descriptors.sort_by(|a, b| a.1.cmp(&b.1));
    Ok(Scan {
        exe_sha256_prefix: pe.sha256()[..16].to_owned(),
        measured_conclusion: CONCLUSION.to_owned(),
        td_names: descriptors
            .into_iter()
            .map(|(va, name)| TypeName {
                td_va: format!("{va:#x}"),
                name,
            })
            .collect(),
        classes,
        note: NOTE.to_owned(),
    })
}

impl Scan {
    /// The invariants of the recorded scan.
    pub(crate) fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if self.td_names.len() < 4000 {
            problems.push(format!(
                "{} TypeDescriptor names, expected 4000",
                self.td_names.len()
            ));
        }
        for needle in ["MeshComponentRenderNode", "GridMate", "AZStd"] {
            if !self.td_names.iter().any(|t| t.name.contains(needle)) {
                problems.push(format!("no type name contains {needle}"));
            }
        }
        if self.classes.len() < 1000 {
            problems.push(format!(
                "{} locator classes, expected 1000",
                self.classes.len()
            ));
        }
        if self.classes.iter().any(|c| c.slots_in_text != 0) {
            problems.push("a locator class has vftable entries in .text".to_owned());
        }
        problems
    }

    pub(crate) fn summary(&self) -> String {
        format!(
            "{} type names, {} locator classes",
            self.td_names.len(),
            self.classes.len()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pe::synthetic::{BASE, pe};

    #[test]
    fn follows_a_descriptor_to_its_locator_and_vftable() {
        let rva = 0x1000_u32;
        let mut data = vec![0_u8; 0x80];
        // Descriptor at 0, its name at 0x10.
        data[0x10..0x22].copy_from_slice(b".?AVThing@Space@@\0");
        // Locator at 0x30: signature 1, descriptor RVA at +12.
        data[0x30..0x34].copy_from_slice(&1_u32.to_le_bytes());
        data[0x3C..0x40].copy_from_slice(&rva.to_le_bytes());
        // Pointer to the locator, then a vftable with one slot inside .text.
        data[0x50..0x58].copy_from_slice(&(BASE + u64::from(rva) + 0x30).to_le_bytes());
        data[0x58..0x5C].copy_from_slice(&0x2000_u32.to_le_bytes());
        let pe = pe(&[(".rdata", rva, data), (".text", 0x2000, vec![0; 16])]);
        let found = scan(&pe).expect("scans");
        assert_eq!(found.td_names[0].name, "Space::Thing");
        assert_eq!(found.classes.len(), 1);
        assert_eq!(found.classes[0].slots_in_text, 1);
        assert_eq!(found.exe_sha256_prefix.len(), 16);
    }

    #[test]
    fn names_need_the_closing_marks() {
        let found = decorated_names(b".?AVA@@\0.?AU1B@@\0.?AV@@\0.?AVcut@\0.?AXn@@\0.?AVopen");
        let bodies: Vec<&[u8]> = found.into_iter().map(|(_, body)| body).collect();
        assert_eq!(bodies, [b"A@@".as_slice(), b"B@@"]);
    }
}
