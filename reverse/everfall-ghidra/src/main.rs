//! Decompile New World client functions with a headless Ghidra and keep the
//! campaign that says which ones. Static: nothing here starts the game.

mod args;
#[path = "../../everfall-re/src/bytes.rs"]
#[expect(dead_code, reason = "shared with everfall-re, which uses the rest")]
mod bytes;
mod campaign;
mod corpus;
#[path = "../../everfall-re/src/error.rs"]
mod error;
mod ghidra;
#[path = "../../everfall-re/src/paths.rs"]
#[expect(dead_code, reason = "shared with everfall-re, which uses the rest")]
mod paths;
#[path = "../../everfall-re/src/pe.rs"]
#[expect(dead_code, reason = "shared with everfall-re, which uses the rest")]
mod pe;
mod process;
mod server;
mod targets;

use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use crate::args::Args;
use crate::error::{Error, Result};
use crate::ghidra::Ghidra;
use crate::pe::Pe;
use crate::targets::{Range, Target};

const HELP: &str = "\
everfall-ghidra <command> [--exe PATH]

  decompile  [--target VA] [--symbol NAME] [--callers-of VA] [--range START-END]
             [--out FILE] [--timeout SECONDS] [--recompile]
             Targets can repeat. A symbol is a name in client-functions.json.
  serve      Keep one Ghidra open, in the foreground; decompile and campaign use it
  stop       Ask that Ghidra to close
  selftest   Decompile one known function

  campaign   init | status
             add PHASE (--target VA | --symbol NAME | --callers-of VA | --range START-END) [--note TEXT]
             expand PHASE VA [--note TEXT]
             run [--phase PHASE] [--batch 10] [--timeout SECONDS]
  corpus     [--limit N] [--threads 8] [--timeout SECONDS_PER_FUNCTION]
             Decompile every function; run it again to resume

Output goes to reverse/builds/<exe sha256>/, which git ignores. Install Ghidra with
tools\\setup.ps1 -Re. AZOTH_DECOMP_MAXMEM changes its memory limit (12G).";

/// A function of 251 bytes that decompiles in seconds on build 1.460.
const SELFTEST_VA: &str = "0x146474D48";

fn main() -> ExitCode {
    let mut args = match Args::parse(std::env::args().skip(1)) {
        Ok(args) => args,
        Err(error) => return fail(&error),
    };
    let command = args.word();
    if matches!(command.as_deref(), None | Some("help")) {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    match run(command.as_deref().unwrap_or_default(), &mut args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => fail(&error),
    }
}

fn fail(error: &Error) -> ExitCode {
    eprintln!("everfall-ghidra: {error}");
    ExitCode::FAILURE
}

fn run(command: &str, args: &mut Args) -> Result<()> {
    let repository = paths::repository()?;
    let exe = match args.option("exe")? {
        Some(path) => PathBuf::from(path),
        None => paths::game_executable()?,
    };
    let pe = Pe::open(&exe)?;
    let work = repository.join("reverse/builds").join(pe.sha256());
    let ghidra = || Ghidra::find(&repository, &work, &exe);
    match command {
        "decompile" => decompile(args, &repository, &pe, &ghidra()?),
        "serve" => {
            args.finish()?;
            server::serve(&ghidra()?)
        }
        "stop" => {
            args.finish()?;
            server::stop(&work)
        }
        "selftest" => {
            args.finish()?;
            selftest(&pe, &ghidra()?)
        }
        "corpus" => corpus::run(args, &pe, &exe, &ghidra()?),
        "campaign" => campaign::run(args, &repository, &pe, &work, ghidra),
        other => Err(Error::new(format!("unknown command {other}\n\n{HELP}"))),
    }
}

/// The targets named on the command line, in the order they were written.
fn take_targets(args: &mut Args) -> Vec<Target> {
    args.matching(|name, value| match name {
        "target" => Some(Target::Va(value)),
        "symbol" => Some(Target::Symbol(value)),
        "callers-of" => Some(Target::CallersOf(value)),
        "range" => Some(Target::Range(value)),
        _ => None,
    })
}

fn decompile(args: &mut Args, repository: &Path, pe: &Pe, ghidra: &Ghidra) -> Result<()> {
    let targets = take_targets(args);
    let out = args.option("out")?;
    let timeout = Duration::from_secs(args.number("timeout", 3600)?);
    let recompile = args.flag("recompile");
    args.finish()?;

    let symbols = targets::load_symbols(repository)?;
    let mut ranges: Vec<Range> = Vec::new();
    for target in &targets {
        let found = targets::resolve(pe, &symbols, target)?;
        if found.is_empty() {
            return Err(Error::new(format!("{target} names no function")));
        }
        for range in found {
            if !ranges.contains(&range) {
                ranges.push(range);
            }
        }
    }
    let Some(first) = ranges.first() else {
        return Err(Error::new(
            "name a function: --target, --symbol, --callers-of or --range",
        ));
    };
    let out = match out {
        Some(name) => inside(ghidra.work(), &name)?,
        None => ghidra.work().join(format!("functions/{first}.c")),
    };
    if recompile {
        ghidra.forget_classes()?;
    }
    decompile_ranges(ghidra, &ranges, &out, timeout)?;
    println!("{} function(s) in {}", ranges.len(), out.display());
    Ok(())
}

/// Through the open Ghidra when there is one, else with a run of its own.
fn decompile_ranges(
    ghidra: &Ghidra,
    ranges: &[Range],
    out: &Path,
    timeout: Duration,
) -> Result<()> {
    if server::pid(ghidra.work())?.is_some() {
        server::request(ghidra.work(), ranges, out, timeout)
    } else {
        ghidra.run_once(ranges, out, timeout)
    }
}

/// Pseudocode of the game must not reach git, so it stays in the build folder.
fn inside(work: &Path, name: &str) -> Result<PathBuf> {
    let relative = Path::new(name);
    if relative
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
    {
        Ok(work.join(relative))
    } else {
        Err(Error::new(format!(
            "--out is a file name inside {}",
            work.display()
        )))
    }
}

fn selftest(pe: &Pe, ghidra: &Ghidra) -> Result<()> {
    let target = Target::Va(SELFTEST_VA.to_owned());
    let ranges = targets::resolve(pe, &serde_json::Value::Null, &target)?;
    let out = ghidra.work().join("selftest.c");
    decompile_ranges(ghidra, &ranges, &out, Duration::from_mins(30))?;
    let text = String::from_utf8_lossy(&error::read(&out)?).into_owned();
    if campaign::decompiled(&text) {
        println!("selftest: ok, {}", out.display());
        Ok(())
    } else {
        Err(Error::new(format!(
            "selftest failed, see {}",
            out.display()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_stays_in_the_build_folder() {
        let work = Path::new("work");
        assert!(inside(work, "a/b.c").is_ok_and(|path| path == work.join("a/b.c")));
        for outside in ["../b.c", "C:/b.c", "/b.c"] {
            assert!(inside(work, outside).is_err(), "{outside}");
        }
    }
}
