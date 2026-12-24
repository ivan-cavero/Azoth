//! `map functions build`: the whole index, computed once from the shared
//! zword sweep plus the entity map's own anchors.

use std::collections::HashSet;

use crate::args::{Args, number};
use crate::commands::{self, Outcome};
use crate::error::Result;
use crate::map::REQUIRED_BUILD_SHA256;
use crate::map::entry::Entry;
use crate::map::functions::fetch::{self, Zword};
use crate::map::functions::record::FunctionRecord;
use crate::map::functions::strings_table::StringsTable;
use crate::map::functions::{anchor, classify, scan};
use crate::map::store::{read_jsonl, write_jsonl};
use crate::paths;

const ENTRIES_FILE: &str = "research/atlas/map/entries.jsonl";

/// The identifier zword assigned to the whole-image sweep of
/// `REQUIRED_BUILD_SHA256`, from `zword catalog --binary-id <sha>`. A
/// rebuilt sweep gets a new one; update this constant when that happens.
const SWEEP_ID: &str = "c6ceda9730e36df858e0731ec29e7e0a443220d950b6ff8b63e2f9f1cb925b47";

/// Workers the LIMITS this project runs under allow for a background bulk
/// fetch like this one.
const DEFAULT_WORKERS: usize = 6;

fn format_va(va: u64) -> String {
    format!("0x{va:x}")
}

pub(crate) fn run(args: &Args) -> Result<Outcome> {
    let repo = paths::repository()?;
    let pe = commands::open(args)?;
    if pe.sha256() != REQUIRED_BUILD_SHA256 {
        println!(
            "INVARIANT FAILED: the executable is build {}, not the required {REQUIRED_BUILD_SHA256}",
            pe.sha256()
        );
        return Ok(Outcome::Failed);
    }

    let workers = match args.value("--workers") {
        Some(text) => usize::try_from(number(text)?).unwrap_or(DEFAULT_WORKERS),
        None => DEFAULT_WORKERS,
    };

    let zword = Zword {
        exe: repo.join(".azoth/tools/zword/v0.2.4/zword.exe"),
        store: repo.join(".azoth/zword-store"),
        binary_id: pe.sha256().to_owned(),
        sweep_id: SWEEP_ID.to_owned(),
    };
    let total =
        fetch::sweep_candidate_count(&zword.exe, &zword.store, &zword.binary_id, &zword.sweep_id)?;
    println!("fetching {total} candidates from the shared sweep with {workers} worker(s)...");
    let candidates = fetch::fetch_all(&zword, total, workers)?;
    println!("fetched {} candidates", candidates.len());

    let pdata = pe.functions()?;
    let pdata_starts: HashSet<u64> = pdata.iter().map(|&(start, _)| start).collect();
    let pdata_ends: std::collections::HashMap<u64, u64> = pdata.iter().copied().collect();

    let mut records: Vec<FunctionRecord> = candidates
        .iter()
        .map(|c| {
            let confirmed = pdata_starts.contains(&c.va);
            let end = if confirmed {
                pdata_ends[&c.va]
            } else if c.end > c.va {
                c.end
            } else {
                c.va + 1
            };
            FunctionRecord {
                va: format_va(c.va),
                end: format_va(end),
                status: c.status,
                pdata: confirmed,
                area: "unsorted".to_owned(),
                reason: String::new(),
                priority: 4,
                strings: Vec::new(),
                callees: Vec::new(),
                callers: 0,
            }
        })
        .collect();
    let candidate_vas: HashSet<u64> = candidates.iter().map(|c| c.va).collect();
    let gap = pdata_starts.difference(&candidate_vas).count();
    if gap > 0 {
        println!("{gap} .pdata start(s) have no matching sweep candidate (not added as rows)");
    }

    let text = pe.section(".text")?;
    let text_bytes = pe.bytes_of(text);
    let strings = StringsTable::build(&pe);
    let address_set: HashSet<u64> = candidate_vas.union(&pdata_starts).copied().collect();

    println!("scanning .text for direct calls and string references...");
    let chunk_size = records.len().div_ceil(workers.max(1)).max(1);
    std::thread::scope(|scope| {
        for chunk in records.chunks_mut(chunk_size) {
            let text = &text;
            let address_set = &address_set;
            let strings = &strings;
            scope.spawn(move || {
                for record in chunk.iter_mut() {
                    let (Some(va), Some(end)) =
                        (record.va(), crate::map::functions::parse_va(&record.end))
                    else {
                        continue;
                    };
                    let (callees, found_strings) =
                        scan::scan_function(text, text_bytes, va, end, address_set, strings);
                    record.callees = callees;
                    record.strings = found_strings;
                }
            });
        }
    });

    println!("classifying by anchor and call-graph spread...");
    let entries: Vec<Entry> = read_jsonl(&repo.join(ENTRIES_FILE))?;
    let anchors = anchor::collect(&entries);
    println!("{} anchor address(es) from the entity map", anchors.len());
    classify::classify(&mut records, &anchors);

    let index_path = repo.join(crate::map::functions::INDEX_FILE);
    write_jsonl(&index_path, &records)?;
    println!(
        "wrote {} function(s) to {}",
        records.len(),
        index_path.display()
    );
    Ok(Outcome::Passed)
}
