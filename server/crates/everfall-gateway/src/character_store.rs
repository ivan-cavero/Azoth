//! Persistent local character records for create, list, getlogininfo and delete.
//!
//! The store lives next to the gateway discovery overrides so a gateway restart
//! keeps the characters a player created. `deleted` keeps ids of removed
//! characters so the computed local defaults (`everfall-identity`) do not
//! reappear after a delete.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{Value, json};

use crate::json;

pub(crate) const STORE_FILE: &str = "character-store.json";

/// Characters created through the gateway plus the ids deleted from it.
#[derive(Debug)]
pub(crate) struct CharacterStore {
    path: PathBuf,
    lock: Mutex<()>,
}

/// One snapshot of the store file.
#[derive(Debug, Clone, Default)]
pub(crate) struct StoreRecords {
    pub(crate) characters: Vec<Value>,
    pub(crate) deleted: Vec<String>,
}

impl CharacterStore {
    pub(crate) fn new(discovery_dir: &Path) -> Self {
        Self {
            path: discovery_dir.join(STORE_FILE),
            lock: Mutex::new(()),
        }
    }

    fn read_unlocked(&self) -> StoreRecords {
        let Some(doc) = fs::read_to_string(&self.path)
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        else {
            return StoreRecords::default();
        };
        let characters = doc
            .get("characters")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let deleted = doc
            .get("deleted")
            .and_then(Value::as_array)
            .map_or_else(Vec::new, |ids| {
                ids.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            });
        StoreRecords {
            characters,
            deleted,
        }
    }

    fn write_unlocked(&self, records: &StoreRecords) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("character store directory: {error}"))?;
        }
        let doc = json!({
            "characters": records.characters,
            "deleted": records.deleted,
        });
        fs::write(&self.path, format!("{}\n", json::dumps_indent(&doc, 2)))
            .map_err(|error| format!("character store write: {error}"))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, ()> {
        self.lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Read the current stored characters and deleted ids.
    pub(crate) fn records(&self) -> StoreRecords {
        let _guard = self.lock();
        self.read_unlocked()
    }

    /// One stored character by its `CharacterId`.
    pub(crate) fn find(&self, character_id: &str) -> Option<Value> {
        self.records().characters.into_iter().find(|character| {
            character.get("CharacterId").and_then(Value::as_str) == Some(character_id)
        })
    }

    /// Persist a new character, replacing an entry with the same id.
    pub(crate) fn insert(&self, metadata: Value) -> Result<(), String> {
        let id = metadata
            .get("CharacterId")
            .and_then(Value::as_str)
            .ok_or_else(|| "character metadata has no CharacterId".to_owned())?
            .to_owned();
        let _guard = self.lock();
        let mut records = self.read_unlocked();
        records.characters.retain(|character| {
            character.get("CharacterId").and_then(Value::as_str) != Some(id.as_str())
        });
        records.deleted.retain(|deleted| deleted != &id);
        records.characters.push(metadata);
        self.write_unlocked(&records)
    }

    /// Remove a character and remember the id so the default seed stays gone.
    pub(crate) fn delete(&self, character_id: &str) -> Result<bool, String> {
        let _guard = self.lock();
        let mut records = self.read_unlocked();
        let before = records.characters.len();
        records.characters.retain(|character| {
            character.get("CharacterId").and_then(Value::as_str) != Some(character_id)
        });
        let removed = records.characters.len() != before;
        if !records
            .deleted
            .iter()
            .any(|deleted| deleted == character_id)
        {
            records.deleted.push(character_id.to_owned());
        }
        self.write_unlocked(&records)?;
        Ok(removed)
    }
}
