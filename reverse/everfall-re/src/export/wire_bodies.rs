//! `everfall-re export-wire-bodies`: one real body per target wire layout.
//!
//! Bodies come from the committed replay hexdump (server->client records) and
//! from local structured logs (client records, both 0 and 24 marker offsets).
//! A target with no source stays absent: it is typed but unverified, never a
//! fabricated fixture.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use serde::Serialize;

use crate::args::Args;
use crate::commands::Outcome;
use crate::error::{Error, Result};
use crate::export::corpus::{
    Block, decode_varint, each_line_lossy, load_blocks, marker_hexes, split_records, typed_marker,
    unhex,
};
use crate::export::publish;
use crate::wirelog;

/// The layouts this exporter knows how to name, in the order the Python tool
/// declared them.
pub(crate) const TARGETS: &[(u64, &str)] = &[
    (0x3, "RegistrationResponseMsg"),
    (0x15d, "PingMsg"),
    (0x40a, "CalendarConnectedMsg"),
    (0x1be, "CoatlicueTimingConfigurationConnectedMsg"),
    (0x663, "LevelInfoChangedMsg"),
    (0x65c, "PlayerManagerSelfIdentificationMsg"),
    (
        0xca4,
        "EventNotificationComponentClientFacet_SyncNotifications",
    ),
    (0xa4, "ClientAddEntryMsg"),
    (0x14f, "TimeSynchMsg"),
    (0x18a6, "GridTrackingComponentClientFacet_UpdatePhasing"),
    (
        0x8e6,
        "ContractsComponentClientFacet_OnLookupContractsByParticipant",
    ),
    (0x1096, "TimeComponentClientFacet_SyncTimeChange"),
    (0x1097, "TimeComponentClientFacet_SyncDayPhase"),
    (0x8, "ReplicatedStateBundle (spawn record)"),
    (
        0x5de,
        "AttributeComponentServerFacet_RequestSpendAttributePoints",
    ),
    (0xf37, "PaperdollComponentServerFacet_ServerEquipItem"),
    (
        0x9d3,
        "PlayerSettingsComponentServerFacet_ReceiveSettingsFromClient",
    ),
    (
        0x5b2,
        "ObjectivesComponentServerFacet_UpdateTrackedObjectives",
    ),
    (
        0xa95,
        "ObjectivesComponentServerFacet_SetObjectiveAutoPinning",
    ),
    (
        0x9fc,
        "ContractsComponentServerFacet_LookupContractsByParticipant",
    ),
    (
        0x183,
        "GlobalStorageComponentServerFacet_SetReplicateStorage",
    ),
    (0x1098, "TimeComponentServerFacet_SyncToClient"),
    (0xa39, "ObjectivesComponentServerFacet_NotifyOpenUiScreen"),
    (
        0x8f9,
        "TerritoryDetectorComponentServerFacet_AttemptTerritoryUnlock",
    ),
];

const DATA_CHANNELS: [u8; 3] = [0, 1, 2];
const MAX_BODIES_PER_WIRE: usize = 8;
const TRACKED: &str = "research/fixtures/wire/wire-bodies.json";
const COMMENT: &str = "One real message BODY per target layout, extracted by everfall-re export-wire-bodies from the committed corpus and a local structured log. Every body is reproducible by re-running the tool; nothing here is hand-pasted. A target with no source is absent and is a 'typed but unverified' layout.";

/// One extracted body record in `wire-bodies.json`.
#[derive(Debug, Serialize)]
struct WireBodies {
    #[serde(rename = "$comment")]
    comment: &'static str,
    build_sha256: &'static str,
    records: Vec<BodyRecord>,
}

#[derive(Debug, Serialize)]
struct BodyRecord {
    wire_id: u64,
    name: &'static str,
    channel: Option<u8>,
    marker_offset: usize,
    header_len: usize,
    payload_len: usize,
    body: String,
    source: String,
}

fn name_of(wire: u64) -> &'static str {
    TARGETS
        .iter()
        .find(|(id, _)| *id == wire)
        .map_or("", |(_, name)| *name)
}

fn from_corpus(blocks: &[Block], wire: u64) -> Result<Option<BodyRecord>> {
    let marker = typed_marker(wire)?;
    let suffix_a = format!("_T0x{wire:X}_R.bin");
    let suffix_b = format!("_T0x{wire:x}_R.bin");
    let mut best: Option<(String, usize, &[u8])> = None;
    for (name, data) in blocks {
        if !name.contains(&suffix_a) && !name.contains(&suffix_b) {
            continue;
        }
        let Some(pos) = data
            .windows(marker.len())
            .position(|window| window == marker.as_slice())
        else {
            continue;
        };
        let better = match &best {
            None => true,
            Some((best_name, best_pos, _)) => {
                pos < *best_pos || (pos == *best_pos && name < best_name)
            }
        };
        if better {
            best = Some((name.clone(), pos, data.as_slice()));
        }
    }
    let Some((name, pos, data)) = best else {
        return Ok(None);
    };
    let (_, end) = decode_varint(data, pos + 2)
        .ok_or_else(|| Error::new(format!("{name}: truncated type varint at {pos}")))?;
    Ok(Some(BodyRecord {
        wire_id: wire,
        name: name_of(wire),
        channel: None,
        marker_offset: pos,
        header_len: end - pos,
        payload_len: data.len() - pos,
        body: crate::bytes::hex(&data[end..]),
        source: format!("corpus:{name}"),
    }))
}

fn scan_logs(logs: &[PathBuf]) -> Result<HashMap<u64, Vec<BodyRecord>>> {
    let markers = marker_hexes(TARGETS)?;
    let mut out: HashMap<u64, Vec<BodyRecord>> = HashMap::new();
    let mut seen: HashMap<u64, HashSet<String>> = HashMap::new();
    for path in logs {
        if !path.is_file() {
            continue;
        }
        let file_name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        each_line_lossy(path, |line| {
            if !markers.iter().any(|(_, hex, _)| line.contains(hex)) {
                return true;
            }
            let Some(event) = wirelog::event(line) else {
                return true;
            };
            if event.event.as_deref() != Some("app-data") {
                return true;
            }
            let Some(raw_hex) = event.raw.as_deref().filter(|text| !text.is_empty()) else {
                return true;
            };
            let candidates: Vec<&(u64, String, Vec<u8>)> = markers
                .iter()
                .filter(|(_, hex, _)| raw_hex.contains(hex))
                .collect();
            if candidates.is_empty() {
                return true;
            }
            let Some(raw) = unhex(raw_hex) else {
                return true;
            };
            let records = split_records(&raw);
            let ts = event.ts.as_deref().unwrap_or("?");
            for (channel, payload) in &records {
                if !DATA_CHANNELS.contains(channel) {
                    continue;
                }
                for offset in [0_usize, 24] {
                    for &(wire, _, marker) in &candidates {
                        let end = offset + marker.len();
                        if payload.get(offset..end) != Some(marker.as_slice()) {
                            continue;
                        }
                        let Some((_, body_start)) = decode_varint(payload, offset + 2) else {
                            continue;
                        };
                        let Some(body) = payload.get(body_start..) else {
                            continue;
                        };
                        let key = crate::bytes::hex(body);
                        let wire_seen = seen.entry(*wire).or_default();
                        if !wire_seen.insert(key.clone()) {
                            continue;
                        }
                        let bucket = out.entry(*wire).or_default();
                        if bucket.len() >= MAX_BODIES_PER_WIRE {
                            continue;
                        }
                        bucket.push(BodyRecord {
                            wire_id: *wire,
                            name: name_of(*wire),
                            channel: Some(*channel),
                            marker_offset: offset,
                            header_len: body_start - offset,
                            payload_len: payload.len(),
                            body: key,
                            source: format!("log:{file_name}@{ts}"),
                        });
                    }
                }
            }
            true
        })?;
    }
    Ok(out)
}

fn default_logs() -> Result<Vec<PathBuf>> {
    let repository = crate::paths::repository()?;
    let tmp = [
        repository.join(".azoth/logs/world.log"),
        repository.join("services/world/rep_traffic.jsonl"),
    ];
    Ok(tmp.to_vec())
}

/// `everfall-re export-wire-bodies [--corpus PATH] [--log PATH]... [--out PATH] [--check]`
pub(crate) fn run(args: &Args) -> Result<Outcome> {
    let repository = crate::paths::repository()?;
    let corpus = args
        .path("--corpus")
        .unwrap_or_else(|| repository.join("research/fixtures/replay/messages-redacted.txt"));
    let logs = match args.all_values("--log") {
        values if values.is_empty() => default_logs()?,
        values => values.into_iter().map(PathBuf::from).collect(),
    };
    let blocks = if corpus.is_file() {
        load_blocks(&corpus)?
    } else {
        Vec::new()
    };
    let mut logged = scan_logs(&logs)?;
    let mut records = Vec::new();
    let mut report = Vec::new();
    let mut wires: Vec<u64> = TARGETS.iter().map(|(wire, _)| *wire).collect();
    wires.sort_unstable();
    for wire in wires {
        let name = name_of(wire);
        if let Some(record) = from_corpus(&blocks, wire)? {
            report.push(format!("  0x{wire:x} {name}: {}", record.source));
            records.push(record);
        }
        let log_bodies = logged.remove(&wire).unwrap_or_default();
        if let Some(first) = log_bodies.first() {
            let rest = log_bodies.len() - 1;
            report.push(format!("  0x{wire:x} {name}: {} (+{rest})", first.source));
        } else if records.iter().all(|record| record.wire_id != wire) {
            report.push(format!("  0x{wire:x} {name}: NOT FOUND"));
        }
        records.extend(log_bodies);
    }
    let out = WireBodies {
        comment: COMMENT,
        build_sha256: "30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033",
        records,
    };
    let count = out.records.len();
    let mut summary = vec![
        format!("  records: {count}"),
        "per-layout source:".to_owned(),
    ];
    summary.extend(report);
    publish(args, TRACKED, &out, 1, &summary, "export-wire-bodies")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "everfall-re-wire-bodies-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        path
    }

    fn encode_datagram(channel: u8, payload: Vec<u8>) -> String {
        let record = everfall_wire::MessageRecord::new(channel, payload);
        let datagram = everfall_wire::Datagram::new(
            everfall_wire::Envelope::new(1, everfall_wire::Compression::Plaintext),
            vec![record],
        )
        .encode()
        .expect("encode datagram");
        crate::bytes::hex(&datagram)
    }

    #[test]
    fn corpus_body_is_extracted_at_the_earliest_marker() {
        let mut body = vec![0x00, 0x01, 0x08, 0xaa, 0xbb];
        body.extend_from_slice(&[0x00, 0x01, 0x08]); // coincidental later marker
        let blocks = vec![
            ("0x1_T0x3_R.bin".to_owned(), b"\x00\x01\x03hello".to_vec()),
            ("0x2_T0x8_R.bin".to_owned(), body),
        ];
        let record = from_corpus(&blocks, 0x8)
            .expect("extract")
            .expect("present");
        assert_eq!(record.marker_offset, 0);
        assert_eq!(record.header_len, 3);
        assert_eq!(record.body, "aabb000108");
    }

    #[test]
    fn log_scan_keeps_bodies_at_both_offsets_and_deduplicates() {
        let dir = temp_dir("log");
        let log = dir.join("world.log");
        let marker = typed_marker(0x15d).expect("marker");
        let mut payload = vec![0u8; 24];
        payload.extend_from_slice(&marker);
        payload.extend_from_slice(&[1, 2, 3, 4]);
        let raw = encode_datagram(0, payload.clone());
        let line =
            format!("[rep] {{\"ts\": \"t1\", \"event\": \"app-data\", \"raw\": \"{raw}\"}}\n");
        fs::write(&log, line).expect("write log");
        let found = scan_logs(std::slice::from_ref(&log)).expect("scan");
        let bodies = found.get(&0x15d).expect("wire present");
        assert_eq!(bodies.len(), 1);
        assert_eq!(bodies[0].body, "01020304");
        assert_eq!(bodies[0].channel, Some(0));
        assert_eq!(bodies[0].marker_offset, 24);
        assert_eq!(bodies[0].source, "log:world.log@t1");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_source_is_absent_not_invented() {
        let dir = temp_dir("empty");
        let corpus = dir.join("empty.txt");
        fs::write(&corpus, "file: nothing.bin\nraw:\n").expect("write corpus");
        let blocks = load_blocks(&corpus).expect("blocks");
        assert!(from_corpus(&blocks, 0x5de).expect("none").is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
