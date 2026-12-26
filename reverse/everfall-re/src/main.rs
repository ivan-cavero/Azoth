//! Read the New World client executable and write the research records. Static
//! file reading only: nothing here starts or attaches to the game.

mod args;
mod bytes;
mod commands;
mod error;
mod export;
mod json;
mod map;
mod message_names;
mod paths;
mod pe;
mod query;
mod scan;
mod typeindex;
mod wirelog;

use std::process::ExitCode;

use crate::args::Args;
use crate::commands::Outcome;
use crate::error::{Error, Result};

const HELP: &str = "\
everfall-re <command> [--exe PATH] [--typeindex PATH] [--out PATH] [--check]

  az-types        research/atlas/az-type-registry.json
  traits          research/atlas/aoi-trait-registry.json
  messages        research/atlas/javelin-messages.json
  wire-names      research/derived/wire-type-names.json   [--registry PATH]
  facets          research/derived/client-facet-factories.json
  rtti            research/derived/rtti-classes.json      (rtti find <text>)
  message-names   <wire>... | --check | --scan-unresolved [--limit N] [--out PATH]
  pe              info | func <va> | callers <va> | str <text> | resolve <va>

  field-differential --type N --corpus LOG [--segments PLAN] [--length N]
                     [--min-samples N] [--max-samples N] [--out PATH]
  segment-types      --corpus LOG --segments PLAN [--offset N] [--min N] [--out PATH]
  inbound            [LOG] [--session last|all] [--json PATH]
  export-spawn-fragments [--bodies PATH] [--out PATH]
  export-wire-bodies [--corpus PATH] [--log PATH]... [--out PATH]
  export-wire-fixtures [LOG] [--corpus PATH] [--out PATH] [--limit N]
                       [--state-limit N] [--state-max-bytes N]

  map build          [--out PATH] [--check]
  map next           --count N --agent NAME [--check] [--area A] [--kind K]
  map put            <file.json>
  map release        --agent NAME
  map coverage       [--functions-total N --functions-decompiled N]
  map check
  map show           <id>
  map disputes
  map functions build  [--workers N]
  map functions next   --count N --agent NAME [--area A]
  map functions show   <0x...>
  map functions stats

--check verifies and writes nothing. A record that fails its checks is never written.";

fn run(mut words: impl Iterator<Item = String>) -> Result<Outcome> {
    let command = words.next().unwrap_or_default();
    let args = Args::parse(
        words,
        &[
            "--exe",
            "--typeindex",
            "--registry",
            "--out",
            "--limit",
            "--type",
            "--corpus",
            "--segments",
            "--length",
            "--min-samples",
            "--max-samples",
            "--offset",
            "--min",
            "--session",
            "--json",
            "--log",
            "--state-limit",
            "--state-max-bytes",
            "--bodies",
            "--count",
            "--agent",
            "--area",
            "--kind",
            "--functions-total",
            "--functions-decompiled",
            "--workers",
        ],
        &["--check", "--scan-unresolved"],
    )?;
    match command.as_str() {
        "az-types" => commands::az_types(&args),
        "traits" => commands::traits(&args),
        "messages" => commands::messages(&args),
        "wire-names" => commands::wire_names(&args),
        "facets" => commands::facets(&args),
        "rtti" => commands::rtti(&args),
        "message-names" => commands::message_names(&args),
        "pe" => commands::pe(&args),
        "field-differential" => commands::field_differential(&args),
        "segment-types" => commands::segment_types(&args),
        "inbound" => commands::inbound(&args),
        "export-spawn-fragments" => export::spawn_fragments::run(&args),
        "export-wire-bodies" => export::wire_bodies::run(&args),
        "export-wire-fixtures" => export::wire_fixtures::run(&args),
        "map" => map::run(&args),
        "help" | "--help" | "-h" => {
            println!("{HELP}");
            Ok(Outcome::Passed)
        }
        _ => Err(Error::new(HELP)),
    }
}

fn main() -> ExitCode {
    match run(std::env::args().skip(1)) {
        Ok(Outcome::Passed) => ExitCode::SUCCESS,
        Ok(Outcome::Failed) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("everfall-re: {error}");
            ExitCode::from(2)
        }
    }
}
