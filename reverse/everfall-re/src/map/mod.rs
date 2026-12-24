//! The client map: research/atlas/map/entries.jsonl, notes.jsonl and
//! coverage.json. Only this module's commands write them; see
//! research/atlas/map/README.md for the file formats and the rules below.

mod area;
mod build;
mod check;
mod claims;
mod coverage;
mod disputes;
mod entry;
pub(crate) mod functions;
mod kind;
mod next;
mod note;
mod priority;
mod put;
mod quotes;
mod show;
mod sources;
mod store;

use crate::args::Args;
use crate::commands::Outcome;
use crate::error::{Error, Result};

/// The build every `map put` evidence check reads from. A different build's
/// addresses would silently mean something else, so `put` refuses them all.
pub(crate) const REQUIRED_BUILD_SHA256: &str =
    "30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033";

const USAGE: &str = "usage: map build | next | put <file.json> | release | coverage | check \
    | show <id> | disputes | functions build|next|show|stats";

pub(crate) fn run(args: &Args) -> Result<Outcome> {
    let Some((command, _rest)) = args.words().split_first() else {
        return Err(Error::new(USAGE));
    };
    match command.as_str() {
        "build" => build::run(args),
        "next" => next::run(args),
        "put" => put::run(args),
        "release" => claims::release(args),
        "coverage" => coverage::run(args),
        "check" => check::run(args),
        "show" => show::run(args),
        "disputes" => disputes::run(args),
        "functions" => functions::run(args),
        _ => Err(Error::new(USAGE)),
    }
}
