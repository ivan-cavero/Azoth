//! `everfall-knowledge check | report | pending | gaps | json | record <date>`

use std::env;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use everfall_knowledge::{Date, KnowledgeBase, Recorded};

const USAGE: &str =
    "usage: everfall-knowledge check | report | pending | gaps | json | record <date>";

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("everfall-knowledge: {error}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<ExitCode, Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let mut base = KnowledgeBase::load(repository(&env::current_dir()?)?)?;
    for problem in base.problems() {
        eprintln!("FAIL: {problem}");
    }
    if !base.problems().is_empty() {
        return Ok(ExitCode::FAILURE);
    }
    match arguments.as_slice() {
        ["check"] => println!("knowledge records: ok"),
        ["report"] => print!("{}", base.report()),
        ["pending"] => print!("{}", base.pending_list()),
        ["gaps"] => print!("{}", base.gaps()),
        ["json"] => println!("{}", serde_json::to_string_pretty(&base.report())?),
        ["record", date] => match base.record(Date::try_from((*date).to_owned())?)? {
            Recorded::Saved => println!("history: saved {date}"),
            Recorded::Unchanged => println!("history: nothing changed since the last line"),
        },
        _ => return Err(USAGE.into()),
    }
    Ok(ExitCode::SUCCESS)
}

/// The closest folder above `start` that holds the knowledge records.
fn repository(start: &Path) -> Result<PathBuf, &'static str> {
    start
        .ancestors()
        .find(|folder| folder.join("research/KNOWLEDGE.md").is_file())
        .map(Path::to_owned)
        .ok_or("run it inside the Everfall repository")
}
