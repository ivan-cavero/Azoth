//! Functions already confirmed in research/atlas/client-functions.json.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;

use crate::error::{Error, Result, read};
use crate::map::entry::{Entries, Entry, upsert};
use crate::map::kind::Kind;
use crate::map::note::{Note, State};

const SOURCE_REF: &str = "source research/atlas/client-functions.json";
/// Longest a seeded note's `what` may be, matching `map::put`'s own limit.
const WHAT_LIMIT: usize = 600;

pub(crate) fn build(atlas: &Path, entries: &mut Entries) -> Result<()> {
    let path = atlas.join("client-functions.json");
    let file: BTreeMap<String, Value> = serde_json::from_slice(&read(&path)?)
        .map_err(|e| Error::new(format!("{}: {e}", path.display())))?;
    for (key, value) in file {
        if key.starts_with('_') {
            continue; // "_comment" and similar notes, not a function
        }
        let mut entry = Entry::new(Kind::Function, &key, Some(key.clone()));
        if let Some(va) = value.get("va").and_then(Value::as_str) {
            entry.refs.push(format!("va {va}"));
        }
        entry.refs.push(SOURCE_REF.to_owned());
        upsert(entries, entry);
    }
    Ok(())
}

#[derive(Deserialize)]
struct Landmark {
    what: String,
    #[serde(default)]
    found_by: Option<String>,
}

fn truncate(text: &str) -> String {
    if text.chars().count() <= WHAT_LIMIT {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(WHAT_LIMIT - 1).collect();
    cut.push('\u{2026}');
    cut
}

/// A `read` seed note for every `function:*` entry client-functions.json
/// already explains, so it is not left `unseen` just because no agent has
/// run a map pass over it. Mirrors `sources::cards::seed`, but a landmark
/// carries no confidence word of its own, so every seed lands on `read`,
/// never `checked` or `proven` (those still need a second, independent
/// pass or a finding).
pub(crate) fn seed(atlas: &Path, entries: &Entries) -> Result<Vec<Note>> {
    let path = atlas.join("client-functions.json");
    let file: BTreeMap<String, Value> = serde_json::from_slice(&read(&path)?)
        .map_err(|e| Error::new(format!("{}: {e}", path.display())))?;
    let mut seeds = Vec::new();
    for (key, value) in file {
        if key.starts_with('_') {
            continue;
        }
        let id = Kind::Function.id(&key);
        if !entries.contains_key(&id) {
            continue;
        }
        let Ok(landmark) = serde_json::from_value::<Landmark>(value) else {
            continue;
        };
        let known = landmark
            .found_by
            .map_or_default(|f| vec![format!("found_by: {f}")]);
        seeds.push(Note {
            id,
            state: State::Read,
            what: truncate(&landmark.what),
            known,
            unknown: Vec::new(),
            children: Vec::new(),
            functions: Vec::new(),
            evidence: Vec::new(),
            server: None,
            passes: Vec::new(),
        });
    }
    Ok(seeds)
}
