//! `map next`: the N most useful entries to work on, claimed for 45 minutes
//! so a second `map next` never hands out the same id.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::args::{Args, number};
use crate::commands::Outcome;
use crate::error::{Error, Result};
use crate::map::claims::{self, Claim};
use crate::map::entry::Entry;
use crate::map::kind::Kind;
use crate::map::note::{Note, State};
use crate::map::priority;
use crate::map::store::{Lock, read_jsonl};
use crate::paths;

const ENTRIES_FILE: &str = "research/atlas/map/entries.jsonl";
const NOTES_FILE: &str = "research/atlas/map/notes.jsonl";
const DEFAULT_COUNT: usize = 5;

/// The blind view of an entry a check pass is given: never the earlier note,
/// and never the area or children either, so a second look stays independent.
#[derive(Serialize)]
struct CheckItem {
    id: String,
    kind: Kind,
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    wire: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    guid: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    refs: Vec<String>,
}

impl From<&Entry> for CheckItem {
    fn from(entry: &Entry) -> Self {
        Self {
            id: entry.id.clone(),
            kind: entry.kind,
            name: entry.name.clone(),
            wire: entry.wire,
            guid: entry.guid.clone(),
            refs: entry.refs.clone(),
        }
    }
}

fn parse_count(args: &Args) -> Result<usize> {
    match args.value("--count") {
        None => Ok(DEFAULT_COUNT),
        Some(text) => Ok(usize::try_from(number(text)?).unwrap_or(usize::MAX)),
    }
}

pub(crate) fn run(args: &Args) -> Result<Outcome> {
    let agent = args
        .value("--agent")
        .ok_or_else(|| Error::new("--agent is needed"))?;
    let count = parse_count(args)?;
    let area_filter = args.value("--area");
    let kind_filter = args.value("--kind").map(str::parse::<Kind>).transpose()?;
    let check = args.has("--check");

    let repo = paths::repository()?;
    let _lock = Lock::acquire(&repo.join(".azoth/state"))?;

    let entries: Vec<Entry> = read_jsonl(&repo.join(ENTRIES_FILE))?;
    let notes: Vec<Note> = read_jsonl(&repo.join(NOTES_FILE))?;
    let claimed: HashSet<String> = claims::active(claims::load(&repo)?)
        .into_iter()
        .map(|c| c.id)
        .collect();

    let note_of: HashMap<&str, &Note> = notes.iter().map(|n| (n.id.as_str(), n)).collect();
    let mut child_of_read: HashSet<&str> = HashSet::new();
    for entry in &entries {
        if note_of.contains_key(entry.id.as_str()) {
            for child in &entry.children {
                child_of_read.insert(child.as_str());
            }
        }
    }

    let mut candidates: Vec<&Entry> = entries
        .iter()
        .filter(|e| area_filter.is_none_or(|a| e.area == a))
        .filter(|e| kind_filter.is_none_or(|k| e.kind == k))
        .filter(|e| !claimed.contains(&e.id))
        .filter(|e| match (check, note_of.get(e.id.as_str())) {
            (false, None) => true,
            (true, Some(note)) => note.state == State::Read,
            _ => false,
        })
        .collect();

    candidates.sort_by(|a, b| {
        priority::rank(&a.area)
            .cmp(&priority::rank(&b.area))
            .then(a.name.is_none().cmp(&b.name.is_none()))
            .then(
                child_of_read
                    .contains(b.id.as_str())
                    .cmp(&child_of_read.contains(a.id.as_str())),
            )
            .then(a.id.cmp(&b.id))
    });
    candidates.truncate(count);

    let ids: Vec<String> = candidates.iter().map(|e| e.id.clone()).collect();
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

    if check {
        let items: Vec<CheckItem> = candidates.iter().map(|e| CheckItem::from(*e)).collect();
        println!("{}", serde_json::to_string(&items)?);
    } else {
        println!("{}", serde_json::to_string(&candidates)?);
    }
    println!(
        "claimed {} id(s) for {agent}, expiring in {} minutes",
        ids.len(),
        CLAIM_SECONDS_MINUTES
    );
    Ok(Outcome::Passed)
}

const CLAIM_SECONDS_MINUTES: u64 = claims::CLAIM_SECONDS / 60;
