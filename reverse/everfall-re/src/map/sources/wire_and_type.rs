//! Wire types and reflected types: wire-type-names.json and
//! message-names.json for every wire index, az-type-registry.json for the
//! types that have none. Wire index first, GUID second: the two files that
//! name wires already carry a wire index for every one of them, so merging
//! az-type-registry's (name, guid, `wire_type`) rows onto the matching wire
//! entry is immediate, and anything left over is a type with no wire number.

use std::path::Path;

use serde::Deserialize;

use crate::error::{Error, Result, read};
use crate::map::entry::{Entries, Entry, upsert};
use crate::map::kind::Kind;

const ZERO_GUID: &str = "00000000-0000-0000-0000-000000000000";

#[derive(Deserialize)]
struct WireNamesFile {
    names: Vec<WireName>,
}

#[derive(Deserialize)]
struct WireName {
    wire_type: u32,
    guid: String,
    name: Option<String>,
}

#[derive(Deserialize)]
struct MessageNamesFile {
    rows: Vec<MessageRow>,
}

#[derive(Deserialize)]
struct MessageRow {
    index: u32,
    #[serde(default)]
    names: Vec<NameTrail>,
}

/// One hook-resolution trail message-names.json records for a wire type. The
/// fields map directly to call sites, lambdas and thunks in the client, kept
/// as refs so `map next` can print them.
#[derive(Deserialize)]
struct NameTrail {
    name: String,
    #[serde(rename = "trait")]
    trait_name: String,
    #[serde(default)]
    record_fn: Option<String>,
    #[serde(default)]
    lambda: Option<String>,
    #[serde(default)]
    thunk: Option<String>,
    #[serde(default)]
    type_descriptor: Option<String>,
    #[serde(default)]
    guid_string: Option<String>,
}

#[derive(Deserialize)]
struct AzRegistryFile {
    types: Vec<AzType>,
}

#[derive(Deserialize)]
struct AzType {
    name: String,
    guid: String,
    wire_type: Option<u32>,
}

fn load<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    serde_json::from_slice(&read(path)?).map_err(|e| Error::new(format!("{}: {e}", path.display())))
}

/// Insert every wire entry (named or not), then merge in every type that has
/// a wire number, then add every type that does not.
pub(crate) fn build(derived: &Path, atlas: &Path, entries: &mut Entries) -> Result<()> {
    let wire_names: WireNamesFile = load(&derived.join("wire-type-names.json"))?;
    for row in wire_names.names {
        let mut entry = Entry::new(Kind::Wire, &row.wire_type.to_string(), row.name);
        entry.wire = Some(row.wire_type);
        if row.guid != ZERO_GUID {
            entry.guid = Some(row.guid);
        }
        upsert(entries, entry);
    }

    let message_names: MessageNamesFile = load(&derived.join("message-names.json"))?;
    for row in message_names.rows {
        let Some(first) = row.names.first() else {
            continue;
        };
        let mut entry = Entry::new(Kind::Wire, &row.index.to_string(), Some(first.name.clone()));
        entry.wire = Some(row.index);
        for trail in &row.names {
            entry.refs.push(format!("trait {}", trail.trait_name));
            for (label, va) in [
                ("record_fn", &trail.record_fn),
                ("lambda", &trail.lambda),
                ("thunk", &trail.thunk),
                ("type_descriptor", &trail.type_descriptor),
                ("guid_string", &trail.guid_string),
            ] {
                if let Some(va) = va {
                    entry.refs.push(format!("{label} {va}"));
                }
            }
        }
        upsert(entries, entry);
    }

    let az_types: AzRegistryFile = load(&atlas.join("az-type-registry.json"))?;
    for row in az_types.types {
        let mut entry = if let Some(wire) = row.wire_type {
            let mut entry = Entry::new(Kind::Wire, &wire.to_string(), Some(row.name));
            entry.wire = Some(wire);
            entry
        } else {
            Entry::new(Kind::Type, &row.guid, Some(row.name))
        };
        entry.guid = Some(row.guid);
        upsert(entries, entry);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wire_number_takes_priority_over_a_bare_guid() {
        let mut entries = Entries::new();
        let mut wire = Entry::new(Kind::Wire, "1", Some("FromWireNames".into()));
        wire.wire = Some(1);
        wire.guid = Some("8673a3cc-2848-4c87-aa72-cc860589d1b5".into());
        upsert(&mut entries, wire);

        let mut az = Entry::new(Kind::Wire, "1", Some("FromAzTypes".into()));
        az.wire = Some(1);
        upsert(&mut entries, az);

        assert_eq!(entries.len(), 1);
        assert_eq!(entries["wire:1"].name.as_deref(), Some("FromWireNames"));
        assert!(
            entries["wire:1"]
                .refs
                .iter()
                .any(|r| r == "alt-name FromAzTypes")
        );
    }
}
