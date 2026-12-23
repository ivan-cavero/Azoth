//! AZ type registry: the name and GUID pairs of the type descriptors in the image.
//!
//! A descriptor is `<name>\0<padding>{GUID}`, or `<name>\0<padding>` then a block
//! of in-image function pointers then `{GUID}`. Only the brace-wrapped form is
//! read: a bare GUID next to a name is often unrelated. Measured on 1.460
//! (`30fe6461`): the longest block of a confirmed pairing is 28 pointers, and the
//! pointer form agreed with the `.rdata` wire names 12 of 13 times, against 58
//! of 60 for the padding form.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde::Serialize;

use crate::bytes::{GUID_LEN, braced_guid_at, find_all, latin1, u64_at};
use crate::json;
use crate::pe::Pe;
use crate::typeindex;

const COMMENT: &str = "Every AZ type this build registers, as name + GUID, read from the brace-wrapped '<name>\\0<padding>[<field block>]{GUID}' descriptor form in .rdata (the only trustworthy pairing; see `everfall-re az-types`). The field block is the descriptor's own run of in-image pointers and is empty when the type registers no callbacks, which is why both a NUL-padded and a pointer-separated interstice occur. A name can map to SEVERAL GUIDs -- 'Transform' is both the AZ math struct and a reflected type -- so disambiguate with another signal. 'wire_type' is the index into the per-build type table, present only for types the table knows. This file supersedes the shifted GUID list in the old local_player_has_no_physics_20261004 atlas note.";

const NAME_MIN: usize = 3;
const NAME_MAX: usize = 90;
/// Longest pointer block taken for a descriptor. Above it sit data tables.
const MAX_FIELD_BLOCK: usize = 32;

/// GUIDs read by hand from the byte dump. A scan that misses one is wrong.
/// The last three are pointer-form anchors on 1.460 (wires 7048, 2780 and 689).
const PINNED: [(&str, &str); 17] = [
    (
        "GameRigidBodyConfig",
        "0bcab3ac-6abb-4462-9253-44565e6bd8d8",
    ),
    (
        "GameRigidBodyClientFacetConfig",
        "0e0edeca-8336-45fd-9c33-052d2fb23b4e",
    ),
    (
        "GameRigidBodyServerFacetConfig",
        "0c1f07a3-01d4-426f-b853-3b2ff9979913",
    ),
    (
        "GameRigidBodyComponentBase",
        "a35838bf-c2ed-473a-b137-f9ced18de074",
    ),
    (
        "GameRigidBodyComponent",
        "5ba2d1fc-db9d-4b81-88c9-89787d5c19f1",
    ),
    (
        "GameRigidBodyComponentClientFacet",
        "4a3df78e-c81d-4f7c-bffa-cdd2a16b329e",
    ),
    (
        "CharacterControllerComponent",
        "e9d84b77-422a-4dcb-9eff-708120b1b1a0",
    ),
    (
        "CharacterControllerConfig",
        "cc8afebd-5f7a-4e63-a472-ffc8591db051",
    ),
    (
        "CharacterPhysicsComponent",
        "d707d6c5-3efa-4275-82eb-a954f845d324",
    ),
    ("CharacterComponent", "15407caa-4970-4d06-8b5c-612fba11bb45"),
    (
        "CharacterComponentClientFacet",
        "8817475c-56be-46f3-9597-ff325929461e",
    ),
    (
        "CharacterComponentServerFacet",
        "e9c20ecf-9de9-4969-b76d-91582ed7294d",
    ),
    (
        "PlayerInputFiltersComponent",
        "6585d0e9-22e5-44eb-994e-cc80229fcd68",
    ),
    (
        "NetBindingComponent",
        "e9ca5d63-ed2d-4b59-b3c4-ebcd4a0013e4",
    ),
    (
        "GlobalStorageComponentClientFacet_ReceiveStorageSearchItems",
        "aa0a0b64-475a-4828-a050-7b1a3f045493",
    ),
    (
        "PlayerPositionTrackingComponentServerFacet_RequestAISpawnManagerDebugInfo",
        "6eb512fd-da31-4243-82ae-fb8903e9ea77",
    ),
    (
        "HubEndpointSharingTrait",
        "36a8e1bc-c145-4bd1-8354-78c8b644decd",
    ),
];

/// Pairs an older atlas entry had wrong, kept so the correction can be audited.
const SUPERSEDED: &[(&str, &str)] = &[
    (
        "0bcab3ac-6abb-4462-9253-44565e6bd8d8",
        "GameRigidBodyConfig, NOT GameRigidBodyClientFacetConfig",
    ),
    (
        "0c1f07a3-01d4-426f-b853-3b2ff9979913",
        "GameRigidBodyServerFacetConfig, NOT GameRigidBodyComponentBase",
    ),
    (
        "0e0edeca-8336-45fd-9c33-052d2fb23b4e",
        "GameRigidBodyClientFacetConfig, NOT GameRigidBodyServerFacetConfig",
    ),
    (
        "824e1e63-89eb-49fd-8d85-64aa899a61ca",
        "RockNRoll::CharacterSupportInfo, NOT CharacterControllerConfig",
    ),
    (
        "b1237004-14e1-4327-8774-d2c5796230e7",
        "absent from this build (no name pairs with it)",
    ),
];

#[derive(Serialize)]
pub(crate) struct Registry {
    #[serde(rename = "$comment")]
    comment: &'static str,
    pub(crate) build_sha256: String,
    pub(crate) names: usize,
    pub(crate) entries: usize,
    pub(crate) pointer_form_entries: usize,
    #[serde(serialize_with = "json::pairs")]
    superseded_wrong_pairings: &'static [(&'static str, &'static str)],
    field_block_conflicts: Vec<Conflict>,
    pub(crate) types: Vec<Type>,
}

#[derive(Serialize)]
#[expect(clippy::struct_field_names, reason = "the recorded artifact's keys")]
pub(crate) struct Type {
    pub(crate) name: String,
    pub(crate) guid: String,
    wire_type: Option<usize>,
    in_type_table: bool,
}

#[derive(Serialize)]
struct Conflict {
    name: String,
    guid: String,
    named_by: Vec<String>,
}

fn is_name_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"_:<>@, ".contains(&b)
}

/// Start of the run of name bytes that ends at `end`, not before `floor`.
fn run_start(data: &[u8], end: usize, floor: usize) -> usize {
    let mut start = end;
    while start > floor && is_name_byte(data[start - 1]) {
        start -= 1;
    }
    start
}

fn zeros_start(data: &[u8], end: usize) -> usize {
    let mut at = end;
    while at > 0 && data[at - 1] == 0 {
        at -= 1;
    }
    at
}

/// Every braced GUID, in order, without overlaps.
fn braced_guids(data: &[u8]) -> impl Iterator<Item = (usize, String)> + '_ {
    let mut next = 0;
    find_all(data, b"{").filter_map(move |at| {
        if at < next || !braced_guid_at(data, at) {
            return None;
        }
        next = at + GUID_LEN + 2;
        let guid = latin1(&data[at + 1..at + 1 + GUID_LEN]);
        Some((at, guid.to_ascii_lowercase()))
    })
}

/// Name, one to sixteen NULs, braced GUID.
fn padded_pairs(data: &[u8]) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut consumed = 0;
    for (brace, guid) in braced_guids(data) {
        let end = zeros_start(data, brace);
        if !(1..=16).contains(&(brace - end)) || end < consumed {
            continue;
        }
        // The leftmost start that begins like a name and leaves at most 91 bytes.
        let floor = consumed.max(end.saturating_sub(NAME_MAX + 1));
        let start = (run_start(data, end, floor)..end.saturating_sub(NAME_MIN - 1))
            .find(|&i| data[i].is_ascii_alphabetic() || data[i] == b'_');
        if let Some(start) = start {
            found.push((latin1(&data[start..end]).trim().to_owned(), guid));
            consumed = brace + GUID_LEN + 2;
        }
    }
    found
}

/// Name, NULs, the record's pointer block, braced GUID. Every condition must
/// hold; a candidate that fails one is dropped, never guessed.
fn pointer_block_pairs(data: &[u8], image: std::ops::Range<u64>) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for (brace, guid) in braced_guids(data) {
        // Descriptor records are 8-byte aligned.
        if !brace.is_multiple_of(8) {
            continue;
        }
        let (mut cursor, mut words) = (brace, 0_usize);
        while cursor >= 8 {
            let Some(value) = u64_at(data, cursor - 8) else {
                break;
            };
            if !image.contains(&value) || !value.is_multiple_of(4) {
                break;
            }
            cursor -= 8;
            words += 1;
        }
        if !(1..=MAX_FIELD_BLOCK).contains(&words) || cursor < 1 || data[cursor - 1] != 0 {
            continue;
        }
        let end = zeros_start(data, cursor);
        let start = run_start(data, end, 0);
        let name = &data[start..end];
        if !(NAME_MIN..=NAME_MAX).contains(&name.len())
            || !start.is_multiple_of(8)
            // The tail of a longer printable run is not a name.
            || (start > 0 && (0x20..0x7F).contains(&data[start - 1]))
            || !(name[0].is_ascii_alphabetic() || name[0] == b'_')
            // A bare hex run is a GUID or hash fragment, never a type name.
            || (name.len() >= 8 && name.iter().all(u8::is_ascii_hexdigit))
        {
            continue;
        }
        found.push((latin1(name), guid));
    }
    found
}

fn add(found: &mut BTreeMap<String, Vec<String>>, name: String, guid: String) -> bool {
    let guids = found.entry(name).or_default();
    let new = !guids.contains(&guid);
    if new {
        guids.push(guid);
    }
    new
}

pub(crate) fn scan(pe: &Pe, table: &[String]) -> Registry {
    let data = pe.data();
    let mut found = BTreeMap::new();
    let mut owners: HashMap<String, BTreeSet<String>> = HashMap::new();
    for (name, guid) in padded_pairs(data) {
        owners.entry(guid.clone()).or_default().insert(name.clone());
        add(&mut found, name, guid);
    }
    // One GUID has one registered name, so a pointer-form pair never renames one.
    let mut by_name: Vec<(String, Vec<String>)> = Vec::new();
    let mut slot: HashMap<String, usize> = HashMap::new();
    let mut seen = HashSet::new();
    for (name, guid) in pointer_block_pairs(data, pe.image_base..pe.image_end()) {
        if seen.insert((name.clone(), guid.clone())) {
            let at = *slot.entry(name.clone()).or_insert_with(|| {
                by_name.push((name.clone(), Vec::new()));
                by_name.len() - 1
            });
            by_name[at].1.push(guid);
        }
    }
    let mut pointer_form_entries = 0;
    let mut conflicts = Vec::new();
    for (name, guids) in by_name {
        for guid in guids {
            match owners.get(&guid) {
                Some(named_by) if !named_by.contains(&name) => conflicts.push(Conflict {
                    name: name.clone(),
                    guid,
                    named_by: named_by.iter().cloned().collect(),
                }),
                _ => pointer_form_entries += usize::from(add(&mut found, name.clone(), guid)),
            }
        }
    }

    let positions = typeindex::positions(table);
    let names = found.len();
    let mut types = Vec::new();
    for (name, guids) in found {
        for guid in guids {
            let wire_type = positions.get(typeindex::bare(&guid).as_str()).copied();
            types.push(Type {
                name: name.clone(),
                guid,
                wire_type,
                in_type_table: wire_type.is_some(),
            });
        }
    }
    Registry {
        comment: COMMENT,
        build_sha256: pe.sha256().to_owned(),
        names,
        entries: types.len(),
        pointer_form_entries,
        superseded_wrong_pairings: SUPERSEDED,
        field_block_conflicts: conflicts,
        types,
    }
}

impl Registry {
    pub(crate) fn problems(&self) -> Vec<String> {
        PINNED
            .iter()
            .filter(|(name, guid)| {
                !self
                    .types
                    .iter()
                    .any(|t| t.name == *name && t.guid == *guid)
            })
            .map(|(name, guid)| format!("{name}: the scan does not pair it with {guid}"))
            .collect()
    }

    pub(crate) fn summary(&self) -> String {
        let in_table = self.types.iter().filter(|t| t.in_type_table).count();
        format!(
            "{} names, {} name+guid entries ({} from the pointer-block form), {in_table} in the type table",
            self.names, self.entries, self.pointer_form_entries
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pe::synthetic::{BASE, pe};

    const A: &str = "0bcab3ac-6abb-4462-9253-44565e6bd8d8";
    const B: &str = "0E0EDECA-8336-45FD-9C33-052D2FB23B4E";

    /// `name\0`, padded to 8, then `pointers`, then `{guid}\0`, padded to 8.
    fn record(name: &str, pointers: usize, guid: &str) -> Vec<u8> {
        let mut out = name.as_bytes().to_vec();
        out.push(0);
        out.resize(out.len().next_multiple_of(8), 0);
        for _ in 0..pointers {
            out.extend((BASE + 0x1000).to_le_bytes());
        }
        out.extend(format!("{{{guid}}}\0").bytes());
        out.resize(out.len().next_multiple_of(8), 0);
        out
    }

    fn names(records: &[Vec<u8>]) -> (Vec<(String, String)>, usize, usize) {
        let pe = pe(&[(".rdata", 0x1000, records.concat())]);
        let registry = scan(&pe, &[typeindex::bare(A)]);
        let pairs = registry
            .types
            .iter()
            .map(|t| (t.name.clone(), t.guid.clone()))
            .collect();
        (
            pairs,
            registry.pointer_form_entries,
            registry.field_block_conflicts.len(),
        )
    }

    #[test]
    fn reads_both_descriptor_forms() {
        let (pairs, from_block, conflicts) =
            names(&[record("Padded", 0, A), record("Blocked", 3, B)]);
        assert_eq!(
            pairs,
            [
                ("Blocked".into(), B.to_ascii_lowercase()),
                ("Padded".into(), A.into())
            ]
        );
        assert_eq!((from_block, conflicts), (1, 0));
    }

    #[test]
    fn a_pointer_block_never_renames_a_guid() {
        let (pairs, _, conflicts) = names(&[record("First", 0, A), record("Second", 2, A)]);
        assert_eq!(pairs, [("First".into(), A.into())]);
        assert_eq!(conflicts, 1);
    }

    #[test]
    fn refuses_fragments_and_oversized_blocks() {
        let (pairs, ..) = names(&[
            record("7E3497006D14", 6, A),
            record("TooMany", MAX_FIELD_BLOCK + 1, B),
            record("ab", 0, A),
        ]);
        assert!(pairs.is_empty(), "{pairs:?}");
    }

    #[test]
    fn a_long_run_keeps_only_the_tail_the_pattern_reaches() {
        let long = "x".repeat(120);
        let (pairs, ..) = names(&[record(&long, 0, A)]);
        assert_eq!(pairs[0].0.len(), NAME_MAX + 1);
    }
}
