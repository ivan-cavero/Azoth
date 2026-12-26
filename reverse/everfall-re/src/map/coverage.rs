//! `map coverage [--functions-total N --functions-decompiled N]`: totals by
//! kind, area and state, written to coverage.json.

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use crate::args::{Args, number};
use crate::commands::Outcome;
use crate::error::Result;
use crate::json;
use crate::map::entry::Entry;
use crate::map::note::{Note, State};
use crate::map::store::{atomic_write, read_jsonl};
use crate::paths;

const ENTRIES_FILE: &str = "research/atlas/map/entries.jsonl";
const NOTES_FILE: &str = "research/atlas/map/notes.jsonl";
const COVERAGE_FILE: &str = "research/atlas/map/coverage.json";

#[derive(Serialize)]
struct FunctionTotals {
    total: u64,
    decompiled: u64,
}

#[derive(Serialize)]
struct Coverage {
    entries: usize,
    by_kind: BTreeMap<String, usize>,
    by_area: BTreeMap<String, usize>,
    by_state: BTreeMap<String, usize>,
    understood: usize,
    branch_complete: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    functions: Option<FunctionTotals>,
}

fn state_label(note: Option<&&Note>) -> &'static str {
    match note.map(|n| n.state) {
        None => "unseen",
        Some(State::Read) => "read",
        Some(State::Checked) => "checked",
        Some(State::Proven) => "proven",
    }
}

/// An entry is branch-complete when it is understood and, recursively, so is
/// every child. Starting optimistic and only ever turning an entry false
/// lets a cycle of mutually understood entries settle as complete together,
/// instead of looping forever waiting on each other.
fn branch_complete_count(entries: &[Entry], understood: &HashMap<&str, bool>) -> usize {
    let mut complete: HashMap<&str, bool> = entries
        .iter()
        .map(|e| {
            (
                e.id.as_str(),
                understood.get(e.id.as_str()).copied().unwrap_or(false),
            )
        })
        .collect();
    let mut changed = true;
    while changed {
        changed = false;
        for entry in entries {
            if !complete[entry.id.as_str()] {
                continue;
            }
            let ok = entry
                .children
                .iter()
                .all(|c| complete.get(c.as_str()).copied().unwrap_or(true));
            if !ok {
                complete.insert(entry.id.as_str(), false);
                changed = true;
            }
        }
    }
    complete.values().filter(|v| **v).count()
}

pub(crate) fn run(args: &Args) -> Result<Outcome> {
    let repo = paths::repository()?;
    let entries: Vec<Entry> = read_jsonl(&repo.join(ENTRIES_FILE))?;
    let notes: Vec<Note> = read_jsonl(&repo.join(NOTES_FILE))?;
    let note_of: HashMap<&str, &Note> = notes.iter().map(|n| (n.id.as_str(), n)).collect();

    let mut by_kind: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_area: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_state: BTreeMap<String, usize> = BTreeMap::new();
    let mut understood_map: HashMap<&str, bool> = HashMap::new();
    let mut understood = 0_usize;
    for entry in &entries {
        *by_kind.entry(entry.kind.tag().to_owned()).or_insert(0) += 1;
        *by_area.entry(entry.area.clone()).or_insert(0) += 1;
        let note = note_of.get(entry.id.as_str());
        *by_state.entry(state_label(note).to_owned()).or_insert(0) += 1;
        let ok = note.is_some_and(|n| n.understood());
        understood_map.insert(entry.id.as_str(), ok);
        if ok {
            understood += 1;
        }
    }
    let branch_complete = branch_complete_count(&entries, &understood_map);

    let functions = match (
        args.value("--functions-total"),
        args.value("--functions-decompiled"),
    ) {
        (Some(t), Some(d)) => Some(FunctionTotals {
            total: number(t)?,
            decompiled: number(d)?,
        }),
        _ => None,
    };

    let coverage = Coverage {
        entries: entries.len(),
        by_kind,
        by_area,
        by_state,
        understood,
        branch_complete,
        functions,
    };
    atomic_write(&repo.join(COVERAGE_FILE), &json::render(&coverage, 2)?)?;
    println!(
        "{} entries, {understood} understood, {branch_complete} branch-complete; wrote {}",
        coverage.entries,
        repo.join(COVERAGE_FILE).display()
    );
    Ok(Outcome::Passed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::entry::Entry;
    use crate::map::kind::Kind;

    fn entry(id: &str, children: &[&str]) -> Entry {
        let mut e = Entry::new(Kind::Wire, id.trim_start_matches("wire:"), None);
        e.id = id.to_owned();
        e.children = children.iter().map(|c| (*c).to_owned()).collect();
        e
    }

    #[test]
    fn a_cycle_of_understood_entries_settles_complete() {
        let entries = vec![entry("wire:1", &["wire:2"]), entry("wire:2", &["wire:1"])];
        let understood: HashMap<&str, bool> =
            [("wire:1", true), ("wire:2", true)].into_iter().collect();
        assert_eq!(branch_complete_count(&entries, &understood), 2);
    }

    #[test]
    fn one_incomplete_child_marks_its_parent_incomplete() {
        let entries = vec![entry("wire:1", &["wire:2"]), entry("wire:2", &[])];
        let understood: HashMap<&str, bool> =
            [("wire:1", true), ("wire:2", false)].into_iter().collect();
        assert_eq!(branch_complete_count(&entries, &understood), 0);
    }
}
