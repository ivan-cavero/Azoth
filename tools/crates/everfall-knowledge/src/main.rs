//! `everfall-knowledge check | report | pending | json`

use std::env;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use everfall_knowledge::KnowledgeBase;

const USAGE: &str = "usage: everfall-knowledge check | report | pending | json";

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
    let [command] = arguments.as_slice() else {
        return Err(USAGE.into());
    };
    let base = KnowledgeBase::load(repository(&env::current_dir()?)?)?;
    for problem in base.problems() {
        eprintln!("FAIL: {problem}");
    }
    if !base.problems().is_empty() {
        return Ok(ExitCode::FAILURE);
    }
    match command.as_str() {
        "check" => println!("knowledge records: ok"),
        "report" => print!("{}", base.report()),
        "pending" => print!("{}", base.pending_list()),
        "json" => println!("{}", serde_json::to_string_pretty(&base.report())?),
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
