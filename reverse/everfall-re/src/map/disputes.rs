//! `map disputes`: notes two check passes have disagreed about, per
//! `Note::disagreements`.

use crate::args::Args;
use crate::commands::Outcome;
use crate::error::Result;
use crate::map::note::Note;
use crate::map::store::read_jsonl;
use crate::paths;

const NOTES_FILE: &str = "research/atlas/map/notes.jsonl";

pub(crate) fn run(_args: &Args) -> Result<Outcome> {
    let repo = paths::repository()?;
    let notes: Vec<Note> = read_jsonl(&repo.join(NOTES_FILE))?;
    let disputed: Vec<&Note> = notes.iter().filter(|n| n.disagreements() >= 2).collect();
    for note in &disputed {
        println!(
            "{} ({} disagreements): {}",
            note.id,
            note.disagreements(),
            note.what
        );
    }
    println!("{} disputed note(s) of {}", disputed.len(), notes.len());
    Ok(Outcome::Passed)
}
