//! `everfall-re export-spawn-fragments`: derive the 48 spawn-fragment
//! extents from the committed capture and the measured live boundaries in
//! `research/derived/spawn-fragments.json`.
//!
//! The boundaries are measured live (a fragment has no length field). Each
//! header is re-decoded from the wire-bodies 0x8 body and its payload length
//! is `next_off - off - header_size`. The local player's UUID span and the
//! actor id span are checked and named here.

use serde::{Deserialize, Serialize};

use crate::args::Args;
use crate::commands::Outcome;
use crate::error::{Error, Result, read};
use crate::export::corpus::{decode_varint, encode_varint, unhex};
use crate::export::{publish, target};

const TRACKED: &str = "research/derived/spawn-fragments.json";
const BODIES: &str = "research/fixtures/wire/wire-bodies.json";
const RECORD_PAYLOAD_BYTES: usize = 46_393;
const RECORD_HEADER_BYTES: usize = 2;
const BUNDLE_PROLOGUE_BYTES: usize = 11;
const SPAWN_WIRE: u64 = 8;
const LOCAL_PLAYER_UUID: (usize, usize, usize, &str) = (17, 33, 16, "0a4d69786564204e757473");
const ACTOR_ID: (usize, usize, usize, usize, &str, &str) = (
    23,
    22,
    16,
    18,
    "00000002",
    "1a954abc4b3185bfbe37c3d8592618e0",
);

const COMMENT: &str = "The 48 fragments of the spawn record (state bundle type 0x8, record id 1, 46,393 payload bytes), named. Boundaries measured live 2026-10-18 and stored in .azoth/captures/probes/frag-spawn.jsonl (25 byte-identical copies); the capture is gitignored, so this file is the committed record of it. Each fragment's header_size and payload_length are derived by everfall-re export-spawn-fragments from off_in_payload and the prefix varints, verified against wire-bodies.json wire 0x8 (corpus:0x2a_T0x8_R.bin). local_player_uuid and actor_id name the two 16-byte write spans. A fragment's second varint is a type-table index, which is why the wire-type naming tool resolves it. Regenerate with `everfall-re export-spawn-fragments`, or see research/findings/2026-10-26-spawn-fragments-named.md.";

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct SpawnFile {
    #[serde(rename = "$comment")]
    pub(crate) comment: String,
    pub(crate) build_sha256: String,
    pub(crate) record: SpawnRecord,
    pub(crate) distinct_type_indices: u64,
    pub(crate) named: u64,
    pub(crate) ambiguous: Vec<u64>,
    pub(crate) fragments: Vec<SpawnFragment>,
    pub(crate) extents: SpawnExtents,
    pub(crate) local_player_uuid: SpawnSpan,
    pub(crate) actor_id: SpawnActor,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct SpawnRecord {
    #[serde(rename = "type")]
    pub(crate) kind: u64,
    pub(crate) record_id: u64,
    pub(crate) fragment_count: u64,
    pub(crate) payload_bytes: u64,
    pub(crate) record_header_bytes: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct SpawnFragment {
    pub(crate) n: u64,
    pub(crate) key: u64,
    pub(crate) type_index: u64,
    pub(crate) type_guid: String,
    pub(crate) name: String,
    pub(crate) name_candidates: Vec<String>,
    pub(crate) name_ambiguous: bool,
    pub(crate) off_in_payload: usize,
    pub(crate) header_size: usize,
    pub(crate) payload_length: usize,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct SpawnExtents {
    pub(crate) basis: String,
    pub(crate) bundle_prologue_bytes: usize,
    pub(crate) record_header_bytes: usize,
    pub(crate) record_header_hex: String,
    pub(crate) fragment_header_bytes: usize,
    pub(crate) fragment_payload_bytes: usize,
    pub(crate) fragment_bytes: usize,
    pub(crate) record_payload_bytes: usize,
    pub(crate) wire_body_bytes: usize,
    pub(crate) verified: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct FollowedBy {
    pub(crate) prefix_len: u64,
    pub(crate) name: String,
    pub(crate) hex: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct SpawnSpan {
    pub(crate) fragment: u64,
    pub(crate) key: u64,
    pub(crate) type_index: u64,
    pub(crate) type_name: String,
    pub(crate) payload_offset: usize,
    pub(crate) length: usize,
    #[serde(rename = "type")]
    pub(crate) kind: String,
    pub(crate) record_payload_offset: usize,
    pub(crate) record_payload_end: usize,
    pub(crate) record_payload_last_byte: usize,
    pub(crate) wire_body_offset: usize,
    pub(crate) wire_body_end: usize,
    pub(crate) wire_body_last_byte: usize,
    pub(crate) followed_by: FollowedBy,
    pub(crate) note: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct SpawnActor {
    pub(crate) fragment: u64,
    pub(crate) key: u64,
    pub(crate) type_index: u64,
    pub(crate) type_name: String,
    pub(crate) payload_offset: usize,
    pub(crate) length: usize,
    #[serde(rename = "type")]
    pub(crate) kind: String,
    pub(crate) record_payload_offset: usize,
    pub(crate) record_payload_end: usize,
    pub(crate) record_payload_last_byte: usize,
    pub(crate) wire_body_offset: usize,
    pub(crate) wire_body_end: usize,
    pub(crate) wire_body_last_byte: usize,
    pub(crate) anchor_offset_in_fragment_payload: usize,
    pub(crate) anchor_hex: String,
    pub(crate) measured_hex: String,
    pub(crate) note: String,
}

#[derive(Deserialize)]
struct BodiesFixture {
    records: Vec<BodyEntry>,
}

#[derive(Deserialize)]
struct BodyEntry {
    wire_id: u64,
    source: String,
    body: String,
}

/// Read the one wire 0x8 corpus body from `wire-bodies.json`.
pub(crate) fn read_spawn_body(bodies: &[u8]) -> Result<Vec<u8>> {
    let fixture: BodiesFixture = serde_json::from_slice(bodies)?;
    let mut records = fixture
        .records
        .into_iter()
        .filter(|record| record.wire_id == SPAWN_WIRE);
    let Some(record) = records.next() else {
        return Err(Error::new("expected one wire 0x8 body, found 0"));
    };
    if records.next().is_some() {
        return Err(Error::new(
            "expected one wire 0x8 body, found more than one",
        ));
    }
    if record.source != "corpus:0x2a_T0x8_R.bin" {
        return Err(Error::new(format!(
            "unexpected wire 0x8 source: {}",
            record.source
        )));
    }
    let body = unhex(&record.body).ok_or_else(|| Error::new("wire 0x8 body is not valid hex"))?;
    if body.len() != RECORD_PAYLOAD_BYTES + BUNDLE_PROLOGUE_BYTES {
        return Err(Error::new(format!(
            "wire 0x8 body is {} bytes, expected 46404",
            body.len()
        )));
    }
    let payload = &body[BUNDLE_PROLOGUE_BYTES..];
    if payload.len() != RECORD_PAYLOAD_BYTES || payload[..2] != [1, 48] {
        return Err(Error::new("wire 0x8 record payload head is not [01][30]"));
    }
    Ok(body)
}

#[derive(Debug)]
struct UpdateSummary {
    header_sum: usize,
    payload_sum: usize,
    uuid_record: usize,
    uuid_off: usize,
    actor_record: usize,
    actor_off: usize,
    anchor_hex: String,
}

/// Update the 48 fragment extents and the two write spans in place.
fn update(data: &mut SpawnFile, body: &[u8]) -> Result<UpdateSummary> {
    let payload = body
        .get(BUNDLE_PROLOGUE_BYTES..)
        .ok_or_else(|| Error::new("wire 0x8 body is shorter than the bundle prologue"))?;
    if data.fragments.len() != 48 {
        return Err(Error::new(format!(
            "expected 48 fragments, found {}",
            data.fragments.len()
        )));
    }
    let (header_sum, payload_sum) = derive_extents(&mut data.fragments, payload)?;
    if header_sum + payload_sum + RECORD_HEADER_BYTES != RECORD_PAYLOAD_BYTES {
        return Err(Error::new(format!(
            "extents sum to {}, expected {RECORD_PAYLOAD_BYTES}",
            header_sum + payload_sum + RECORD_HEADER_BYTES
        )));
    }
    let (local_player_uuid, uuid_record, uuid_off) = local_player_span(&data.fragments, payload)?;
    let (actor_id, actor_record, actor_off) = actor_span(&data.fragments, payload)?;
    data.record.record_header_bytes = RECORD_HEADER_BYTES as u64;
    data.extents = SpawnExtents {
        basis: "off_in_payload from the live census; each header decoded from wire-bodies.json wire 0x8 corpus:0x2a_T0x8_R.bin and checked against key/type_index. payload_length = next off - header end.".to_owned(),
        bundle_prologue_bytes: BUNDLE_PROLOGUE_BYTES,
        record_header_bytes: RECORD_HEADER_BYTES,
        record_header_hex: crate::bytes::hex(&payload[..2]),
        fragment_header_bytes: header_sum,
        fragment_payload_bytes: payload_sum,
        fragment_bytes: header_sum + payload_sum,
        record_payload_bytes: RECORD_PAYLOAD_BYTES,
        wire_body_bytes: body.len(),
        verified: true,
    };
    data.local_player_uuid = local_player_uuid;
    data.actor_id = actor_id;
    data.comment.clear();
    data.comment.push_str(COMMENT);
    Ok(UpdateSummary {
        header_sum,
        payload_sum,
        uuid_record,
        uuid_off,
        actor_record,
        actor_off,
        anchor_hex: data.actor_id.anchor_hex.clone(),
    })
}

fn derive_extents(fragments: &mut [SpawnFragment], payload: &[u8]) -> Result<(usize, usize)> {
    let mut header_sum = 0usize;
    let mut payload_sum = 0usize;
    for index in 0..fragments.len() {
        let off = fragments[index].off_in_payload;
        let (key, after_key) = decode_varint(payload, off)
            .ok_or_else(|| Error::new(format!("fragment {}: bad key varint", index + 1)))?;
        let (type_index, after_type) = decode_varint(payload, after_key)
            .ok_or_else(|| Error::new(format!("fragment {}: bad type varint", index + 1)))?;
        if key != fragments[index].key {
            return Err(Error::new(format!(
                "fragment {}: header key {key} != {}",
                index + 1,
                fragments[index].key
            )));
        }
        if type_index != fragments[index].type_index {
            return Err(Error::new(format!(
                "fragment {}: header type {type_index} != {}",
                index + 1,
                fragments[index].type_index
            )));
        }
        let mut canonical = encode_varint(key)?;
        canonical.extend_from_slice(&encode_varint(type_index)?);
        if payload.get(off..after_type) != Some(canonical.as_slice()) {
            return Err(Error::new(format!(
                "fragment {}: non-canonical header varints",
                index + 1
            )));
        }
        let header_size = after_type - off;
        let next_off = if index + 1 < fragments.len() {
            fragments[index + 1].off_in_payload
        } else {
            RECORD_PAYLOAD_BYTES
        };
        let payload_length = next_off.checked_sub(after_type).ok_or_else(|| {
            Error::new(format!("fragment {}: negative payload length", index + 1))
        })?;
        fragments[index].header_size = header_size;
        fragments[index].payload_length = payload_length;
        header_sum += header_size;
        payload_sum += payload_length;
    }
    Ok((header_sum, payload_sum))
}

fn local_player_span(
    fragments: &[SpawnFragment],
    payload: &[u8],
) -> Result<(SpawnSpan, usize, usize)> {
    let (uuid_fragment, uuid_off, uuid_len, followed_hex) = LOCAL_PLAYER_UUID;
    let f17 = fragments
        .get(uuid_fragment - 1)
        .ok_or_else(|| Error::new("missing local_player_uuid fragment"))?;
    let bytes = fragment_payload(f17, payload)?;
    let uuid = bytes
        .get(uuid_off..uuid_off + uuid_len)
        .ok_or_else(|| Error::new("local_player_uuid span is out of range"))?;
    if uuid != [0_u8; 16] {
        return Err(Error::new(format!(
            "local_player_uuid span is not redacted zero: {}",
            crate::bytes::hex(uuid)
        )));
    }
    let tail = bytes
        .get(uuid_off + uuid_len..uuid_off + uuid_len + 11)
        .ok_or_else(|| Error::new("local_player_uuid tail is out of range"))?;
    if crate::bytes::hex(tail) != followed_hex {
        return Err(Error::new(format!(
            "local_player_uuid is not followed by the prefixed name: {}",
            crate::bytes::hex(tail)
        )));
    }
    let uuid_record = f17.off_in_payload + f17.header_size + uuid_off;
    let span = SpawnSpan {
        fragment: f17.n,
        key: f17.key,
        type_index: f17.type_index,
        type_name: f17.name.clone(),
        payload_offset: uuid_off,
        length: 16,
        kind: "guid16".to_owned(),
        record_payload_offset: uuid_record,
        record_payload_end: uuid_record + 16,
        record_payload_last_byte: uuid_record + 15,
        wire_body_offset: BUNDLE_PROLOGUE_BYTES + uuid_record,
        wire_body_end: BUNDLE_PROLOGUE_BYTES + uuid_record + 16,
        wire_body_last_byte: BUNDLE_PROLOGUE_BYTES + uuid_record + 15,
        followed_by: FollowedBy {
            prefix_len: 10,
            name: "Mixed Nuts".to_owned(),
            hex: followed_hex.to_owned(),
        },
        note: "Redacted to zeros in the capture; the selector fills exactly this 16-byte span (followed by the prefixed character name) with the session's character UUID. See services/world/tests/test_local_player_uuid.py.".to_owned(),
    };
    Ok((span, uuid_record, uuid_off))
}

fn actor_span(fragments: &[SpawnFragment], payload: &[u8]) -> Result<(SpawnActor, usize, usize)> {
    let (actor_fragment, actor_off, actor_len, anchor_offset, anchor_hex, measured_hex) = ACTOR_ID;
    let f23 = fragments
        .get(actor_fragment - 1)
        .ok_or_else(|| Error::new("missing actor_id fragment"))?;
    let bytes = fragment_payload(f23, payload)?;
    let anchor = bytes
        .get(anchor_offset..actor_off)
        .ok_or_else(|| Error::new("actor_id anchor is out of range"))?;
    if crate::bytes::hex(anchor) != anchor_hex {
        return Err(Error::new(format!(
            "actor_id anchor is {}, expected {anchor_hex}",
            crate::bytes::hex(anchor)
        )));
    }
    let actor = bytes
        .get(actor_off..actor_off + actor_len)
        .ok_or_else(|| Error::new("actor_id span is out of range"))?;
    if crate::bytes::hex(actor) != measured_hex {
        return Err(Error::new(format!(
            "actor_id span changed: {}",
            crate::bytes::hex(actor)
        )));
    }
    let actor_record = f23.off_in_payload + f23.header_size + actor_off;
    let span = SpawnActor {
        fragment: f23.n,
        key: f23.key,
        type_index: f23.type_index,
        type_name: f23.name.clone(),
        payload_offset: actor_off,
        length: 16,
        kind: "guid16".to_owned(),
        record_payload_offset: actor_record,
        record_payload_end: actor_record + 16,
        record_payload_last_byte: actor_record + 15,
        wire_body_offset: BUNDLE_PROLOGUE_BYTES + actor_record,
        wire_body_end: BUNDLE_PROLOGUE_BYTES + actor_record + 16,
        wire_body_last_byte: BUNDLE_PROLOGUE_BYTES + actor_record + 15,
        anchor_offset_in_fragment_payload: anchor_offset,
        anchor_hex: anchor_hex.to_owned(),
        measured_hex: crate::bytes::hex(actor),
        note: "Local player's actor id, preceded by 00 00 00 02 in fragment 23's payload; matches ClientAddEntryMsg (0xa4) and the shared-head local_actor_id_word0.".to_owned(),
    };
    Ok((span, actor_record, actor_off))
}

fn fragment_payload<'a>(fragment: &SpawnFragment, payload: &'a [u8]) -> Result<&'a [u8]> {
    let start = fragment.off_in_payload + fragment.header_size;
    let end = start + fragment.payload_length;
    payload.get(start..end).ok_or_else(|| {
        Error::new(format!(
            "fragment {} payload {start}..{end} is out of range",
            fragment.n
        ))
    })
}

/// `everfall-re export-spawn-fragments [--bodies PATH] [--out PATH] [--check]`
pub(crate) fn run(args: &Args) -> Result<Outcome> {
    let repository = crate::paths::repository()?;
    let bodies_path = args
        .path("--bodies")
        .unwrap_or_else(|| repository.join(BODIES));
    let out = target(args, TRACKED)?;
    let body = read_spawn_body(&read(&bodies_path)?)?;
    let text = read(&out)?;
    let mut data: SpawnFile = serde_json::from_slice(&text)
        .map_err(|error| Error::new(format!("{}: {error}", out.display())))?;
    let summary = update(&mut data, &body)?;
    let lines = [
        format!(
            "  headers {} B + payloads {} B + record head {RECORD_HEADER_BYTES} B = {RECORD_PAYLOAD_BYTES} B",
            summary.header_sum, summary.payload_sum
        ),
        format!(
            "  local_player_uuid fragment {} payload {}..{} record {}..{} body {}..{}",
            data.local_player_uuid.fragment,
            summary.uuid_off,
            summary.uuid_off + 16,
            summary.uuid_record,
            summary.uuid_record + 16,
            BUNDLE_PROLOGUE_BYTES + summary.uuid_record,
            BUNDLE_PROLOGUE_BYTES + summary.uuid_record + 16
        ),
        format!(
            "  actor_id fragment {} payload {}..{} record {}..{} anchor {}",
            data.actor_id.fragment,
            summary.actor_off,
            summary.actor_off + 16,
            summary.actor_record,
            summary.actor_record + 16,
            summary.anchor_hex
        ),
    ];
    publish(args, TRACKED, &data, 2, &lines, "export-spawn-fragments")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_body_checks_the_source_and_length() {
        let mut body = vec![0_u8; RECORD_PAYLOAD_BYTES + BUNDLE_PROLOGUE_BYTES];
        body[BUNDLE_PROLOGUE_BYTES] = 1;
        body[BUNDLE_PROLOGUE_BYTES + 1] = 48;
        let fixture = serde_json::json!({
            "records": [{
                "wire_id": 8,
                "source": "corpus:0x2a_T0x8_R.bin",
                "body": crate::bytes::hex(&body),
            }]
        });
        let parsed = read_spawn_body(serde_json::to_vec(&fixture).expect("json").as_slice())
            .expect("body accepted");
        assert_eq!(parsed.len(), 46_404);
        let wrong = serde_json::json!({
            "records": [{
                "wire_id": 8,
                "source": "corpus:0x25_T0x8_R.bin",
                "body": crate::bytes::hex(&body),
            }]
        });
        assert!(read_spawn_body(serde_json::to_vec(&wrong).expect("json").as_slice()).is_err());
    }

    #[test]
    fn bad_payload_head_is_refused() {
        let mut body = vec![0_u8; RECORD_PAYLOAD_BYTES + BUNDLE_PROLOGUE_BYTES];
        body[BUNDLE_PROLOGUE_BYTES] = 1;
        body[BUNDLE_PROLOGUE_BYTES + 1] = 48;
        let fixture = serde_json::json!({
            "records": [{
                "wire_id": 8,
                "source": "corpus:0x2a_T0x8_R.bin",
                "body": crate::bytes::hex(&body),
            }]
        });
        let parsed = read_spawn_body(serde_json::to_vec(&fixture).expect("json").as_slice())
            .expect("body shape accepted");
        assert_eq!(parsed.len(), 46_404);
        body[BUNDLE_PROLOGUE_BYTES] = 2;
        let fixture = serde_json::json!({
            "records": [{
                "wire_id": 8,
                "source": "corpus:0x2a_T0x8_R.bin",
                "body": crate::bytes::hex(&body),
            }]
        });
        assert!(read_spawn_body(serde_json::to_vec(&fixture).expect("json").as_slice()).is_err());
    }
    fn empty_span() -> SpawnSpan {
        SpawnSpan {
            fragment: 0,
            key: 0,
            type_index: 0,
            type_name: String::new(),
            payload_offset: 0,
            length: 0,
            kind: String::new(),
            record_payload_offset: 0,
            record_payload_end: 0,
            record_payload_last_byte: 0,
            wire_body_offset: 0,
            wire_body_end: 0,
            wire_body_last_byte: 0,
            followed_by: FollowedBy {
                prefix_len: 0,
                name: String::new(),
                hex: String::new(),
            },
            note: String::new(),
        }
    }

    fn empty_actor() -> SpawnActor {
        SpawnActor {
            fragment: 0,
            key: 0,
            type_index: 0,
            type_name: String::new(),
            payload_offset: 0,
            length: 0,
            kind: String::new(),
            record_payload_offset: 0,
            record_payload_end: 0,
            record_payload_last_byte: 0,
            wire_body_offset: 0,
            wire_body_end: 0,
            wire_body_last_byte: 0,
            anchor_offset_in_fragment_payload: 0,
            anchor_hex: String::new(),
            measured_hex: String::new(),
            note: String::new(),
        }
    }

    fn synthetic_spawn() -> (SpawnFile, Vec<u8>) {
        let mut payload = vec![0_u8; RECORD_PAYLOAD_BYTES];
        payload[0] = 1;
        payload[1] = 48;
        let mut off = 2usize;
        let mut fragments = Vec::new();
        let mut fragment_bytes = 0usize;
        for index in 0..48usize {
            let payload_length = if index == 47 { 41_595 } else { 100 };
            let mut header = encode_varint(0).expect("key");
            header.extend_from_slice(&encode_varint(0).expect("type"));
            payload[off..off + header.len()].copy_from_slice(&header);
            fragments.push(SpawnFragment {
                n: index as u64 + 1,
                key: 0,
                type_index: 0,
                type_guid: String::new(),
                name: format!("State{index}"),
                name_candidates: vec![format!("State{index}")],
                name_ambiguous: false,
                off_in_payload: off,
                header_size: 0,
                payload_length: 0,
            });
            off += header.len() + payload_length;
            fragment_bytes += payload_length;
        }
        assert_eq!(off, RECORD_PAYLOAD_BYTES);
        let f17_start = fragments[16].off_in_payload + 2;
        payload[f17_start + 49..f17_start + 60]
            .copy_from_slice(&unhex("0a4d69786564204e757473").expect("tail"));
        let f23_start = fragments[22].off_in_payload + 2;
        payload[f23_start + 18..f23_start + 22].copy_from_slice(&[0, 0, 0, 2]);
        payload[f23_start + 22..f23_start + 38]
            .copy_from_slice(&unhex("1a954abc4b3185bfbe37c3d8592618e0").expect("actor"));
        let mut body = vec![0_u8; BUNDLE_PROLOGUE_BYTES];
        body.extend_from_slice(&payload);
        let data = SpawnFile {
            comment: String::new(),
            build_sha256: String::new(),
            record: SpawnRecord {
                kind: 8,
                record_id: 1,
                fragment_count: 48,
                payload_bytes: RECORD_PAYLOAD_BYTES as u64,
                record_header_bytes: 0,
            },
            distinct_type_indices: 1,
            named: 1,
            ambiguous: Vec::new(),
            fragments,
            extents: SpawnExtents {
                basis: String::new(),
                bundle_prologue_bytes: 0,
                record_header_bytes: 0,
                record_header_hex: String::new(),
                fragment_header_bytes: 0,
                fragment_payload_bytes: 0,
                fragment_bytes: 0,
                record_payload_bytes: 0,
                wire_body_bytes: 0,
                verified: false,
            },
            local_player_uuid: empty_span(),
            actor_id: empty_actor(),
        };
        let _ = fragment_bytes;
        (data, body)
    }

    #[test]
    fn update_derives_48_extents_and_the_two_spans() {
        let (mut data, body) = synthetic_spawn();
        let summary = update(&mut data, &body).expect("synthetic body updates");
        assert_eq!(summary.header_sum, 96);
        assert_eq!(summary.payload_sum, 46_295);
        assert_eq!(data.record.record_header_bytes, 2);
        assert_eq!(data.local_player_uuid.fragment, 17);
        assert_eq!(
            data.local_player_uuid.record_payload_offset,
            summary.uuid_record
        );
        assert_eq!(data.actor_id.fragment, 23);
        assert_eq!(data.actor_id.anchor_hex, "00000002");
        assert_eq!(
            data.actor_id.measured_hex,
            "1a954abc4b3185bfbe37c3d8592618e0"
        );
        assert!(data.extents.verified);
    }
}
