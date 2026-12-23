//! `typeindex.json`: the wire type of a message is its GUID's position here.

use std::collections::HashMap;
use std::path::Path;

use serde::Deserialize;

use crate::error::{Error, Result, read};

#[derive(Deserialize)]
struct File {
    #[serde(rename = "typeIndex")]
    type_index: Vec<String>,
}

/// The GUIDs in wire order, lower case and without dashes.
pub(crate) fn load(path: &Path) -> Result<Vec<String>> {
    let file: File = serde_json::from_slice(&read(path)?)
        .map_err(|e| Error::new(format!("{}: {e}", path.display())))?;
    Ok(file.type_index.iter().map(|g| bare(g)).collect())
}

/// A GUID lower case without dashes.
pub(crate) fn bare(guid: &str) -> String {
    guid.replace('-', "").to_ascii_lowercase()
}

/// GUID to wire type. A repeated GUID keeps its last position, as Python did.
pub(crate) fn positions(table: &[String]) -> HashMap<&str, usize> {
    table
        .iter()
        .enumerate()
        .map(|(i, g)| (g.as_str(), i))
        .collect()
}

/// `8-4-4-4-12`. Anything shorter keeps its pieces, as Python's slicing did.
pub(crate) fn dashed(guid: &str) -> String {
    let part = |from: usize, to: usize| {
        guid.get(from.min(guid.len())..to.min(guid.len()))
            .unwrap_or_default()
    };
    format!(
        "{}-{}-{}-{}-{}",
        part(0, 8),
        part(8, 12),
        part(12, 16),
        part(16, 20),
        part(20, 32)
    )
}
