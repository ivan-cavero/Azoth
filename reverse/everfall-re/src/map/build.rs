//! `map build`: regenerate entries.jsonl from the derived and atlas
//! registries. Never discards a note: an id that vanished from the sources
//! keeps its note and is reported, and a concept card only seeds a note
//! for an id that has none yet.

use std::collections::HashSet;

use crate::args::Args;
use crate::commands::Outcome;
use crate::error::Result;
use crate::map::entry::{Entries, set_areas};
use crate::map::note::Note;
use crate::map::sources::{
    cards, data_tables, facets, field_tables, functions, reflected, routes, traits, wire_and_type,
};
use crate::map::store::{Lock, read_jsonl, write_jsonl};
use crate::paths;

const ENTRIES_FILE: &str = "research/atlas/map/entries.jsonl";
const NOTES_FILE: &str = "research/atlas/map/notes.jsonl";

pub(crate) fn run(args: &Args) -> Result<Outcome> {
    let repo = paths::repository()?;
    let derived = repo.join("research/derived");
    let atlas = repo.join("research/atlas");
    let concepts = atlas.join("ontology/concepts");

    let mut entries: Entries = Entries::new();
    wire_and_type::build(&derived, &atlas, &mut entries)?;
    facets::build(&derived, &mut entries)?;
    traits::build(&atlas, &mut entries)?;
    routes::build(&derived, &mut entries)?;
    reflected::build(&derived, &mut entries)?;
    field_tables::build(&derived, &mut entries)?;
    functions::build(&atlas, &mut entries)?;
    data_tables::build(&derived, &mut entries)?;
    set_areas(&mut entries);
    let mut seeds = cards::seed(&concepts, &mut entries)?;
    seeds.extend(functions::seed(&atlas, &entries)?);

    let entries_path = args
        .path("--out")
        .unwrap_or_else(|| repo.join(ENTRIES_FILE));
    let notes_path = repo.join(NOTES_FILE);
    let _lock = Lock::acquire(&repo.join(".azoth/state"))?;

    let mut notes: Vec<Note> = read_jsonl(&notes_path)?;
    let known_ids: HashSet<String> = entries.keys().cloned().collect();
    let vanished: Vec<String> = notes
        .iter()
        .map(|n| n.id.clone())
        .filter(|id| !known_ids.contains(id))
        .collect();
    for id in &vanished {
        println!("note for {id} has no entry anymore (kept, not deleted)");
    }
    let noted_ids: HashSet<String> = notes.iter().map(|n| n.id.clone()).collect();
    for seed in seeds {
        if !noted_ids.contains(&seed.id) {
            notes.push(seed);
        }
    }
    notes.sort_by(|a, b| a.id.cmp(&b.id));

    let rows: Vec<&crate::map::entry::Entry> = entries.values().collect();
    if args.has("--check") {
        println!(
            "{} entries, {} notes ({} vanished, {} new seed(s))",
            rows.len(),
            notes.len(),
            vanished.len(),
            notes.len() - noted_ids.len()
        );
        return Ok(Outcome::Passed);
    }
    write_jsonl(&entries_path, &rows)?;
    write_jsonl(&notes_path, &notes)?;
    println!("wrote {} entries to {}", rows.len(), entries_path.display());
    println!("wrote {} notes to {}", notes.len(), notes_path.display());
    Ok(Outcome::Passed)
}
