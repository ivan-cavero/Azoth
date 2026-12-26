//! Candidate field-name tables (research/derived/field-tables.json), kept by
//! the function address that registers them. The names found there are raw
//! material, not an answer (see that file's own $comment), so only the
//! count is recorded as a ref.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use crate::error::{Error, Result, read};
use crate::map::entry::{Entries, Entry, upsert};
use crate::map::kind::Kind;

#[derive(Deserialize)]
struct FieldTablesFile {
    field_tables: BTreeMap<String, Vec<String>>,
}

pub(crate) fn build(derived: &Path, entries: &mut Entries) -> Result<()> {
    let path = derived.join("field-tables.json");
    let file: FieldTablesFile = serde_json::from_slice(&read(&path)?)
        .map_err(|e| Error::new(format!("{}: {e}", path.display())))?;
    for (va, identifiers) in file.field_tables {
        let mut entry = Entry::new(Kind::FieldTable, &va, None);
        entry.refs.push(format!("va {va}"));
        entry
            .refs
            .push(format!("identifiers {}", identifiers.len()));
        upsert(entries, entry);
    }
    Ok(())
}
