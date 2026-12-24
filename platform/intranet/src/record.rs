//! The records of `research/KNOWLEDGE.md`. They are read as strictly as
//! `tools/everfall-knowledge` reads them, so both count the same ones: a file that breaks
//! a rule is a problem to show, not a record.

use crate::Failure;
use serde::{Deserialize, Deserializer, de::DeserializeOwned};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// The shape drawn beside a state, so it reads without colour (DESIGN.md, "Signature").
/// The best state comes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Mark {
    Full,
    Half,
    Dot,
    Empty,
    Bar,
    Cross,
}

/// Where something stands: a word and its mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct State {
    pub(crate) mark: Mark,
    pub(crate) label: &'static str,
}

const fn state(mark: Mark, label: &'static str) -> State {
    State { mark, label }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum FindingStatus {
    Current,
    Corrected,
    Superseded,
}

impl FindingStatus {
    pub(crate) const fn state(self) -> State {
        match self {
            Self::Current => state(Mark::Full, "Current"),
            Self::Corrected => state(Mark::Bar, "Corrected"),
            Self::Superseded => state(Mark::Cross, "Superseded"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum EvidenceKind {
    Decompile,
    Capture,
    Live,
    Ab,
    StaticData,
    Inference,
}

impl EvidenceKind {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Decompile => "decompiled code",
            Self::Capture => "capture",
            Self::Live => "live client",
            Self::Ab => "A/B test",
            Self::StaticData => "static data",
            Self::Inference => "inference",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum RunResult {
    Confirmed,
    Refuted,
    Inconclusive,
    Failed,
}

impl RunResult {
    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Confirmed => "confirmed",
            Self::Refuted => "refuted",
            Self::Inconclusive => "inconclusive",
            Self::Failed => "failed",
        }
    }

    pub(crate) const fn state(self) -> State {
        match self {
            Self::Confirmed => state(Mark::Full, "Confirmed"),
            Self::Refuted => state(Mark::Bar, "Refuted"),
            Self::Inconclusive => state(Mark::Empty, "Inconclusive"),
            Self::Failed => state(Mark::Cross, "Failed"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Client {
    Stock,
    PrivatePatched,
}

impl Client {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Stock => "stock",
            Self::PrivatePatched => "private, patched",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Priority {
    Next,
    Normal,
    Later,
}

impl Priority {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Next => "Next",
            Self::Normal => "Normal",
            Self::Later => "Later",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum PendingState {
    Open,
    Blocked,
    Done,
    Dropped,
}

impl PendingState {
    pub(crate) const ALL: [Self; 4] = [Self::Open, Self::Blocked, Self::Done, Self::Dropped];

    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Blocked => "blocked",
            Self::Done => "done",
            Self::Dropped => "dropped",
        }
    }

    pub(crate) const fn state(self) -> State {
        match self {
            Self::Open => state(Mark::Dot, "Open"),
            Self::Blocked => state(Mark::Bar, "Blocked"),
            Self::Done => state(Mark::Full, "Done"),
            Self::Dropped => state(Mark::Cross, "Dropped"),
        }
    }

    pub(crate) const fn is_unfinished(self) -> bool {
        matches!(self, Self::Open | Self::Blocked)
    }
}

/// How well we understand something, least first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Knowledge {
    None,
    Identified,
    Decoded,
    Understood,
}

impl Knowledge {
    pub(crate) const ALL: [Self; 4] = [
        Self::None,
        Self::Identified,
        Self::Decoded,
        Self::Understood,
    ];

    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Identified => "identified",
            Self::Decoded => "decoded",
            Self::Understood => "understood",
        }
    }

    pub(crate) const fn state(self) -> State {
        match self {
            Self::None => state(Mark::Empty, "None"),
            Self::Identified => state(Mark::Dot, "Identified"),
            Self::Decoded => state(Mark::Half, "Decoded"),
            Self::Understood => state(Mark::Full, "Understood"),
        }
    }

    /// What the state means, as research/KNOWLEDGE.md defines it.
    pub(crate) const fn means(self) -> &'static str {
        match self {
            Self::None => "We know the game does it, not how",
            Self::Identified => "We can name the messages, functions or tables involved",
            Self::Decoded => "We can read the data: layout and field types",
            Self::Understood => "We can say what each part means and predicted a live result",
        }
    }
}

/// How well the Rust server does something, least first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Server {
    None,
    Partial,
    Implemented,
    Verified,
}

impl Server {
    pub(crate) const ALL: [Self; 4] =
        [Self::None, Self::Partial, Self::Implemented, Self::Verified];

    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Partial => "partial",
            Self::Implemented => "implemented",
            Self::Verified => "verified",
        }
    }

    pub(crate) const fn state(self) -> State {
        match self {
            Self::None => state(Mark::Empty, "None"),
            Self::Partial => state(Mark::Dot, "Partial"),
            Self::Implemented => state(Mark::Half, "Implemented"),
            Self::Verified => state(Mark::Full, "Verified"),
        }
    }

    /// What the state means, as research/KNOWLEDGE.md defines it.
    pub(crate) const fn means(self) -> &'static str {
        match self {
            Self::None => "The Rust server does not do it",
            Self::Partial => "It does some of it, or replays captured bytes",
            Self::Implemented => "It does it, with tests",
            Self::Verified => "A real client confirmed it",
        }
    }
}

/// Something we discovered.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Finding {
    pub(crate) id: String,
    #[serde(deserialize_with = "date")]
    pub(crate) date: String,
    pub(crate) title: String,
    pub(crate) status: FindingStatus,
    pub(crate) replaced_by: Option<String>,
    pub(crate) evidence: Vec<EvidenceKind>,
    #[serde(deserialize_with = "hashes")]
    pub(crate) builds: Vec<String>,
    #[serde(deserialize_with = "numbers")]
    pub(crate) wires: Vec<String>,
    #[serde(deserialize_with = "numbers")]
    pub(crate) functions: Vec<String>,
    pub(crate) cards: Vec<String>,
    pub(crate) runs: Vec<String>,
    pub(crate) source: Option<String>,
}

/// Something we tried.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Run {
    pub(crate) id: String,
    #[serde(deserialize_with = "date")]
    pub(crate) date: String,
    pub(crate) title: String,
    pub(crate) result: RunResult,
    #[serde(deserialize_with = "hash")]
    pub(crate) build: String,
    pub(crate) client: Client,
    #[serde(default, deserialize_with = "optional_hash")]
    pub(crate) server: Option<String>,
    pub(crate) folder: String,
    pub(crate) findings: Vec<String>,
}

/// Something left to do or to answer.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Pending {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) area: String,
    pub(crate) priority: Priority,
    pub(crate) state: PendingState,
    pub(crate) blocked_by: Option<String>,
    pub(crate) system: Option<String>,
    pub(crate) sources: Vec<String>,
}

/// A part of the game.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct System {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) why: String,
    pub(crate) capabilities: Vec<Capability>,
}

/// One thing the game does.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Capability {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) knowledge: Knowledge,
    pub(crate) server: Server,
    pub(crate) evidence: Vec<String>,
    pub(crate) missing: String,
    #[serde(default)]
    pub(crate) lab: bool,
    #[serde(default)]
    pub(crate) reviewed: bool,
}

/// The totals saved on one day.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Day {
    #[serde(deserialize_with = "date")]
    pub(crate) date: String,
    pub(crate) systems: usize,
    pub(crate) capabilities: usize,
    pub(crate) reviewed: usize,
    pub(crate) knowledge: StateCounts<Knowledge>,
    pub(crate) server: StateCounts<Server>,
    pub(crate) components: usize,
    pub(crate) components_classified: usize,
    pub(crate) cards: usize,
    pub(crate) findings: usize,
    pub(crate) runs: usize,
    pub(crate) pending: usize,
}

/// One UTC day of world server health, aggregated from the world logs.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ServerDay {
    #[serde(deserialize_with = "date")]
    pub(crate) date: String,
    pub(crate) peak_players: Option<u64>,
    pub(crate) frozen_peak: Option<u64>,
    pub(crate) peer_samples: u64,
    pub(crate) tick_samples: u64,
    pub(crate) tick_avg_us: Option<u64>,
    pub(crate) tick_max_us: Option<u64>,
    pub(crate) overruns_max: Option<u64>,
    pub(crate) ticks_max: Option<u64>,
    pub(crate) log_files: u64,
    pub(crate) first_at: String,
    pub(crate) last_at: String,
}

/// How many capabilities are in each state.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(bound = "S: Ord + Deserialize<'de>")]
pub(crate) struct StateCounts<S>(BTreeMap<S, usize>);

impl<S: Ord + Copy> StateCounts<S> {
    pub(crate) fn of(states: impl Iterator<Item = S>) -> Self {
        let mut counts = BTreeMap::new();
        for state in states {
            *counts.entry(state).or_default() += 1;
        }
        Self(counts)
    }

    pub(crate) fn get(&self, state: S) -> usize {
        self.0.get(&state).copied().unwrap_or_default()
    }
}

/// How many functions each client build has.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Inventory {
    pub(crate) builds: Vec<MeasuredBuild>,
}

/// The size of one client build.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MeasuredBuild {
    #[serde(deserialize_with = "hash")]
    pub(crate) build: String,
    pub(crate) version: String,
    #[serde(deserialize_with = "date")]
    pub(crate) measured: String,
    pub(crate) functions: usize,
    pub(crate) code_bytes: usize,
    pub(crate) method: String,
}

/// What a thing of the protocol is, as we know it today. `checks ontology-validate` owns
/// its rules, so this reads only what a page shows.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Card {
    pub(crate) uid: String,
    pub(crate) kind: String,
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) aliases: Vec<String>,
    pub(crate) summary: String,
    #[serde(default)]
    pub(crate) purpose: String,
    #[serde(default)]
    pub(crate) authority: String,
    #[serde(default)]
    pub(crate) lifecycle: BTreeMap<String, Value>,
    #[serde(default)]
    pub(crate) wire: CardWire,
    #[serde(default)]
    pub(crate) envelope: String,
    #[serde(default)]
    pub(crate) fields: Vec<Field>,
    #[serde(default)]
    pub(crate) relations: Vec<Relation>,
    pub(crate) confidence: String,
    pub(crate) status: String,
    #[serde(default)]
    pub(crate) evidence: Vec<CardEvidence>,
    #[serde(default)]
    pub(crate) build: Option<String>,
    #[serde(default)]
    pub(crate) owners: Owners,
}

impl Card {
    /// The wire ids it explains. A card about a part of a message names the message only
    /// in an alias: `wire:0x13` or `wire-type:3935 group 2`.
    pub(crate) fn wires(&self) -> Vec<u32> {
        let own = match &self.wire.id {
            Some(Value::Number(number)) => number.as_u64().and_then(|id| id.try_into().ok()),
            Some(Value::String(text)) => wire_number(text),
            _ => None,
        };
        let named = self.aliases.iter().filter_map(|alias| {
            let id = alias
                .strip_prefix("wire:")
                .or_else(|| alias.strip_prefix("wire-type:"))?;
            wire_number(id.split(' ').next()?)
        });
        let mut ids: Vec<u32> = own.into_iter().chain(named).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// The heading its kind goes under.
    pub(crate) fn group(&self) -> &str {
        match self.kind.as_str() {
            "message" => "Messages",
            "codec" => "Codecs",
            "flow" => "Flows",
            "endpoint" => "Endpoints",
            "command" => "Commands",
            "system" => "Systems",
            other => other,
        }
    }

    pub(crate) fn state(&self) -> State {
        match self.status.as_str() {
            "verified" => state(Mark::Full, "Verified"),
            "implemented" => state(Mark::Half, "Implemented"),
            _ => state(Mark::Dot, "Candidate"),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct CardWire {
    id: Option<Value>,
    pub(crate) direction: Option<String>,
    pub(crate) transport: Option<String>,
}

/// Reads `0xf7f` or `121`.
fn wire_number(text: &str) -> Option<u32> {
    match text.strip_prefix("0x") {
        Some(digits) => u32::from_str_radix(digits, 16).ok(),
        None => text.parse().ok(),
    }
}

/// One field of a card.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Field {
    pub(crate) name: String,
    pub(crate) meaning: String,
    #[serde(rename = "type")]
    pub(crate) codec: String,
    #[serde(default)]
    pub(crate) evidence: String,
    #[serde(default)]
    pub(crate) note: String,
    pub(crate) offset: Option<Value>,
    pub(crate) size: Option<Value>,
    pub(crate) provenance: Option<String>,
}

impl Field {
    pub(crate) fn is_explained(&self) -> bool {
        self.meaning == "known"
    }

    pub(crate) fn state(&self) -> State {
        match self.meaning.as_str() {
            "known" => state(Mark::Full, "Known"),
            "layout-only" => state(Mark::Half, "Layout only"),
            _ => state(Mark::Empty, "Unknown"),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Relation {
    pub(crate) op: String,
    pub(crate) to: String,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct CardEvidence {
    #[serde(rename = "type")]
    pub(crate) kind: String,
    #[serde(rename = "ref")]
    pub(crate) reference: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct Owners {
    #[serde(rename = "crate")]
    pub(crate) package: Option<String>,
    pub(crate) module: Option<String>,
}

/// A Markdown record: its header and the text that follows.
#[derive(Debug, Clone)]
pub(crate) struct Text<T> {
    pub(crate) record: T,
    pub(crate) body: String,
}

/// Splits a Markdown record into its header and its text. Values are plain text or
/// `[a, b]`, and an empty value counts as absent.
pub(crate) fn read_text<T: DeserializeOwned>(text: &str) -> Result<Text<T>, Failure> {
    let rest = text
        .strip_prefix("---\n")
        .ok_or_else(|| Failure::new("no front matter"))?;
    let (header, body) = rest
        .split_once("\n---\n")
        .ok_or_else(|| Failure::new("front matter is not closed"))?;
    let mut values = Map::new();
    for line in header.lines().filter(|line| !line.is_empty()) {
        let (key, value) = line
            .split_once(':')
            .ok_or_else(|| Failure::new(format!("bad front matter line: {line}")))?;
        let key = key.trim();
        if values
            .insert(key.to_owned(), header_value(value.trim()))
            .is_some()
        {
            return Err(Failure::new(format!("{key} appears twice")));
        }
    }
    let record = serde_json::from_value(Value::Object(values))
        .map_err(|error| Failure::new(error.to_string()))?;
    Ok(Text {
        record,
        body: body.to_owned(),
    })
}

fn header_value(value: &str) -> Value {
    if value.is_empty() {
        return Value::Null;
    }
    match value
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    {
        Some(items) => items
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .collect(),
        None => Value::from(value),
    }
}

fn is_lower_hex(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn is_hash(text: &str) -> bool {
    text.len() == 64 && is_lower_hex(text)
}

fn is_number(text: &str) -> bool {
    text.strip_prefix("0x").is_some_and(is_lower_hex)
}

fn is_date(text: &str) -> bool {
    let part = |range: std::ops::Range<usize>| -> Option<u32> {
        let digits = text.get(range)?;
        digits
            .bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| digits.parse().ok())?
    };
    let (Some(year), Some(month), Some(day)) = (part(0..4), part(5..7), part(8..10)) else {
        return false;
    };
    let is_leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let last_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap => 29,
        2 => 28,
        _ => return false,
    };
    text.len() == 10
        && text.as_bytes()[4] == b'-'
        && text.as_bytes()[7] == b'-'
        && (1..=last_day).contains(&day)
}

/// Keeps a text only when it follows its rule.
fn checked<E: serde::de::Error>(
    text: String,
    follows: fn(&str) -> bool,
    rule: &str,
) -> Result<String, E> {
    if follows(&text) {
        Ok(text)
    } else {
        Err(E::custom(format!("\"{text}\" is not {rule}")))
    }
}

const HASH_RULE: &str = "a full lowercase SHA-256";
const NUMBER_RULE: &str = "a lowercase hex number such as 0xf7f";

fn date<'de, D: Deserializer<'de>>(input: D) -> Result<String, D::Error> {
    checked(
        String::deserialize(input)?,
        is_date,
        "a date such as 2026-12-22",
    )
}

fn hash<'de, D: Deserializer<'de>>(input: D) -> Result<String, D::Error> {
    checked(String::deserialize(input)?, is_hash, HASH_RULE)
}

fn optional_hash<'de, D: Deserializer<'de>>(input: D) -> Result<Option<String>, D::Error> {
    Option::<String>::deserialize(input)?
        .map(|text| checked(text, is_hash, HASH_RULE))
        .transpose()
}

fn hashes<'de, D: Deserializer<'de>>(input: D) -> Result<Vec<String>, D::Error> {
    Vec::<String>::deserialize(input)?
        .into_iter()
        .map(|text| checked(text, is_hash, HASH_RULE))
        .collect()
}

fn numbers<'de, D: Deserializer<'de>>(input: D) -> Result<Vec<String>, D::Error> {
    Vec::<String>::deserialize(input)?
        .into_iter()
        .map(|text| checked(text, is_number, NUMBER_RULE))
        .collect()
}

/// Reads one JSON file.
pub(crate) fn read_json<T: DeserializeOwned>(text: &str) -> Result<T, Failure> {
    serde_json::from_str(text).map_err(|error| Failure::new(error.to_string()))
}

/// Reads the saved days, oldest first. One bad line makes the whole history unreadable,
/// as in the records tool.
pub(crate) fn read_history(text: &str) -> Result<Vec<Day>, Failure> {
    text.lines().map(read_json).collect()
}

pub(crate) fn read_server_history(text: &str) -> Result<Vec<ServerDay>, Failure> {
    text.lines().map(read_json).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PENDING: &str = "---\nid: pending-x\ntitle: Do: this\narea: ops\npriority: next\n\
        state: blocked\nblocked_by: pending-y\nsystem:\nsources: [a.md:1, b.md]\n---\n\nText\n";

    #[test]
    fn a_header_keeps_colons_lists_and_absent_values() {
        let text = read_text::<Pending>(PENDING).unwrap();
        assert_eq!(text.record.title, "Do: this");
        assert_eq!(text.record.system, None);
        assert_eq!(text.record.blocked_by.as_deref(), Some("pending-y"));
        assert_eq!(text.record.sources, ["a.md:1", "b.md"]);
        assert_eq!(text.body, "\nText\n");
    }

    #[test]
    fn a_broken_record_says_what_is_wrong() {
        let problem = |text: &str| read_text::<Pending>(text).unwrap_err().to_string();
        assert_eq!(problem("no header"), "no front matter");
        assert_eq!(problem("---\nid: x\n"), "front matter is not closed");
        assert_eq!(problem("---\nid: x\nid: y\n---\n"), "id appears twice");
        assert!(problem(&PENDING.replace("next", "soon")).contains("soon"));
        assert!(problem(&PENDING.replace("area", "zone")).contains("zone"));
    }

    #[test]
    fn dates_hashes_and_numbers_are_checked() {
        assert!(is_date("2026-12-24") && is_date("2028-02-29"));
        for wrong in ["2026-02-29", "2026-13-01", "2026-1-01", "2026/12/24", "24"] {
            assert!(!is_date(wrong), "{wrong}");
        }
        assert!(is_number("0xf7f") && !is_number("0xF7F") && !is_number("0x"));
        assert!(is_hash(&"a".repeat(64)) && !is_hash(&"a".repeat(63)));
    }

    #[test]
    fn a_card_names_its_wire_ids_in_several_ways() {
        let wires = |wire: &str, aliases: &str| {
            let json = format!(
                r#"{{"uid":"x","kind":"message","name":"X","summary":"","confidence":"",
                    "status":"candidate","wire":{wire},"aliases":{aliases}}}"#
            );
            serde_json::from_str::<Card>(&json).unwrap().wires()
        };
        assert_eq!(wires(r#"{"id":"0xa4"}"#, r#"["wire:0xa4"]"#), [0xa4]);
        assert_eq!(wires(r#"{"id":"121"}"#, "[]"), [121]);
        assert_eq!(wires(r#"{"id":422}"#, "[]"), [422]);
        assert_eq!(wires(r#"{"id":"carrier-cmd-1"}"#, "[]").len(), 0);
        assert_eq!(
            wires("{}", r#"["wire-type:3935 group 2", "wire: none"]"#),
            [3935]
        );
        assert_eq!(wires(r#"{"id":"0x3"}"#, r#"["wire:0x13"]"#), [0x3, 0x13]);
    }
}
