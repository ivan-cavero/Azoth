//! `map functions next`: the N most useful functions to work on, by the
//! same priority table and claims mechanism `map next` uses for entries.

use std::collections::HashSet;

use crate::args::{Args, number};
use crate::commands::Outcome;
use crate::error::{Error, Result};
use crate::map::claims::{self, Claim};
use crate::map::functions::record::FunctionRecord;
use crate::map::store::{Lock, read_jsonl};
use crate::paths;

const DEFAULT_COUNT: usize = 5;

/// A function's claim id, so it shares the claims file with entity ids
/// (`wire:3183`, ...) without colliding: no entity id starts with `0x`.
pub(crate) fn claim_id(va: &str) -> String {
    format!("function:{va}")
}

fn parse_count(args: &Args) -> Result<usize> {
    match args.value("--count") {
        None => Ok(DEFAULT_COUNT),
        Some(text) => Ok(usize::try_from(number(text)?).unwrap_or(usize::MAX)),
    }
}

/// Inside a priority tier: a function an anchor names directly (tied to a
/// message or state type) before one only reached by the call-graph spread,
/// then by how many other functions call it, most-called first, then by
/// address for a stable order.
fn rank(record: &FunctionRecord) -> (u8, bool, std::cmp::Reverse<u32>, &str) {
    let is_anchor = record.reason.starts_with("entry ");
    (
        record.priority,
        !is_anchor,
        std::cmp::Reverse(record.callers),
        record.va.as_str(),
    )
}

pub(crate) fn run(args: &Args) -> Result<Outcome> {
    let agent = args
        .value("--agent")
        .ok_or_else(|| Error::new("--agent is needed"))?;
    let count = parse_count(args)?;
    let area_filter = args.value("--area");

    let repo = paths::repository()?;
    let _lock = Lock::acquire(&repo.join(".azoth/state"))?;

    let records: Vec<FunctionRecord> = read_jsonl(&repo.join(crate::map::functions::INDEX_FILE))?;
    let claimed: HashSet<String> = claims::active(claims::load(&repo)?)
        .into_iter()
        .map(|c| c.id)
        .collect();

    let mut candidates: Vec<&FunctionRecord> = records
        .iter()
        .filter(|r| area_filter.is_none_or(|a| r.area == a))
        .filter(|r| !claimed.contains(&claim_id(&r.va)))
        .collect();
    candidates.sort_by(|a, b| rank(a).cmp(&rank(b)));
    candidates.truncate(count);

    let ids: Vec<String> = candidates.iter().map(|r| claim_id(&r.va)).collect();
    let mut claims_now = claims::active(claims::load(&repo)?);
    let expires = claims::expires_at();
    for id in &ids {
        claims_now.retain(|c| c.id != *id);
        claims_now.push(Claim {
            id: id.clone(),
            agent: agent.to_owned(),
            expires_unix: expires,
        });
    }
    claims::save(&repo, &claims_now)?;

    println!("{}", serde_json::to_string(&candidates)?);
    println!(
        "claimed {} function(s) for {agent}, expiring in {} minutes",
        ids.len(),
        claims::CLAIM_SECONDS / 60
    );
    Ok(Outcome::Passed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::functions::record::Status;

    fn record(va: &str, priority: u8, callers: u32, reason: &str) -> FunctionRecord {
        FunctionRecord {
            va: va.to_owned(),
            end: va.to_owned(),
            status: Status::Complete,
            pdata: true,
            area: "movement".into(),
            reason: reason.to_owned(),
            priority,
            strings: Vec::new(),
            callees: Vec::new(),
            callers,
        }
    }

    #[test]
    fn ranks_by_priority_then_anchor_then_callers_then_address() {
        let mut records = [
            record("0x3", 2, 10, "no anchor, no string match"),
            record("0x1", 1, 1, "entry wire:1"),
            record("0x2", 1, 5, "no anchor, no string match"),
        ];
        records.sort_by(|a, b| rank(a).cmp(&rank(b)));
        let order: Vec<&str> = records.iter().map(|r| r.va.as_str()).collect();
        assert_eq!(order, ["0x1", "0x2", "0x3"]);
    }

    #[test]
    fn claim_id_cannot_collide_with_an_entity_id() {
        assert_eq!(claim_id("0x140001000"), "function:0x140001000");
    }
}
