//! Reading a world log: each `app-data` line holds one datagram as hex. The
//! Rust server writes a text log instead, read by `server_log`.
//!
//! The framing, LZ4 and the prefix varint are `everfall-wire`'s. One limit
//! follows: a datagram with a damaged record is refused whole, and counted.

pub(crate) mod field_diff;
pub(crate) mod inbound;
pub(crate) mod segment_types;
pub(crate) mod server_log;
mod tally;

use std::fmt::Display;

use everfall_wire::{Envelope, MessageRecord, Reader, decode_records, decompress_block};
use serde::Deserialize;
use serde_json::Value;

use crate::error::{Error, Result, read};

/// The client's input stream, `ActionListComponentServerFacet_ReceiveInputFromClient`.
pub(crate) const INPUT_STREAM: u64 = 0x635;
/// Where `00 01` sits in a client record: after crc, length and a 16-byte id.
const MARKER: usize = 24;

/// The JSON object of one `app-data` line.
#[derive(Deserialize)]
#[expect(clippy::struct_field_names, reason = "`event` is the log's own key")]
pub(crate) struct Event {
    #[serde(default)]
    pub(crate) event: Option<String>,
    #[serde(default)]
    pub(crate) ts: Option<String>,
    #[serde(default)]
    pub(crate) raw: Option<String>,
    #[serde(default)]
    pub(crate) raw_full: Option<String>,
}

/// The event on a line: everything from its first `{`.
pub(crate) fn event(line: &str) -> Option<Event> {
    serde_json::from_str(&line[line.find('{')?..]).ok()
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    let digits: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let (pairs, odd) = digits.as_chunks::<2>();
    if !odd.is_empty() {
        return None;
    }
    pairs
        .iter()
        .map(|pair| {
            let high = char::from(pair[0]).to_digit(16)?;
            let low = char::from(pair[1]).to_digit(16)?;
            u8::try_from(high * 16 + low).ok()
        })
        .collect()
}

/// The records of one logged datagram, or `None` when it cannot be read.
pub(crate) fn records(hex: &str) -> Option<Vec<MessageRecord>> {
    let datagram = from_hex(hex)?;
    let (envelope, body) = Envelope::decode(&datagram).ok()?;
    if envelope.is_compressed() {
        decode_records(&decompress_block(body).ok()?).ok()
    } else {
        decode_records(body).ok()
    }
}

/// `00 01 <varint type>` at `at`: the type and where the body starts.
pub(crate) fn typed_at(payload: &[u8], at: usize) -> Option<(u64, usize)> {
    let rest = payload.get(at..)?.strip_prefix(&[0, 1])?;
    let mut reader = Reader::new(rest);
    let wire = reader.prefix_varint("type").ok()?;
    Some((wire, at + 2 + reader.position()))
}

/// The type and body of a channel-1 container. The marker is two bytes later
/// when the record opens with `ff ff` (7 of 60 records in one live session).
pub(crate) fn container(payload: &[u8]) -> Option<(u64, usize)> {
    [MARKER, MARKER + 2]
        .into_iter()
        .find(|&at| payload.get(at..at + 2) == Some(&[0, 1]))
        .and_then(|at| typed_at(payload, at))
}

/// The log as text, without the first `offset` bytes.
pub(crate) fn text(path: &std::path::Path, offset: usize) -> Result<String> {
    let bytes = read(path)?;
    Ok(String::from_utf8_lossy(bytes.get(offset..).unwrap_or_default()).into_owned())
}

/// A JSON file, or `Null` when it is missing or malformed: no names, no error.
pub(crate) fn optional_json(path: &std::path::Path) -> Value {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or(Value::Null)
}

/// The rows of `value[key]`.
pub(crate) fn rows<'a>(value: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    value
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

/// A labelled time window.
#[derive(Deserialize)]
pub(crate) struct Window {
    pub(crate) label: String,
    pub(crate) start: String,
    pub(crate) end: String,
}

impl Window {
    /// Both ends included. The stamps are UTC text in one format.
    pub(crate) fn holds(&self, ts: &str) -> bool {
        self.start.as_str() <= ts && ts <= self.end.as_str()
    }
}

/// A plan written by the segment driver.
#[derive(Deserialize)]
#[expect(clippy::struct_field_names, reason = "`plan` is the file's own key")]
pub(crate) struct Plan {
    pub(crate) segments: Vec<Window>,
    #[serde(default)]
    pub(crate) plan: Value,
    #[serde(default)]
    pub(crate) corpus_offset_at_start: Option<usize>,
}

impl Plan {
    pub(crate) fn load(path: &std::path::Path) -> Result<Self> {
        serde_json::from_slice(&read(path)?)
            .map_err(|e| Error::new(format!("{}: {e}", path.display())))
    }
}

/// `[a, b]`
pub(crate) fn list(items: impl IntoIterator<Item = impl Display>) -> String {
    let items: Vec<String> = items.into_iter().map(|i| i.to_string()).collect();
    format!("[{}]", items.join(", "))
}

#[cfg(test)]
pub(crate) mod synthetic {
    use everfall_wire::{Compression, Datagram, Envelope, MessageRecord, Writer};

    /// A client container: 24 bytes of head, the typed marker, the body.
    pub(crate) fn contained(wire: u64, body: &[u8], extra_head: usize) -> Vec<u8> {
        let mut out = vec![0_u8; super::MARKER + extra_head];
        out.extend(typed(wire, body));
        out
    }

    pub(crate) fn typed(wire: u64, body: &[u8]) -> Vec<u8> {
        let mut out = vec![0, 1];
        Writer::new(&mut out).prefix_varint(wire).expect("fits");
        out.extend_from_slice(body);
        out
    }

    /// One log line holding these `(channel, payload)` records.
    pub(crate) fn line(ts: &str, records: &[(u8, Vec<u8>)]) -> String {
        let records = records
            .iter()
            .map(|(channel, payload)| MessageRecord::new(*channel, payload.clone()))
            .collect();
        let envelope = Envelope::new(1, Compression::Plaintext);
        let bytes = Datagram::new(envelope, records).encode().expect("encodes");
        let hex = crate::bytes::hex(&bytes);
        format!("[rep] {{\"ts\": \"{ts}\", \"event\": \"app-data\", \"raw\": \"{hex}\"}}")
    }
}

#[cfg(test)]
mod tests {
    use super::synthetic::{contained, line, typed};
    use super::*;

    #[test]
    fn reads_records_and_both_container_forms() {
        let logged = line(
            "t",
            &[(1, contained(INPUT_STREAM, b"x", 0)), (0, typed(349, b""))],
        );
        let event = event(&logged).expect("json");
        let records = records(event.raw.as_deref().expect("raw")).expect("reads");
        assert_eq!(records.len(), 2);
        assert_eq!(
            container(records[0].payload()).map(|c| c.0),
            Some(INPUT_STREAM)
        );
        assert_eq!(container(&contained(7, b"", 2)).map(|c| c.0), Some(7));
        assert_eq!(container(records[1].payload()), None);
        assert_eq!(typed_at(records[1].payload(), 0).map(|c| c.0), Some(349));
    }

    #[test]
    fn damaged_input_is_nothing_not_a_panic() {
        for hex in ["", "8", "80", "zz", "80010001ff", "81010001f0"] {
            assert!(records(hex).is_none(), "{hex}");
        }
        assert_eq!(typed_at(&[0, 1, 0xF0], 0), None);
        assert_eq!(typed_at(&[0], 40), None);
    }
}
