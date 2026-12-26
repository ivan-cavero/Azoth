//! Client facet factories (research/derived/client-facet-factories.json):
//! merged into the wire or type entry with the exact same name, or kept
//! standalone when that name is ambiguous or unknown.

use std::path::Path;

use serde::Deserialize;

use crate::error::{Error, Result, read};
use crate::map::entry::{Entries, Entry, index_by_name, upsert};
use crate::map::kind::Kind;

#[derive(Deserialize)]
struct FacetsFile {
    facets: Vec<Facet>,
}

#[derive(Deserialize)]
struct Facet {
    table: String,
    factory: String,
    name: String,
}

pub(crate) fn build(derived: &Path, entries: &mut Entries) -> Result<()> {
    let path = derived.join("client-facet-factories.json");
    let file: FacetsFile = serde_json::from_slice(&read(&path)?)
        .map_err(|e| Error::new(format!("{}: {e}", path.display())))?;

    let index = index_by_name(entries);
    let mut merges: Vec<(String, Facet)> = Vec::new();
    let mut standalone: Vec<Facet> = Vec::new();
    for facet in file.facets {
        match index.get(facet.name.as_str()) {
            Some(ids) if ids.len() == 1 => merges.push((ids[0].to_owned(), facet)),
            _ => standalone.push(facet),
        }
    }
    drop(index);

    for (id, facet) in merges {
        if let Some(entry) = entries.get_mut(&id) {
            entry.refs.push(format!("facet-factory {}", facet.factory));
            entry.refs.push(format!("facet-table {}", facet.table));
        }
    }
    for facet in standalone {
        let mut entry = Entry::new(Kind::Facet, &facet.name, Some(facet.name.clone()));
        entry.refs.push(format!("facet-factory {}", facet.factory));
        entry.refs.push(format!("facet-table {}", facet.table));
        upsert(entries, entry);
    }
    Ok(())
}
