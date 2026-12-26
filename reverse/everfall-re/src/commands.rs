//! What each command reads, prints and writes.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::args::{Args, number};
use crate::error::{Error, Result, read, write};
use crate::pe::Pe;
use crate::scan::{az_types, facets, messages, rtti, traits, wire_names};
use crate::wirelog::{self, Plan, field_diff, inbound, segment_types, server_log};
use crate::{json, message_names, paths, query, typeindex};

/// Whether the command's own checks held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    Passed,
    Failed,
}

/// Open the game executable (`--exe`, or the installed build) and print its
/// build hash. `map put` reuses this to open the same executable for its own
/// checks.
pub(crate) fn open(args: &Args) -> Result<Pe> {
    let path = match args.path("--exe") {
        Some(path) => path,
        None => paths::game_executable()?,
    };
    let pe = Pe::open(&path)?;
    eprintln!("build {}", pe.sha256());
    Ok(pe)
}

fn types_table(args: &Args) -> Result<Vec<String>> {
    let path = match args.path("--typeindex") {
        Some(path) => path,
        None => paths::type_index()?,
    };
    typeindex::load(&path)
}

/// `--out`, or the tracked file.
fn target(args: &Args, tracked: &str) -> Result<PathBuf> {
    match args.path("--out") {
        Some(path) => Ok(path),
        None => Ok(paths::repository()?.join(tracked)),
    }
}

fn report(problems: &[String], summary: &str) -> Outcome {
    for problem in problems {
        println!("INVARIANT FAILED: {problem}");
    }
    println!("{summary}");
    if problems.is_empty() {
        Outcome::Passed
    } else {
        Outcome::Failed
    }
}

/// Print the checks, then write the record unless `--check`. A record that fails
/// its checks is not written.
fn publish(
    args: &Args,
    tracked: &str,
    value: &impl Serialize,
    indent: usize,
    problems: &[String],
    summary: &str,
) -> Result<Outcome> {
    let outcome = report(problems, summary);
    if args.has("--check") {
        return Ok(outcome);
    }
    if outcome == Outcome::Failed {
        println!("refusing to write");
        return Ok(outcome);
    }
    let out = target(args, tracked)?;
    write(&out, &json::render(value, indent)?)?;
    println!("wrote {}", out.display());
    Ok(outcome)
}

pub(crate) fn az_types(args: &Args) -> Result<Outcome> {
    let pe = open(args)?;
    let found = az_types::scan(&pe, &types_table(args)?);
    let (problems, summary) = (found.problems(), found.summary());
    publish(
        args,
        "research/atlas/az-type-registry.json",
        &found,
        2,
        &problems,
        &summary,
    )
}

pub(crate) fn traits(args: &Args) -> Result<Outcome> {
    let found = traits::scan(&open(args)?);
    let (problems, summary) = (found.problems(), found.summary());
    publish(
        args,
        "research/atlas/aoi-trait-registry.json",
        &found,
        2,
        &problems,
        &summary,
    )
}

pub(crate) fn messages(args: &Args) -> Result<Outcome> {
    let pe = open(args)?;
    let found = messages::scan(&pe, &types_table(args)?);
    let (problems, summary) = (found.problems(), found.summary());
    publish(
        args,
        "research/atlas/javelin-messages.json",
        &found,
        2,
        &problems,
        &summary,
    )
}

#[derive(Deserialize)]
struct AzRegistry {
    types: Vec<AzEntry>,
}

#[derive(Deserialize)]
struct AzEntry {
    guid: String,
    name: String,
}

pub(crate) fn wire_names(args: &Args) -> Result<Outcome> {
    let pe = open(args)?;
    let registry_path = match args.path("--registry") {
        Some(path) => path,
        None => paths::repository()?.join("research/atlas/az-type-registry.json"),
    };
    let registry: AzRegistry = serde_json::from_slice(&read(&registry_path)?)?;
    let registry: Vec<(String, String)> = registry
        .types
        .into_iter()
        .map(|e| (e.guid, e.name))
        .collect();
    let found = wire_names::scan(&pe, &types_table(args)?, &registry);
    let (problems, summary) = (found.problems(), found.summary());
    publish(
        args,
        "research/derived/wire-type-names.json",
        &found,
        2,
        &problems,
        &summary,
    )
}

pub(crate) fn facets(args: &Args) -> Result<Outcome> {
    let pe = open(args)?;
    let found = facets::scan(&pe)?;
    if found.facets.is_empty() {
        for word in facets::absent_words(&pe) {
            println!("shared table word {word:#x} is absent from the image");
        }
    }
    let (problems, summary) = (found.problems(), found.summary());
    publish(
        args,
        "research/derived/client-facet-factories.json",
        &found,
        2,
        &problems,
        &summary,
    )
}

/// `rtti` scans; `rtti --check` checks the recorded scan; `rtti find` searches it.
pub(crate) fn rtti(args: &Args) -> Result<Outcome> {
    const TRACKED: &str = "research/derived/rtti-classes.json";
    let recorded =
        || -> Result<rtti::Scan> { Ok(serde_json::from_slice(&read(&target(args, TRACKED)?)?)?) };
    match args.words() {
        [] if args.has("--check") => {
            let scan = recorded()?;
            println!("recorded scan of build {}", scan.exe_sha256_prefix);
            Ok(report(&scan.problems(), &scan.summary()))
        }
        [] => {
            let found = rtti::scan(&open(args)?)?;
            let (problems, summary) = (found.problems(), found.summary());
            publish(args, TRACKED, &found, 1, &problems, &summary)
        }
        [command, needle] if command == "find" => {
            let scan = recorded()?;
            let needle = needle.to_lowercase();
            let hits: Vec<_> = scan
                .td_names
                .iter()
                .filter(|t| t.name.to_lowercase().contains(&needle))
                .collect();
            for hit in hits.iter().take(60) {
                println!("{}  td={}", hit.name, hit.td_va);
            }
            println!(
                "{} of {} type names match (build {})",
                hits.len(),
                scan.td_names.len(),
                scan.exe_sha256_prefix
            );
            Ok(Outcome::Passed)
        }
        _ => Err(Error::new("usage: rtti [--check] | rtti find <text>")),
    }
}

pub(crate) fn message_names(args: &Args) -> Result<Outcome> {
    let pe = open(args)?;
    let table = types_table(args)?;
    if args.has("--check") {
        let wires: Vec<usize> = message_names::CONTROLS.iter().map(|&(w, _)| w).collect();
        let rows = message_names::resolve(&pe, &table, &wires)?;
        let mut outcome = Outcome::Passed;
        for (row, (wire, want)) in rows.iter().zip(message_names::CONTROLS) {
            let got: Vec<&str> = row
                .names
                .iter()
                .flatten()
                .map(|n| n.name.as_str())
                .collect();
            let ok = got.contains(&want);
            println!(
                "{} {wire:#x} -> {got:?} (want {want})",
                if ok { "PASS" } else { "FAIL" }
            );
            if !ok {
                outcome = Outcome::Failed;
            }
        }
        return Ok(outcome);
    }
    if args.has("--scan-unresolved") {
        let found = message_names::table(&pe, &table)?;
        let silent = found
            .rows
            .iter()
            .filter(|r| r.result == Some("no-hook-record"));
        let limit = args.value("--limit").map(number).transpose()?.unwrap_or(0);
        let count = silent.clone().count();
        println!(
            "{} wire types: {} named by hook, {count} without a hook record, {} without a GUID string",
            found.rows.len(),
            found.named,
            found.rows.len() - found.named - count
        );
        for row in silent.take(if limit == 0 { count } else { limit as usize }) {
            println!(
                "  silent {} {}",
                row.index(),
                row.guid.as_deref().unwrap_or_default()
            );
        }
        if let Some(out) = args.path("--out") {
            write(&out, &json::render(&found, 2)?)?;
            println!("wrote {}", out.display());
        }
        return Ok(Outcome::Passed);
    }
    let wires: Vec<usize> = args
        .words()
        .iter()
        .map(|w| number(w).map(|n| usize::try_from(n).unwrap_or(usize::MAX)))
        .collect::<Result<_>>()?;
    if wires.is_empty() {
        return Err(Error::new("give a wire type, --check or --scan-unresolved"));
    }
    let mut outcome = Outcome::Passed;
    for row in message_names::resolve(&pe, &table, &wires)? {
        print!("{}", String::from_utf8_lossy(&json::render(&row, 2)?));
        if row.result != Some("named") {
            outcome = Outcome::Failed;
        }
    }
    Ok(outcome)
}

pub(crate) fn pe(args: &Args) -> Result<Outcome> {
    const USAGE: &str = "usage: pe info | func <va> | callers <va> | str <text> | resolve <va>";
    let pe = open(args)?;
    let address = |text: &str| {
        u64::from_str_radix(text.trim_start_matches("0x"), 16)
            .map_err(|_| Error::new(format!("not a hex address: {text}")))
    };
    let words: Vec<&str> = args.words().iter().map(String::as_str).collect();
    match words.as_slice() {
        ["info"] => {
            println!("image_base: {:#x}", pe.image_base);
            println!("functions (.pdata): {}", pe.functions()?.len());
            for s in &pe.sections {
                println!(
                    "  {:8} VA={:#x} vsize={:#x} raw={:#x}",
                    s.name, s.va, s.vsize, s.raw
                );
            }
        }
        ["func", va] => {
            let va = address(va)?;
            match pe.function_at(va)? {
                Some((start, end)) => {
                    println!(
                        "{va:#x} -> {start:#x}-{end:#x} ({} bytes)",
                        end.saturating_sub(start)
                    );
                }
                None => println!("{va:#x} -> no .pdata range"),
            }
        }
        ["callers", va] => {
            let va = address(va)?;
            let found = query::callers(&pe, va)?;
            println!("{} callers of {va:#x}:", found.len());
            for site in found {
                match pe.function_at(site)? {
                    Some((start, end)) => println!("  @{site:#x}  in {start:#x}-{end:#x}"),
                    None => println!("  @{site:#x}"),
                }
            }
        }
        ["str", needle] => {
            for va in query::find_string(&pe, needle) {
                println!("  {va:#x}");
            }
        }
        ["resolve", va] => {
            let va = address(va)?;
            println!("{va:#x} -> {}", query::resolve(&pe, va)?);
        }
        _ => return Err(Error::new(USAGE)),
    }
    Ok(Outcome::Passed)
}

/// A count given as an option, or `default`.
fn count(args: &Args, flag: &str, default: usize) -> Result<usize> {
    args.value(flag).map_or(Ok(default), |v| {
        number(v).map(|n| usize::try_from(n).unwrap_or(usize::MAX))
    })
}

fn required(args: &Args, flag: &str) -> Result<PathBuf> {
    args.path(flag)
        .ok_or_else(|| Error::new(format!("{flag} is needed")))
}

pub(crate) fn field_differential(args: &Args) -> Result<Outcome> {
    let wire = args
        .value("--type")
        .ok_or_else(|| Error::new("--type is needed"))?;
    let options = field_diff::Options {
        wire: number(wire)?,
        min_samples: count(args, "--min-samples", 50)?,
        max_samples: count(args, "--max-samples", 20_000)?,
        length: args
            .value("--length")
            .map(|_| count(args, "--length", 0))
            .transpose()?,
        out: args.path("--out"),
    };
    let log = wirelog::text(&required(args, "--corpus")?, 0)?;
    let plan = args
        .path("--segments")
        .map(|p| Plan::load(&p))
        .transpose()?;
    field_diff::run(&log, plan.as_ref(), &options)?;
    Ok(Outcome::Passed)
}

pub(crate) fn segment_types(args: &Args) -> Result<Outcome> {
    let names = segment_types::names(&paths::repository()?.join("research/derived"));
    if args.has("--check") {
        let problems: Vec<String> = [
            (0x635, "ReceiveInputFromClient"),
            (0x169D, "QueryInventories"),
        ]
        .into_iter()
        .filter(|(wire, end)| !names.get(wire).is_some_and(|n| n.ends_with(end)))
        .map(|(wire, end)| format!("{wire:#x} is not named ...{end}"))
        .collect();
        return Ok(report(&problems, "segment-types name check"));
    }
    let corpus = required(args, "--corpus")?;
    let plan = Plan::load(&required(args, "--segments")?)?;
    let offset = match count(args, "--offset", 0)? {
        0 => plan.corpus_offset_at_start.unwrap_or(0),
        offset => offset,
    };
    let options = segment_types::Options {
        corpus: &corpus,
        offset,
        minimum: count(args, "--min", 3)?,
    };
    let log = wirelog::text(&corpus, offset)?;
    if server_log::matches(&log) {
        return Err(server_log::no_types("segment-types"));
    }
    let found = segment_types::analyse(&log, plan, &names, &options)?;
    found.print();
    if let Some(out) = args.path("--out") {
        write(&out, &json::render(&found, 1)?)?;
        println!("\nwrote {}", out.display());
    }
    Ok(Outcome::Passed)
}

pub(crate) fn inbound(args: &Args) -> Result<Outcome> {
    let repository = paths::repository()?;
    let research = repository.join("research");
    if args.has("--check") {
        let problems = inbound::problems(&research);
        return Ok(report(&problems, "inbound name and class check"));
    }
    let path = match args.words() {
        [] => repository.join(".azoth/logs/world.log"),
        [log] => PathBuf::from(log),
        _ => return Err(Error::new("give one log")),
    };
    let session = match args.value("--session") {
        None | Some("last") => inbound::Session::Last,
        Some("all") => inbound::Session::All,
        Some(other) => return Err(Error::new(format!("--session is last or all, not {other}"))),
    };
    let log = wirelog::text(&path, 0)?;
    if server_log::matches(&log) {
        return Err(server_log::no_types("inbound"));
    }
    let found = inbound::scan(&log, session, &research);
    found.print();
    if let Some(out) = args.path("--json") {
        write(&out, &json::render(&found, 2)?)?;
        println!("wrote {}", out.display());
    }
    Ok(Outcome::Passed)
}
