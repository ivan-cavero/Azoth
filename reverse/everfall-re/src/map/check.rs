//! `map check`: entries.jsonl and notes.jsonl are valid, sorted, and every
//! id either file references exists.

use std::collections::HashSet;

use crate::args::Args;
use crate::commands::Outcome;
use crate::error::Result;
use crate::map::entry::Entry;
use crate::map::note::Note;
use crate::map::store::read_jsonl;
use crate::paths;

const ENTRIES_FILE: &str = "research/atlas/map/entries.jsonl";
const NOTES_FILE: &str = "research/atlas/map/notes.jsonl";

fn sorted_by_id<T>(items: &[T], id: impl Fn(&T) -> &str) -> bool {
    items.windows(2).all(|w| id(&w[0]) <= id(&w[1]))
}

pub(crate) fn run(_args: &Args) -> Result<Outcome> {
    let repo = paths::repository()?;
    let entries: Vec<Entry> = read_jsonl(&repo.join(ENTRIES_FILE))?;
    let notes: Vec<Note> = read_jsonl(&repo.join(NOTES_FILE))?;
    let mut problems = Vec::new();

    if !sorted_by_id(&entries, |e| e.id.as_str()) {
        problems.push("entries.jsonl is not sorted by id".to_owned());
    }
    if !sorted_by_id(&notes, |n| n.id.as_str()) {
        problems.push("notes.jsonl is not sorted by id".to_owned());
    }

    let ids: HashSet<&str> = entries.iter().map(|e| e.id.as_str()).collect();
    let mut seen: HashSet<&str> = HashSet::new();
    for entry in &entries {
        if !seen.insert(entry.id.as_str()) {
            problems.push(format!("{} appears twice in entries.jsonl", entry.id));
        }
        for child in &entry.children {
            if !ids.contains(child.as_str()) {
                problems.push(format!("{}: child {child} does not exist", entry.id));
            }
        }
    }
    let mut seen_notes: HashSet<&str> = HashSet::new();
    for note in &notes {
        if !ids.contains(note.id.as_str()) {
            problems.push(format!("note {} has no entry", note.id));
        }
        if !seen_notes.insert(note.id.as_str()) {
            problems.push(format!("{} appears twice in notes.jsonl", note.id));
        }
        for child in &note.children {
            if !ids.contains(child.as_str()) {
                problems.push(format!("note {}: child {child} does not exist", note.id));
            }
        }
    }

    for problem in &problems {
        println!("INVARIANT FAILED: {problem}");
    }
    println!(
        "{} entries, {} notes, {} problem(s)",
        entries.len(),
        notes.len(),
        problems.len()
    );
    Ok(if problems.is_empty() {
        Outcome::Passed
    } else {
        Outcome::Failed
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorted_by_id_checks_every_adjacent_pair() {
        assert!(sorted_by_id(&["a", "b", "b", "c"], |s| s));
        assert!(!sorted_by_id(&["b", "a"], |s| s));
        assert!(sorted_by_id::<&str>(&[], |s| s));
    }
}
