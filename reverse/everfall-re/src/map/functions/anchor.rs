//! The strongest signal for area classification: an address the entity map
//! already ties to a named, classified thing. `research/atlas/map/
//! entries.jsonl` records a hook, a factory, a constructor or a vtable slot
//! as a ref on the entry it belongs to (see that file's README); an anchor
//! is one of those addresses, carrying the entry's own area.

use std::collections::HashMap;

use crate::map::area;
use crate::map::entry::Entry;
use crate::map::functions::parse_va;
use crate::map::kind::Kind;

/// One address tied to a named, classified thing.
#[derive(Debug, Clone)]
pub(crate) struct Anchor {
    pub(crate) area: String,
    pub(crate) reason: String,
}

/// Ref prefixes that name a `.text` function address on any entry: a wire
/// or trait's resolution trail (`record_fn`, `lambda`, `thunk`) and a
/// facet's own factory. `va` is included only for `Kind::Function`, the one
/// kind whose own address (not some unrelated data string) is what `va`
/// names (see `map::sources::functions`).
const FUNCTION_REF_PREFIXES: [&str; 4] = ["record_fn ", "lambda ", "thunk ", "facet-factory "];

fn ref_va(r: &str) -> Option<u64> {
    FUNCTION_REF_PREFIXES
        .iter()
        .find_map(|prefix| r.strip_prefix(prefix))
        .and_then(parse_va)
}

/// Every address an entry's refs name as a function, mapped to that entry's
/// own area. An entry with no area guess (`unsorted`) carries no signal and
/// is skipped; the first entry to name a given address wins, so a shared
/// thunk keeps the area of whichever entry `entries.jsonl` lists first.
pub(crate) fn collect(entries: &[Entry]) -> HashMap<u64, Anchor> {
    let mut anchors = HashMap::new();
    for entry in entries {
        if entry.area == area::UNSORTED {
            continue;
        }
        let mut vas: Vec<u64> = entry.refs.iter().filter_map(|r| ref_va(r)).collect();
        if entry.kind == Kind::Function {
            vas.extend(
                entry
                    .refs
                    .iter()
                    .filter_map(|r| r.strip_prefix("va "))
                    .filter_map(parse_va),
            );
        }
        for va in vas {
            anchors.entry(va).or_insert_with(|| Anchor {
                area: entry.area.clone(),
                reason: format!("entry {}", entry.id),
            });
        }
    }
    anchors
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::entry::Entry;

    fn entry(id: &str, kind: Kind, area: &str, refs: &[&str]) -> Entry {
        let mut e = Entry::new(kind, "key", None);
        e.id = id.to_owned();
        e.area = area.to_owned();
        e.refs = refs.iter().map(|r| (*r).to_owned()).collect();
        e
    }

    #[test]
    fn a_wire_entrys_record_fn_becomes_an_anchor_but_its_unsorted_va_ref_does_not() {
        let entries = vec![
            entry("wire:1", Kind::Wire, "movement", &["record_fn 0x140001000"]),
            entry("enum:X", Kind::Enum, "unsorted", &["va 0x140002000"]),
        ];
        let anchors = collect(&entries);
        assert_eq!(anchors.len(), 1);
        assert_eq!(anchors[&0x0001_4000_1000].area, "movement");
        assert_eq!(anchors[&0x0001_4000_1000].reason, "entry wire:1");
    }

    #[test]
    fn a_function_entrys_own_va_becomes_an_anchor() {
        let entries = vec![entry(
            "function:combat_tick",
            Kind::Function,
            "combat",
            &["va 0x140003000"],
        )];
        let anchors = collect(&entries);
        assert_eq!(anchors[&0x0001_4000_3000].area, "combat");
    }

    #[test]
    fn the_first_entry_to_name_an_address_wins() {
        let entries = vec![
            entry("wire:1", Kind::Wire, "movement", &["thunk 0x140004000"]),
            entry("wire:2", Kind::Wire, "combat", &["thunk 0x140004000"]),
        ];
        let anchors = collect(&entries);
        assert_eq!(anchors[&0x0001_4000_4000].area, "movement");
    }
}
