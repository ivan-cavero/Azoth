//! `map functions stats`: per-area and per-priority totals, and each
//! area's top anchors, written to the tracked `research/atlas/map/
//! functions.json`. The 612k rows themselves stay local
//! (`map::functions::INDEX_FILE`); this file is the small, git-tracked
//! summary of them.

use std::collections::{BTreeMap, HashSet};

use serde::Serialize;

use crate::args::Args;
use crate::commands::Outcome;
use crate::error::Result;
use crate::map::entry::Entry;
use crate::map::functions::next::claim_id;
use crate::map::functions::record::{FunctionRecord, Status};
use crate::map::kind::Kind;
use crate::map::note::Note;
use crate::map::store::{atomic_write, read_jsonl};
use crate::{json, paths};

const ENTRIES_FILE: &str = "research/atlas/map/entries.jsonl";
const NOTES_FILE: &str = "research/atlas/map/notes.jsonl";
const SUMMARY_FILE: &str = "research/atlas/map/functions.json";
const TOP_ANCHORS: usize = 50;

#[derive(Default, Serialize)]
struct AreaStats {
    candidates: usize,
    confirmed: usize,
    complete: usize,
    partial: usize,
    explained: usize,
}

#[derive(Serialize)]
struct Anchor {
    va: String,
    reason: String,
}

#[derive(Serialize)]
struct Summary {
    total: usize,
    by_area: BTreeMap<String, AreaStats>,
    by_priority: BTreeMap<String, AreaStats>,
    top_anchors: BTreeMap<String, Vec<Anchor>>,
}

/// Every function address an entity note already explains: a direct
/// `function:0x<va>` note, or a named `function:<name>` entry (from
/// `research/atlas/client-functions.json`) that has a note and names its
/// own address.
fn explained_addresses(entries: &[Entry], notes: &[Note]) -> HashSet<u64> {
    let has_note: HashSet<&str> = notes.iter().map(|n| n.id.as_str()).collect();
    entries
        .iter()
        .filter(|e| e.kind == Kind::Function && has_note.contains(e.id.as_str()))
        .flat_map(|e| e.refs.iter())
        .filter_map(|r| r.strip_prefix("va "))
        .filter_map(crate::map::functions::parse_va)
        .collect()
}

pub(crate) fn run(_args: &Args) -> Result<Outcome> {
    let repo = paths::repository()?;
    let records: Vec<FunctionRecord> = read_jsonl(&repo.join(crate::map::functions::INDEX_FILE))?;
    let entries: Vec<Entry> = read_jsonl(&repo.join(ENTRIES_FILE))?;
    let notes: Vec<Note> = read_jsonl(&repo.join(NOTES_FILE))?;
    let has_note: HashSet<String> = notes.iter().map(|n| n.id.clone()).collect();
    let explained = explained_addresses(&entries, &notes);

    let mut by_area: BTreeMap<String, AreaStats> = BTreeMap::new();
    let mut by_priority: BTreeMap<String, AreaStats> = BTreeMap::new();
    let mut top_anchors: BTreeMap<String, Vec<Anchor>> = BTreeMap::new();
    for record in &records {
        let is_explained = record
            .va()
            .is_some_and(|va| explained.contains(&va) || has_note.contains(&claim_id(&record.va)));
        for (key, map) in [
            (record.area.clone(), &mut by_area),
            (record.priority.to_string(), &mut by_priority),
        ] {
            let stats = map.entry(key).or_default();
            stats.candidates += 1;
            stats.confirmed += usize::from(record.pdata);
            stats.complete += usize::from(record.status == Status::Complete);
            stats.partial += usize::from(record.status == Status::Partial);
            stats.explained += usize::from(is_explained);
        }
        if record.reason.starts_with("entry ") {
            let list = top_anchors.entry(record.area.clone()).or_default();
            if list.len() < TOP_ANCHORS {
                list.push(Anchor {
                    va: record.va.clone(),
                    reason: record.reason.clone(),
                });
            }
        }
    }

    let summary = Summary {
        total: records.len(),
        by_area,
        by_priority,
        top_anchors,
    };
    atomic_write(&repo.join(SUMMARY_FILE), &json::render(&summary, 2)?)?;
    println!(
        "{} function(s) summarized; wrote {}",
        summary.total,
        repo.join(SUMMARY_FILE).display()
    );
    Ok(Outcome::Passed)
}
