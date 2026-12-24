//! A starting note for a wire entry that already has a concept card. The
//! card's own confidence (research/AGENTS.md: bytes -> layout -> semantics ->
//! authoritative) becomes the note's state, and the card's path becomes a
//! ref on the entry. research/atlas/map/README.md documents the mapping.

use std::path::Path;

use serde::Deserialize;

use crate::error::{Error, Result};
use crate::map::entry::Entries;
use crate::map::kind::Kind;
use crate::map::note::{Note, State};

/// Longest a seeded note's `what` may be, matching `map::put`'s own limit.
const WHAT_LIMIT: usize = 600;

#[derive(Deserialize)]
struct Card {
    uid: String,
    #[serde(default)]
    purpose: Option<String>,
    #[serde(default)]
    summary: Option<String>,
    #[serde(default)]
    confidence: Option<String>,
    #[serde(default)]
    wire: Option<CardWire>,
}

#[derive(Deserialize)]
struct CardWire {
    id: Option<String>,
}

fn state_for(confidence: &str) -> Option<State> {
    match confidence {
        "bytes" | "layout" => Some(State::Read),
        "semantics" => Some(State::Checked),
        "authoritative" => Some(State::Proven),
        _ => None,
    }
}

fn truncate(text: &str) -> String {
    if text.chars().count() <= WHAT_LIMIT {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(WHAT_LIMIT - 1).collect();
    cut.push('\u{2026}');
    cut
}

/// One seed note per concept card whose `wire.id` is a hex wire number that
/// names an entry `map build` already produced.
pub(crate) fn seed(concepts_dir: &Path, entries: &mut Entries) -> Result<Vec<Note>> {
    let mut seeds = Vec::new();
    let read_dir = std::fs::read_dir(concepts_dir)
        .map_err(|e| Error::new(format!("cannot read {}: {e}", concepts_dir.display())))?;
    for dir_entry in read_dir {
        let dir_entry = dir_entry
            .map_err(|e| Error::new(format!("cannot read {}: {e}", concepts_dir.display())))?;
        let path = dir_entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok(card) = serde_json::from_slice::<Card>(&bytes) else {
            continue;
        };
        let Some(hex) = card.wire.and_then(|w| w.id) else {
            continue;
        };
        let Some(index) = hex
            .strip_prefix("0x")
            .and_then(|h| u32::from_str_radix(h, 16).ok())
        else {
            continue;
        };
        let Some(confidence) = card.confidence.as_deref() else {
            continue;
        };
        let Some(state) = state_for(confidence) else {
            continue;
        };
        let id = Kind::Wire.id(&index.to_string());
        let Some(entry) = entries.get_mut(&id) else {
            continue;
        };

        let card_ref = format!("card research/atlas/ontology/concepts/{}.json", card.uid);
        if !entry.refs.contains(&card_ref) {
            entry.refs.push(card_ref);
        }
        let what = truncate(
            card.purpose
                .as_deref()
                .or(card.summary.as_deref())
                .unwrap_or(""),
        );
        seeds.push(Note {
            id,
            state,
            what,
            known: vec![format!(
                "concept card {} (confidence: {confidence})",
                card.uid
            )],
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
