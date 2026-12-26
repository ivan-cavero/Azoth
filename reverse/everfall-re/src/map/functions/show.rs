//! `map functions show <0x...>`: one function's index row and its note,
//! if any.

use crate::args::Args;
use crate::commands::Outcome;
use crate::error::{Error, Result};
use crate::map::functions::next::claim_id;
use crate::map::functions::record::FunctionRecord;
use crate::map::note::Note;
use crate::map::store::read_jsonl;
use crate::paths;

const NOTES_FILE: &str = "research/atlas/map/notes.jsonl";

pub(crate) fn run(args: &Args) -> Result<Outcome> {
    let [_, _, va] = args.words() else {
        return Err(Error::new("usage: map functions show <0x...>"));
    };
    if crate::map::functions::parse_va(va).is_none() {
        return Err(Error::new(format!("not an address: {va}")));
    }
    let repo = paths::repository()?;
    let records: Vec<FunctionRecord> = read_jsonl(&repo.join(crate::map::functions::INDEX_FILE))?;
    let Some(record) = records.iter().find(|r| &r.va == va) else {
        return Err(Error::new(format!("no such function in the index: {va}")));
    };
    println!("{}", serde_json::to_string_pretty(record)?);

    let notes: Vec<Note> = read_jsonl(&repo.join(NOTES_FILE))?;
    let id = claim_id(va);
    match notes.iter().find(|n| n.id == id) {
        Some(note) => println!("{}", serde_json::to_string_pretty(note)?),
        None => println!("(unseen: no note yet)"),
    }
    Ok(Outcome::Passed)
}
