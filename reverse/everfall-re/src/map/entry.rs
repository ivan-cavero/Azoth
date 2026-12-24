//! One row of entries.jsonl: everything the inventory already knows about a
//! thing, independent of what an agent has written about it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::map::area;
use crate::map::kind::Kind;

/// Every entry being assembled during `map build`, keyed by id. A
/// `BTreeMap` keeps the final write sorted with no separate sort step.
pub(crate) type Entries = BTreeMap<String, Entry>;

/// One named or numbered thing in the client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Entry {
    pub(crate) id: String,
    pub(crate) kind: Kind,
    pub(crate) name: Option<String>,
    pub(crate) area: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) wire: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) guid: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) refs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) children: Vec<String>,
}

impl Entry {
    /// A new entry with no address or file known about it yet. Its area is
    /// filled in once, from `name`, by `set_areas` at the end of the build.
    pub(crate) fn new(kind: Kind, key: &str, name: Option<String>) -> Self {
        Self {
            id: kind.id(key),
            kind,
            name,
            area: area::UNSORTED.to_owned(),
            wire: None,
            guid: None,
            refs: Vec::new(),
            children: Vec::new(),
        }
    }
}

/// Insert `entry`, or merge its refs, children and identity into an existing
/// entry with the same id. The first name, guid or wire number any source
/// gave wins; a later, different one is kept as a ref instead of silently
/// overwriting it.
pub(crate) fn upsert(entries: &mut Entries, entry: Entry) {
    match entries.get_mut(&entry.id) {
        Some(existing) => {
            match (&existing.name, &entry.name) {
                (None, Some(_)) => existing.name = entry.name,
                (Some(old), Some(new)) if *old != *new => {
                    existing.refs.push(format!("alt-name {new}"));
                }
                _ => {}
            }
            if existing.guid.is_none() {
                existing.guid = entry.guid;
            }
            if existing.wire.is_none() {
                existing.wire = entry.wire;
            }
            for r in entry.refs {
                if !existing.refs.contains(&r) {
                    existing.refs.push(r);
                }
            }
            for c in entry.children {
                if !existing.children.contains(&c) {
                    existing.children.push(c);
                }
            }
        }
        None => {
            entries.insert(entry.id.clone(), entry);
        }
    }
}

/// Every id that owns a given exact name. A name shared by more than one id
/// is ambiguous and a caller should not guess which one a bare name means.
pub(crate) fn index_by_name(entries: &Entries) -> BTreeMap<&str, Vec<&str>> {
    let mut index: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for entry in entries.values() {
        if let Some(name) = entry.name.as_deref() {
            index.entry(name).or_default().push(entry.id.as_str());
        }
    }
    index
}

/// Set every entry's area from its name, once, after every source has run.
/// A data table, route or operation name is free text (a file path, a URL, an
/// SDK operation), not a code identifier, so the rule table's substrings
/// match natural-language words far too often there (a terrain file named
/// "...mountain..." is not the mount system); those three kinds stay
/// 'unsorted' instead.
pub(crate) fn set_areas(entries: &mut Entries) {
    for entry in entries.values_mut() {
        entry.area = match entry.kind {
            Kind::DataTable | Kind::Route | Kind::Operation => area::UNSORTED.to_owned(),
            _ => area::classify(entry.name.as_deref()).to_owned(),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omits_absent_fields() {
        let entry = Entry {
            id: "wire:1".into(),
            kind: Kind::Wire,
            name: Some("RegistrationRequestMsg".into()),
            area: "world-entry".into(),
            wire: Some(1),
            guid: None,
            refs: vec![],
            children: vec![],
        };
        let text = serde_json::to_string(&entry).expect("serializes");
        assert!(!text.contains("guid"), "{text}");
        assert!(!text.contains("refs"), "{text}");
        assert!(!text.contains("children"), "{text}");
        assert_eq!(
            serde_json::from_str::<Entry>(&text).expect("round-trips"),
            entry
        );
    }

    #[test]
    fn upsert_merges_by_id_and_keeps_the_first_name() {
        let mut entries = Entries::new();
        let mut a = Entry::new(Kind::Wire, "1", Some("First".into()));
        a.refs.push("x 0x1".into());
        upsert(&mut entries, a);
        let mut b = Entry::new(Kind::Wire, "1", Some("Second".into()));
        b.refs.push("y 0x2".into());
        b.children.push("wire:2".into());
        upsert(&mut entries, b);
        let merged = &entries["wire:1"];
        assert_eq!(merged.name.as_deref(), Some("First"));
        assert_eq!(merged.refs, ["x 0x1", "alt-name Second", "y 0x2"]);
        assert_eq!(merged.children, ["wire:2"]);
    }

    #[test]
    fn index_by_name_lists_every_owner_and_classify_fills_the_area() {
        let mut entries = Entries::new();
        upsert(
            &mut entries,
            Entry::new(Kind::Wire, "1", Some("CombatComponent".into())),
        );
        upsert(
            &mut entries,
            Entry::new(Kind::Type, "g", Some("CombatComponent".into())),
        );
        upsert(&mut entries, Entry::new(Kind::Model, "m", None));
        upsert(
            &mut entries,
            Entry::new(Kind::DataTable, "p", Some("libs/mountain.xml".into())),
        );
        let index = index_by_name(&entries);
        assert_eq!(index["CombatComponent"].len(), 2);
        set_areas(&mut entries);
        assert_eq!(entries["wire:1"].area, "combat");
        assert_eq!(entries["model:m"].area, "unsorted");
        assert_eq!(entries["data-table:p"].area, "unsorted");
    }
}
