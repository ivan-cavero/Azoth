//! AOI traits and the messages they dispatch
//! (research/atlas/aoi-trait-registry.json). A message already named
//! elsewhere by one entry becomes a child of the trait; one with no
//! unambiguous match becomes a `trait-message` entry, shared by every trait
//! that lists it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Deserialize;

use crate::error::{Error, Result, read};
use crate::map::entry::{Entries, Entry, index_by_name, upsert};
use crate::map::kind::Kind;

#[derive(Deserialize)]
struct TraitsFile {
    traits: BTreeMap<String, Vec<String>>,
}

pub(crate) fn build(atlas: &Path, entries: &mut Entries) -> Result<()> {
    let path = atlas.join("aoi-trait-registry.json");
    let file: TraitsFile = serde_json::from_slice(&read(&path)?)
        .map_err(|e| Error::new(format!("{}: {e}", path.display())))?;

    let index = index_by_name(entries);
    let mut trait_children: Vec<(String, Vec<String>)> = Vec::new();
    let mut needs_placeholder: BTreeSet<String> = BTreeSet::new();
    for (trait_name, messages) in &file.traits {
        let mut children = Vec::new();
        for message in messages {
            let child_id = match index.get(message.as_str()) {
                Some(ids) if ids.len() == 1 => ids[0].to_owned(),
                _ => {
                    needs_placeholder.insert(message.clone());
                    Kind::TraitMessage.id(message)
                }
            };
            children.push(child_id);
        }
        trait_children.push((trait_name.clone(), children));
    }
    drop(index);

    for name in needs_placeholder {
        upsert(
            entries,
            Entry::new(Kind::TraitMessage, &name, Some(name.clone())),
        );
    }
    for (trait_name, children) in trait_children {
        let mut entry = Entry::new(Kind::Trait, &trait_name, Some(trait_name.clone()));
        entry.children = children;
        upsert(entries, entry);
    }
    Ok(())
}
