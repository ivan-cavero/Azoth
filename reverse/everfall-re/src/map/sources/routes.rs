//! Gateway routes and operation names (research/derived/routes.json).
//! `path_table` is a proximity string dump, not a structured table, and is
//! not read here.

use std::path::Path;

use serde::Deserialize;

use crate::error::{Error, Result, read};
use crate::map::entry::{Entries, Entry, upsert};
use crate::map::kind::Kind;

#[derive(Deserialize)]
struct RoutesFile {
    routes: Vec<String>,
    operations: Vec<String>,
}

pub(crate) fn build(derived: &Path, entries: &mut Entries) -> Result<()> {
    let path = derived.join("routes.json");
    let file: RoutesFile = serde_json::from_slice(&read(&path)?)
        .map_err(|e| Error::new(format!("{}: {e}", path.display())))?;
    for route in file.routes {
        upsert(
            entries,
            Entry::new(Kind::Route, &route, Some(route.clone())),
        );
    }
    for operation in file.operations {
        upsert(
            entries,
            Entry::new(Kind::Operation, &operation, Some(operation.clone())),
        );
    }
    Ok(())
}
