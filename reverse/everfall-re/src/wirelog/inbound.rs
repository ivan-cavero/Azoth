//! What the client asks the server for: per wire type, its name, count and kind.
//! A request is waiting for an answer; a notification is not.

use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

use super::tally::Tally;
use super::{MARKER, event, optional_json, records, rows, typed_at};
use crate::json;

const PING: u64 = 349;
const INPUT: u64 = 1589;
const REGISTRATION_V3: u64 = 19;

#[derive(Default, Clone)]
struct Known {
    name: Option<String>,
    source: Option<String>,
    guid: Option<String>,
}

fn text(value: &Value) -> Option<String> {
    value.as_str().filter(|s| !s.is_empty()).map(str::to_owned)
}

fn lower_guid(guid: Option<&str>) -> String {
    guid.unwrap_or_default().to_ascii_lowercase()
}

/// Names from four tables, weakest last: the registration-hook table, the
/// adjacency table, the Javelin registry, the AZ registry. A registry only fills
/// a type that both tables leave unnamed.
struct Names(HashMap<u64, Known>);

impl Names {
    fn load(research: &Path) -> Self {
        let mut out: HashMap<u64, Known> = HashMap::new();
        let adjacent = optional_json(&research.join("derived/wire-type-names.json"));
        for row in rows(&adjacent, "names") {
            if let Some(wire) = row["wire_type"].as_u64() {
                let known = Known {
                    name: text(&row["name"]),
                    source: text(&row["source"]),
                    guid: text(&row["guid"]),
                };
                out.insert(wire, known);
            }
        }
        let javelin = optional_json(&research.join("atlas/javelin-messages.json"));
        let mut by_guid = HashMap::new();
        for row in rows(&javelin, "messages") {
            let Some(name) = text(&row["name"]) else {
                continue;
            };
            let guid = lower_guid(row["guid"].as_str());
            if !guid.is_empty() {
                by_guid.insert(guid, name.clone());
            }
            if let Some(wire) = row["wire_type"].as_u64() {
                let known = out.entry(wire).or_default();
                if known.name.is_none() {
                    known.name = Some(name);
                    known.source = Some("javelin-registry".to_owned());
                }
            }
        }
        let fill =
            |out: &mut HashMap<u64, Known>, by_guid: &HashMap<String, String>, source: &str| {
                for known in out.values_mut().filter(|k| k.name.is_none()) {
                    if let Some(name) = by_guid.get(&lower_guid(known.guid.as_deref())) {
                        known.name = Some(name.clone());
                        known.source = Some(source.to_owned());
                    }
                }
            };
        fill(&mut out, &by_guid, "javelin-registry");
        let az = optional_json(&research.join("atlas/az-type-registry.json"));
        let mut by_guid = HashMap::new();
        for row in rows(&az, "types") {
            let guid = lower_guid(row["guid"].as_str());
            if let (false, Some(name)) = (guid.is_empty(), text(&row["name"])) {
                by_guid.entry(guid).or_insert(name);
            }
        }
        fill(&mut out, &by_guid, "az-registry");
        for (wire, name) in super::segment_types::names(&research.join("derived")) {
            out.entry(wire).or_default().name = Some(name);
        }
        Self(out)
    }

    fn name(&self, wire: u64) -> Option<&str> {
        self.0.get(&wire)?.name.as_deref()
    }
}

fn classify(wire: u64, channel: u8, name: Option<&str>) -> &'static str {
    match (wire, name) {
        _ if channel == 3 => "transport",
        (REGISTRATION_V3, _) => "v3-registration",
        (INPUT, _) => "input-stream",
        (PING, _) | (_, Some("PingMsg")) => "transport",
        (_, Some(name)) if name.contains("ServerFacet_") => "request",
        (_, Some(_)) => "notification",
        _ => "unknown",
    }
}

#[derive(Serialize)]
struct Row {
    wire_type: u64,
    name: Option<String>,
    source: Option<String>,
    guid: Option<String>,
    channels: Vec<u8>,
    count: usize,
    kind: &'static str,
}

#[derive(Serialize)]
struct Stats {
    datagrams_parsed: usize,
    datagrams_unparsed: usize,
    #[serde(serialize_with = "json::pairs")]
    records_by_channel: Vec<(String, usize)>,
}

#[derive(Serialize)]
pub(crate) struct Inventory {
    session: &'static str,
    stats: Stats,
    types: Vec<Row>,
    request_types: Vec<u64>,
}

/// Which part of the log to read.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Session {
    /// From the last `listening-dtls` line.
    Last,
    All,
}

pub(crate) fn scan(log: &str, session: Session, research: &Path) -> Inventory {
    let lines: Vec<&str> = log.lines().collect();
    let from = match session {
        Session::Last => lines
            .iter()
            .rposition(|l| l.contains("listening-dtls"))
            .unwrap_or(0),
        Session::All => 0,
    };
    let mut seen: Tally<(u8, u64)> = Tally::default();
    let mut channels: Tally<u8> = Tally::default();
    let (mut parsed, mut failed) = (0, 0);
    for event in lines[from..].iter().filter_map(|l| event(l)) {
        if event.event.as_deref() != Some("app-data") {
            continue;
        }
        let raw = event.raw_full.filter(|r| !r.is_empty()).or(event.raw);
        let Some(read) = records(raw.as_deref().unwrap_or_default()) else {
            failed += 1;
            continue;
        };
        parsed += 1;
        for record in read {
            channels.add(&record.channel(), 1);
            // The client's container puts the marker at 24, the server's at 0.
            let typed = [0, MARKER]
                .into_iter()
                .find_map(|at| typed_at(record.payload(), at));
            if let Some((wire, _)) = typed {
                seen.add(&(record.channel(), wire), 1);
            }
        }
    }

    let names = Names::load(research);
    let mut types: Vec<Row> = Vec::new();
    let mut slot = HashMap::new();
    for &((channel, wire), count) in seen.entries() {
        let at = *slot.entry(wire).or_insert_with(|| {
            let known = names.0.get(&wire).cloned().unwrap_or_default();
            types.push(Row {
                wire_type: wire,
                name: known.name,
                source: known.source,
                guid: known.guid,
                channels: Vec::new(),
                count: 0,
                kind: "unknown",
            });
            types.len() - 1
        });
        types[at].count += count;
        types[at].channels.push(channel);
    }
    for row in &mut types {
        // The kind follows the channel seen first, before the list is sorted.
        row.kind = classify(row.wire_type, row.channels[0], row.name.as_deref());
        row.channels.sort_unstable();
    }
    types.sort_by_key(|r| std::cmp::Reverse(r.count));
    let mut records_by_channel = channels.entries().to_vec();
    records_by_channel.sort_unstable();
    Inventory {
        session: match session {
            Session::Last => "last",
            Session::All => "all",
        },
        stats: Stats {
            datagrams_parsed: parsed,
            datagrams_unparsed: failed,
            records_by_channel: records_by_channel
                .into_iter()
                .map(|(channel, count)| (channel.to_string(), count))
                .collect(),
        },
        request_types: types
            .iter()
            .filter(|r| r.kind == "request")
            .map(|r| r.wire_type)
            .collect(),
        types,
    }
}

impl Inventory {
    pub(crate) fn print(&self) {
        let stats = &self.stats;
        println!(
            "session datagrams parsed {}, unparsed {}",
            stats.datagrams_parsed, stats.datagrams_unparsed
        );
        let by_channel: Vec<String> = stats
            .records_by_channel
            .iter()
            .map(|(channel, count)| format!("{channel}: {count}"))
            .collect();
        println!("records by channel: {{{}}}\n", by_channel.join(", "));
        println!(
            "{:>6} {:>7}  {:<10} {:<16} name",
            "wire", "count", "channels", "kind"
        );
        let mut kinds: Tally<&str> = Tally::default();
        for row in &self.types {
            kinds.add(&row.kind, 1);
            println!(
                "{:6} {:7}  {:<10} {:<16} {}",
                row.wire_type,
                row.count,
                super::list(&row.channels),
                row.kind,
                row.name.as_deref().unwrap_or("?")
            );
        }
        println!(
            "\n{} distinct client->server types ({} requests, {} notifications, {} unclassified)",
            self.types.len(),
            kinds.get(&"request"),
            kinds.get(&"notification"),
            kinds.get(&"unknown")
        );
        debug_assert_eq!(kinds.total(), self.types.len());
        let kinds: Vec<String> = kinds
            .entries()
            .iter()
            .map(|(kind, count)| format!("'{kind}': {count}"))
            .collect();
        println!("kinds: {{{}}}", kinds.join(", "));
    }
}

/// Names and classes verified by hand. A table regeneration that breaks one of
/// them would make the inventory plausible and wrong.
pub(crate) fn problems(research: &Path) -> Vec<String> {
    const ANCHORS: [(u64, &str); 7] = [
        (349, "PingMsg"),
        (
            1589,
            "ActionListComponentServerFacet_ReceiveInputFromClient",
        ),
        (19, "RegistrationRequestV3Msg"),
        (
            2556,
            "ContractsComponentServerFacet_LookupContractsByParticipant",
        ),
        (4248, "TimeComponentServerFacet_SyncToClient"),
        (
            2515,
            "PlayerSettingsComponentServerFacet_ReceiveSettingsFromClient",
        ),
        (
            7048,
            "GlobalStorageComponentClientFacet_ReceiveStorageSearchItems",
        ),
    ];
    let names = Names::load(research);
    let mut problems: Vec<String> = ANCHORS
        .iter()
        .filter(|(wire, want)| names.name(*wire) != Some(*want))
        .map(|(wire, want)| format!("{wire}: expected {want}, got {:?}", names.name(*wire)))
        .collect();
    let classes = [(2556, "request"), (7048, "notification"), (6745, "request")];
    for (wire, want) in classes {
        if classify(wire, 0, names.name(wire)) != want {
            problems.push(format!("{wire} must be a {want}"));
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wirelog::synthetic::{contained, line, typed};

    #[test]
    fn classifies_by_channel_id_and_name() {
        assert_eq!(classify(PING, 0, None), "transport");
        assert_eq!(classify(INPUT, 1, None), "input-stream");
        assert_eq!(classify(REGISTRATION_V3, 0, None), "v3-registration");
        assert_eq!(classify(2, 0, Some("AServerFacet_B")), "request");
        assert_eq!(classify(2, 0, Some("Msg")), "notification");
        assert_eq!(classify(62, 3, Some("Msg")), "transport");
        assert_eq!(classify(6745, 0, None), "unknown");
    }

    #[test]
    fn counts_the_last_session_and_the_unreadable() {
        let log = [
            line("1", &[(0, typed(5, b""))]),
            "listening-dtls".to_owned(),
            line(
                "2",
                &[
                    (0, contained(5, b"", 0)),
                    (1, typed(6, b"")),
                    (0, typed(6, b"")),
                ],
            ),
            r#"{"event": "app-data", "raw": "00"}"#.to_owned(),
        ]
        .join("\n");
        let found = scan(&log, Session::Last, Path::new("no-such-folder"));
        assert_eq!(
            (found.stats.datagrams_parsed, found.stats.datagrams_unparsed),
            (1, 1)
        );
        let rows: Vec<_> = found
            .types
            .iter()
            .map(|r| (r.wire_type, r.count, r.channels.clone()))
            .collect();
        assert_eq!(rows, [(6, 2, vec![0, 1]), (5, 1, vec![0])]);
        assert_eq!(
            scan(&log, Session::All, Path::new("x"))
                .stats
                .datagrams_parsed,
            2
        );
    }
}
