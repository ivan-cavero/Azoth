//! Loads the server's own table of animation sequence numbers.
//!
//! `everfall-pak weapon-anims` writes `.azoth/animations/server-sequences.tsv` from the
//! game's own files once the client's name-to-number mapping is known
//! (`research/findings/2026-12-25-slayer-sequence-id-is-a-table-index.md`).

use std::{env, fs};

use everfall_world::SequenceTable;

use crate::log;

const FILE_ENV: &str = "EVERFALL_SEQUENCES_FILE";
const DEFAULT_FILE: &str = ".azoth/animations/server-sequences.tsv";

/// The table at the env var's path, or the default path. With no file, or an empty one,
/// the table is empty: callers fall back to the two weapons every player spawns with.
pub(crate) fn from_env() -> SequenceTable {
    let file = env::var(FILE_ENV).unwrap_or_else(|_| DEFAULT_FILE.to_owned());
    let table = SequenceTable::parse(&fs::read_to_string(&file).unwrap_or_default());
    if table.is_empty() {
        log::log(format_args!(
            "no animation sequence table at {file}: falling back to the built-in greatsword/hatchet numbers"
        ));
    } else {
        log::log(format_args!(
            "{} weapon animation sequences loaded from {file}",
            table.len()
        ));
    }
    table
}
