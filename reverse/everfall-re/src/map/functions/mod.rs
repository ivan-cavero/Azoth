//! `map functions`: a deterministic area and priority index over every
//! zword sweep candidate, kept locally (.azoth/client-map/functions.jsonl,
//! git-ignored: 612k rows never belong in the repo) and summarized to the
//! tracked `research/atlas/map/functions.json`.
//!
//! `build` computes the index from the shared zword sweep plus the entity
//! map's own anchors; `next` hands out work with the same claims mechanism
//! `map next` uses; `show` prints one function; `stats` writes the tracked
//! summary.

mod anchor;
mod build;
mod classify;
mod fetch;
mod library;
mod next;
pub(crate) mod record;
mod scan;
mod show;
mod stats;
mod strings_table;

use crate::args::Args;
use crate::commands::Outcome;
use crate::error::{Error, Result};

const USAGE: &str =
    "usage: map functions build | next --count N --agent NAME [--area A] | show <0x...> | stats";

/// The local index `build` writes and `next`/`show`/`stats` read, relative
/// to the repository root. Git-ignored: 612k rows do not belong in the repo.
pub(crate) const INDEX_FILE: &str = ".azoth/client-map/functions.jsonl";

pub(crate) fn run(args: &Args) -> Result<Outcome> {
    match args.words().get(1).map(String::as_str) {
        Some("build") => build::run(args),
        Some("next") => next::run(args),
        Some("show") => show::run(args),
        Some("stats") => stats::run(args),
        _ => Err(Error::new(USAGE)),
    }
}

/// An address written `0x...`, the format every `va`/`end`/`callees` field
/// in this index and in `map::note` uses.
pub(crate) fn parse_va(text: &str) -> Option<u64> {
    u64::from_str_radix(text.strip_prefix("0x")?, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_va_needs_the_0x_prefix() {
        assert_eq!(parse_va("0x10"), Some(0x10));
        assert_eq!(parse_va("10"), None);
        assert_eq!(parse_va("0xzz"), None);
    }
}
