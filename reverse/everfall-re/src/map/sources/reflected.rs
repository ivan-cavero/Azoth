//! Reflected models and enums (research/derived/models.json,
//! research/derived/enums.json): both are an object keyed by name, read
//! generically because each entry's own shape differs between the two files.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use crate::error::{Error, Result, read};
use crate::map::entry::{Entries, Entry, upsert};
use crate::map::kind::Kind;

fn va_of(value: &Value) -> Option<String> {
    value
        .get("va")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
}

fn load_named_objects(path: &Path) -> Result<BTreeMap<String, Value>> {
    serde_json::from_slice(&read(path)?).map_err(|e| Error::new(format!("{}: {e}", path.display())))
}

fn build_one(path: &Path, kind: Kind, entries: &mut Entries) -> Result<()> {
    for (name, value) in load_named_objects(path)? {
        let mut entry = Entry::new(kind, &name, Some(name.clone()));
        if let Some(va) = va_of(&value) {
            entry.refs.push(format!("va {va}"));
        }
        upsert(entries, entry);
    }
    Ok(())
}

pub(crate) fn build(derived: &Path, entries: &mut Entries) -> Result<()> {
    build_one(&derived.join("models.json"), Kind::Model, entries)?;
    build_one(&derived.join("enums.json"), Kind::Enum, entries)
}
