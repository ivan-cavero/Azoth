//! `everfall-re export-wire-fixtures`: real datagrams, channel-1
//! containers and state bundles from a structured world log and the committed
//! replay dump.
//!
//! The output is self-contained: the source field is only the log's basename,
//! never a machine path.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::args::Args;
use crate::commands::Outcome;
use crate::error::Result;
use crate::export::corpus::{decode_input, each_line_lossy, load_blocks, split_records, unhex};
use crate::export::publish;
use crate::wirelog;

const TRACKED: &str = "research/fixtures/wire/wire-fixtures.json";
const CORPUS: &str = "research/fixtures/replay/messages-redacted.txt";
const STATE_BUNDLE_MARKER: &[u8] = &[0x00, 0x01, 0x08];

/// One exported datagram with its record framing.
#[derive(Debug, Serialize)]
struct WireFixtures {
    #[serde(rename = "$comment")]
    comment: &'static str,
    build_sha256: &'static str,
    source: String,
    datagrams: Vec<DatagramEntry>,
    channel1: Vec<Channel1Entry>,
    state_bundles: Vec<StateBundleEntry>,
}

#[derive(Debug, Serialize)]
struct DatagramEntry {
    raw: String,
    shape: String,
    records: Vec<RecordEntry>,
}

#[derive(Debug, Serialize)]
struct RecordEntry {
    channel: u8,
    payload: String,
}

#[derive(Debug, Serialize)]
struct Channel1Entry {
    payload: String,
    yaw: f64,
    pitch: f64,
    x: f64,
    y: f64,
    marker_offset: usize,
    body_length: usize,
}

#[derive(Debug, Serialize)]
struct StateBundleEntry {
    body: String,
    length: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<String>,
}

struct Options {
    log: PathBuf,
    corpus: PathBuf,
    limit: usize,
    state_limit: usize,
    state_max_bytes: usize,
}

fn count(args: &Args, flag: &str, default: usize) -> Result<usize> {
    match args.value(flag) {
        None => Ok(default),
        Some(text) => {
            crate::args::number(text).map(|value| usize::try_from(value).unwrap_or(usize::MAX))
        }
    }
}

fn options(args: &Args, repository: &Path) -> Result<Options> {
    let default_log = repository.join(CORPUS);
    let log = match args.words() {
        [] => default_log,
        [one] => PathBuf::from(one),
        _ => return Err(crate::export::error("give at most one world log")),
    };
    Ok(Options {
        log,
        corpus: args
            .path("--corpus")
            .unwrap_or_else(|| repository.join(CORPUS)),
        limit: count(args, "--limit", 400)?,
        state_limit: count(args, "--state-limit", 200)?,
        state_max_bytes: count(args, "--state-max-bytes", 9000)?,
    })
}

fn scan_client_log(
    options: &Options,
    datagrams: &mut Vec<DatagramEntry>,
    channel1: &mut Vec<Channel1Entry>,
) -> Result<()> {
    let mut seen_shapes: HashSet<String> = HashSet::new();
    each_line_lossy(&options.log, |line| {
        let Some(event) = wirelog::event(line) else {
            return true;
        };
        if event.event.as_deref() != Some("app-data") {
            return true;
        }
        let Some(raw) = event.raw.as_deref().filter(|text| !text.is_empty()) else {
            return true;
        };
        if datagrams.len() >= options.limit {
            return true;
        }
        let Some(datagram) = unhex(raw) else {
            return true;
        };
        let records = split_records(&datagram);
        if records.is_empty() {
            return true;
        }
        let shape = records
            .iter()
            .map(|(channel, payload)| format!("{channel}:{}", payload.len()))
            .collect::<Vec<_>>()
            .join("|");
        if !seen_shapes.insert(shape.clone()) {
            return true;
        }
        datagrams.push(DatagramEntry {
            raw: crate::bytes::hex(&datagram),
            shape,
            records: records
                .iter()
                .map(|(channel, payload)| RecordEntry {
                    channel: *channel,
                    payload: crate::bytes::hex(payload),
                })
                .collect(),
        });
        for (channel, payload) in &records {
            if *channel != 1 || channel1.len() >= options.limit {
                continue;
            }
            if let Some(fields) = decode_input(payload) {
                channel1.push(Channel1Entry {
                    payload: crate::bytes::hex(payload),
                    yaw: fields.yaw,
                    pitch: fields.pitch,
                    x: fields.x,
                    y: fields.y,
                    marker_offset: fields.marker_offset,
                    body_length: fields.body_length,
                });
            }
        }
        true
    })
}

fn scan_log_bundles(options: &Options, bundles: &mut Vec<StateBundleEntry>) -> Result<()> {
    each_line_lossy(&options.log, |line| {
        if bundles.len() >= options.state_limit {
            return false;
        }
        let Some(event) = wirelog::event(line) else {
            return true;
        };
        if event.event.as_deref() != Some("app-data") {
            return true;
        }
        let Some(raw) = event.raw.as_deref().filter(|text| !text.is_empty()) else {
            return true;
        };
        let Some(datagram) = unhex(raw) else {
            return true;
        };
        for (channel, payload) in split_records(&datagram) {
            if channel != 0 {
                continue;
            }
            let Some(pos) = payload
                .windows(STATE_BUNDLE_MARKER.len())
                .position(|window| window == STATE_BUNDLE_MARKER)
            else {
                continue;
            };
            let candidate = &payload[pos..];
            bundles.push(StateBundleEntry {
                body: crate::bytes::hex(candidate),
                length: candidate.len(),
                source: None,
            });
            if bundles.len() >= options.state_limit {
                break;
            }
        }
        true
    })
}

fn scan_corpus_bundles(
    options: &Options,
    bundles: &mut Vec<StateBundleEntry>,
    skipped_large: &mut Vec<usize>,
) -> Result<()> {
    if !options.corpus.is_file() {
        eprintln!(
            "warning: corpus not found at {}; no state bundles",
            options.corpus.display()
        );
        return Ok(());
    }
    let blocks = load_blocks(&options.corpus)?;
    for (name, data) in blocks {
        if bundles.len() >= options.state_limit {
            break;
        }
        if !name.contains("T0x8_R") || data.is_empty() {
            continue;
        }
        let Some(pos) = data
            .windows(STATE_BUNDLE_MARKER.len())
            .position(|window| window == STATE_BUNDLE_MARKER)
        else {
            continue;
        };
        let candidate = &data[pos..];
        if candidate.len() > options.state_max_bytes {
            skipped_large.push(candidate.len());
            continue;
        }
        bundles.push(StateBundleEntry {
            body: crate::bytes::hex(candidate),
            length: candidate.len(),
            source: Some(name),
        });
    }
    Ok(())
}

/// `everfall-re export-wire-fixtures [LOG] [--corpus PATH] [--out PATH] [--limit N] [--state-limit N] [--state-max-bytes N] [--check]`
pub(crate) fn run(args: &Args) -> Result<Outcome> {
    let repository = crate::paths::repository()?;
    let options = options(args, &repository)?;
    let mut datagrams = Vec::new();
    let mut channel1 = Vec::new();
    let mut bundles = Vec::new();
    let mut skipped_large = Vec::new();
    scan_client_log(&options, &mut datagrams, &mut channel1)?;
    scan_log_bundles(&options, &mut bundles)?;
    scan_corpus_bundles(&options, &mut bundles, &mut skipped_large)?;
    let source = options
        .log
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    let out = WireFixtures {
        comment: "Wire fixtures exported from a live 1.460 session. Every entry is a real byte sequence the client sent or accepted; the parity harness requires the Python and Rust implementations to agree on all of them.",
        build_sha256: "30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033",
        source,
        datagrams,
        channel1,
        state_bundles: bundles,
    };
    let size = crate::json::render(&out, 1)?.len();
    let mut summary = vec![
        format!("  datagrams:      {}", out.datagrams.len()),
        format!("  channel-1:      {}", out.channel1.len()),
        format!("  state bundles:  {}", out.state_bundles.len()),
    ];
    if !skipped_large.is_empty() {
        let min = skipped_large.iter().min().copied().unwrap_or(0);
        let max = skipped_large.iter().max().copied().unwrap_or(0);
        summary.push(format!(
            "  skipped large:  {} ({min}..{max} B)",
            skipped_large.len()
        ));
    }
    summary.push(format!("  size:           {} KiB", size / 1024));
    publish(args, TRACKED, &out, 1, &summary, "export-wire-fixtures")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "everfall-re-wire-fixtures-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        path
    }

    #[test]
    fn a_synthetic_log_yields_datagrams_and_channel1() {
        let dir = temp_dir("log");
        let log = dir.join("world.log");
        let marker = crate::export::corpus::typed_marker(0x635).expect("marker");
        let mut body = vec![0u8; 16];
        body.extend_from_slice(&[0x3d, 0x4c, 0xcc, 0xcd]);
        for value in [1.0_f32, -2.0, 100.0, 200.0, 0.0, 0.0] {
            body.extend_from_slice(&value.to_be_bytes());
        }
        let mut payload = vec![0u8; 8];
        let frame_len = 16 + marker.len() + body.len();
        payload[4..8].copy_from_slice(&(frame_len as u32).to_be_bytes());
        payload.extend_from_slice(&[7_u8; 16]);
        payload.extend_from_slice(&marker);
        payload.extend_from_slice(&body);
        let crc = crc32(&payload[8..]);
        payload[0..4].copy_from_slice(&crc.to_be_bytes());
        assert_eq!(payload.len(), 8 + frame_len);
        let raw = {
            let record = everfall_wire::MessageRecord::new(1, payload.clone());
            let datagram = everfall_wire::Datagram::new(
                everfall_wire::Envelope::new(2, everfall_wire::Compression::Plaintext),
                vec![record],
            )
            .encode()
            .expect("datagram");
            crate::bytes::hex(&datagram)
        };
        fs::write(
            &log,
            format!("{{\"ts\":\"t\",\"event\":\"app-data\",\"raw\":\"{raw}\"}}\n"),
        )
        .expect("write log");
        let options = Options {
            log,
            corpus: dir.join("missing-corpus.txt"),
            limit: 10,
            state_limit: 10,
            state_max_bytes: 9000,
        };
        let (mut datagrams, mut channel1, mut bundles) = (Vec::new(), Vec::new(), Vec::new());
        scan_client_log(&options, &mut datagrams, &mut channel1).expect("scan log");
        scan_log_bundles(&options, &mut bundles).expect("scan bundles");
        assert_eq!(datagrams.len(), 1);
        assert_eq!(
            datagrams[0].shape,
            format!("1:{}", 8 + 16 + marker.len() + body.len())
        );
        assert_eq!(channel1.len(), 1);
        assert_eq!(channel1[0].x, 100.0);
        assert_eq!(channel1[0].y, 200.0);
        assert_eq!(channel1[0].body_length, body.len());
        let mut skipped = Vec::new();
        scan_corpus_bundles(&options, &mut bundles, &mut skipped).expect("corpus");
        assert!(skipped.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corpus_bundles_honour_the_size_cut() {
        let dir = temp_dir("corpus");
        let corpus = dir.join("corpus.txt");
        let data = b"\x00\x01\x08\x02\x03".to_vec();
        fs::write(
            &corpus,
            "file: 0x1_T0x8_R.bin\nraw:\n00000000  00 01 08 02 03  |.....|\n",
        )
        .expect("write corpus");
        let options = Options {
            log: dir.join("missing.log"),
            corpus,
            limit: 10,
            state_limit: 10,
            state_max_bytes: 4,
        };
        let mut bundles = Vec::new();
        let mut skipped = Vec::new();
        scan_corpus_bundles(&options, &mut bundles, &mut skipped).expect("corpus");
        assert!(bundles.is_empty());
        assert_eq!(skipped, vec![data.len()]);
        let _ = fs::remove_dir_all(&dir);
    }

    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFF_u32;
        for &byte in bytes {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = if crc & 1 == 0 {
                    crc >> 1
                } else {
                    (crc >> 1) ^ 0xEDB8_8320
                };
            }
        }
        !crc
    }

    fn fixture_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../research/fixtures/wire/wire-fixtures.json")
    }

    fn decode_bundle_frame(body: &[u8]) -> Option<(u64, &[u8])> {
        use everfall_wire::Reader;
        let mut reader = Reader::new(body);
        if reader.take("marker", 2).ok()? != [0, 1] {
            return None;
        }
        if reader.prefix_varint("type").ok()? != 8 {
            return None;
        }
        if reader.u8("prologue_head").ok()? != 1 {
            return None;
        }
        let sequence = reader.prefix_varint("sequence").ok()?;
        if reader.take("tail", 6).ok()? != [1, 1, 1, 1, 0, 0] {
            return None;
        }
        let length = usize::try_from(reader.prefix_varint("length").ok()?).ok()?;
        let payload = reader.take("payload", length).ok()?;
        if !reader.is_empty() {
            return None;
        }
        Some((sequence, payload))
    }

    fn encode_bundle_frame(sequence: u64, payload: &[u8]) -> Vec<u8> {
        use everfall_wire::Writer;
        let mut out = vec![0, 1];
        let mut writer = Writer::new(&mut out);
        writer.prefix_varint(8).expect("type");
        writer.u8(1);
        writer.prefix_varint(sequence).expect("sequence");
        writer.raw(&[1, 1, 1, 1, 0, 0]);
        writer
            .prefix_varint(payload.len() as u64)
            .expect("payload length");
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn committed_wire_fixtures_decode_and_bundle_round_trips() {
        use everfall_wire::{Envelope, Reader, decode_records, decompress_block};
        let text = fs::read_to_string(fixture_path()).expect("read committed fixture");
        let data: serde_json::Value = serde_json::from_str(&text).expect("parse fixture");
        let datagrams = data["datagrams"].as_array().expect("datagrams array");
        let channel1 = data["channel1"].as_array().expect("channel1 array");
        let bundles = data["state_bundles"]
            .as_array()
            .expect("state_bundles array");
        assert!(!datagrams.is_empty(), "no datagrams in fixture");
        assert!(!channel1.is_empty(), "no channel-1 containers in fixture");
        assert!(!bundles.is_empty(), "no state bundles in fixture");

        for entry in datagrams.iter().take(25) {
            let raw = unhex(entry["raw"].as_str().expect("raw hex")).expect("raw bytes");
            let (envelope, body) = Envelope::decode(&raw).expect("envelope");
            let body = if envelope.is_compressed() {
                decompress_block(body).expect("lz4 block")
            } else {
                body.to_vec()
            };
            let records = decode_records(&body).expect("records decode");
            let expected = entry["records"].as_array().expect("record list").len();
            assert_eq!(
                records.len(),
                expected,
                "shape {} record count",
                entry["shape"].as_str().unwrap_or("?")
            );
        }

        let mut decoded = 0;
        for entry in channel1.iter().take(25) {
            let payload = unhex(entry["payload"].as_str().expect("payload hex")).expect("bytes");
            let input = everfall_wire::parse_action_list_input(&payload)
                .expect("channel-1 container decodes");
            assert_eq!(input.target.len(), 16, "actor id is not 16 bytes");
            assert_eq!(
                input.body.len(),
                entry["body_length"].as_u64().expect("body_length") as usize
            );
            if input.movement.is_some() {
                decoded += 1;
            }
        }
        assert!(decoded > 0, "no channel-1 entry carried a readable claim");

        for entry in bundles.iter().take(25) {
            let body = unhex(entry["body"].as_str().expect("body hex")).expect("bytes");
            let (sequence, payload) = decode_bundle_frame(&body).expect("state bundle decodes");
            assert!(u32::try_from(sequence).is_ok(), "replication sequence");
            let mut reader = Reader::new(payload);
            reader
                .prefix_varint("first_header_varint")
                .expect("first varint");
            reader
                .prefix_varint("second_header_varint")
                .expect("second varint");
        }

        let mut checked = 0;
        for entry in bundles {
            let body = unhex(entry["body"].as_str().expect("body hex")).expect("bytes");
            let Some((sequence, payload)) = decode_bundle_frame(&body) else {
                continue;
            };
            assert_eq!(encode_bundle_frame(sequence, payload), body);
            checked += 1;
            if checked >= 5 {
                break;
            }
        }
        assert!(checked > 0, "no bundle round-tripped");
    }
}
