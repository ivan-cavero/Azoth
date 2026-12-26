//! `map show <id>`: one entry, its note, and the state of each of its
//! children.

use crate::args::Args;
use crate::commands::Outcome;
use crate::error::{Error, Result};
use crate::map::entry::Entry;
use crate::map::note::{Note, State};
use crate::map::store::read_jsonl;
use crate::paths;

const ENTRIES_FILE: &str = "research/atlas/map/entries.jsonl";
const NOTES_FILE: &str = "research/atlas/map/notes.jsonl";

fn state_label(notes: &[Note], id: &str) -> &'static str {
    match notes.iter().find(|n| n.id == id).map(|n| n.state) {
        None => "unseen",
        Some(State::Read) => "read",
        Some(State::Checked) => "checked",
        Some(State::Proven) => "proven",
    }
}

pub(crate) fn run(args: &Args) -> Result<Outcome> {
    let [_, id] = args.words() else {
        return Err(Error::new("usage: map show <id>"));
    };
    let repo = paths::repository()?;
    let entries: Vec<Entry> = read_jsonl(&repo.join(ENTRIES_FILE))?;
    let notes: Vec<Note> = read_jsonl(&repo.join(NOTES_FILE))?;
    let Some(entry) = entries.iter().find(|e| &e.id == id) else {
        return Err(Error::new(format!("no such entry: {id}")));
    };
    println!("{}", serde_json::to_string_pretty(entry)?);
    match notes.iter().find(|n| &n.id == id) {
        Some(note) => println!("{}", serde_json::to_string_pretty(note)?),
        None => println!("(unseen: no note yet)"),
    }
    for child in &entry.children {
        println!("  child {child}: {}", state_label(&notes, child));
    }
    Ok(Outcome::Passed)
}
