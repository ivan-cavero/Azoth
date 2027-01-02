//! The post-registration ladder, driven from the committed corpus.
//!
//! After the client accepts the `0x3` registration it needs, in order, the
//! self-identification record (`0x65c`), level info (`0x663`) and the
//! replicated-state bundle the emitter authors (`0x08`). This file proves the
//! server can SEND all three from the Atlas cards on REAL captured bodies:
//!
//! * the self-identification and level-info bodies are the committed corpus in
//!   `research/fixtures/wire/wire-bodies.json`, decoded into the generated card
//!   and re-encoded, so no body byte is a bare vector;
//! * the state rung is the emitter's own `Emission` over the captured `0x9e`
//!   bundle, and the periodic stream rotates the four captured record-1
//!   variants `0x98`/`0x9a`/`0x9c`/`0x9e` with a fresh counter, so the
//!   `0x08` bytes come from typed components, not a replay;
//! * the rungs are ordered and paced with the reference's constants, and a rung
//!   over the measured 256-byte single-record limit is split into the
//!   `MF_CHUNKS` chunks the client reassembles.
//!
//! Nothing here opens a socket: it checks the session's datagrams at the DTLS
//! boundary.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use everfall_wire::generated::{
    FlowWorldEntryRungLevelInfo, FlowWorldEntryRungSelfIdentification, MsgClientAddEntry,
    MsgGridTrackingUpdatePhasing, MsgTimeSynch0x14f,
};
use everfall_wire::{
    Bundle, Compression, Datagram, Envelope, FragmentExtent, MessageRecord, RemoteActorState,
    SPAWN_BASELINE_EXTENTS, SpawnBaselineState,
};
use everfall_world::ladder::{
    CHUNK_GAP_MS, CapturedRungs, HEARTBEAT_OFFSET_MS, HEARTBEAT_PERIOD_MS, LadderError,
    MESSAGE_INTERVAL_MS, PostV3Ladder, Rung,
};
use everfall_world::rep::{RepParseError, RepSession};
use everfall_world::{
    CAPTURED_CHANGE, Decision, Inventory, ItemStack, LayerProgress, Look, Outfit, PlanarPoint,
    Playing, Pose, RemoteActorChange, RemoteActorTemplate, RemoteActorUpdate, RemotePlayer, Stored,
    Wardrobe, WeaponKind,
};

/// Looks along no axis: a component that is zero takes no byte, and
/// `sent_remote_extents` expects the captured number of bytes.
fn standing(since_ms: u32) -> Pose {
    let look = Look {
        yaw: 0.5,
        pitch: 0.2,
    };
    Pose::standing(look, since_ms)
}

const PING_WIRE_ID: u32 = 0x15d;
const CALENDAR_WIRE_ID: u32 = 0x40a;
const COATLICUE_WIRE_ID: u32 = 0x1be;
const SELF_IDENT_WIRE_ID: u32 = 0x65c;
const CLIENT_ADD_ENTRY_WIRE_ID: u32 = 0xa4;
const TIME_SYNCH_WIRE_ID: u32 = 0x14f;
const GRID_TRACKING_WIRE_ID: u32 = 0x18a6;
const LEVEL_INFO_WIRE_ID: u32 = 0x663;
const SPAWN_WIRE_ID: u32 = 0x08;

/// The 45-byte channel-0 client-container 0x5b2 payload from the live run D
/// (`.azoth/logs/runs/run-20261219-journal-D/netd.log`, 15:52:18.939): CRC-32
/// IEEE `f9b3ea55`, length 37 BE, 16-byte actor GUID, `00 01 b2 16`, facet
/// `0x180f8d4e573697c6`, actor word `0xbf85314bbc4a951a`, count 0.
const REAL_45_BYTE_TRACKING_PAYLOAD: &str =
    "f9b3ea55000000251a954abc4b3185bfbe37c3d8592618e00001b216180f8d4e573697c6bf85314bbc4a951a00";

/// The real `SM_CONNECT_REQUEST` datagram, envelope sequence 2 (see `rep_carrier.rs`).
const CONNECT_REQUEST: &str =
    "80010002a00005030000ffff0000000501880006ffff000000050101880002ffff2006";

/// The real V3 registration request datagram, envelope sequence 5 (LZ4 `0x81`).
const V3_REGISTRATION: &str = "81010005f00205045b000300000000890bd9290000099d0c00090200f00e0113970c0a5d06000000040436303331000000030334303000000002010e00f00501074a6176656c696e00000005073630303431351800f23700085b52455441494c5d00287369673a31373134383230302d616238662d343032302d393934322d3666636338376362663966340e3132372e302e302e313a393030302430300200102d0700702d343030302d380500000f00030200333124310100102d08000b0500040200ff473d616d7a6e312e646576656c6f706572506572736f6e6149642e66633930366330372d343261322d326464312d663539662d39633536636634663231326300103b321137363536313139373936303238373933300024d300116000006ace96fe0400045701520a000001010d002f01015b0003af8620737465616d7c61350200ffffad506135613561";

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn read(relative: &str) -> String {
    fs::read_to_string(repo_root().join(relative)).expect("read the committed fixture")
}

fn hex_bytes(hex: &str) -> Vec<u8> {
    assert!(hex.len().is_multiple_of(2), "odd hex length: {}", hex.len());
    (0..hex.len() / 2)
        .map(|index| {
            u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).expect("hex digit pair")
        })
        .collect()
}

/// One committed body for a wire id from `wire-bodies.json`.
fn wire_body(wire_id: u32) -> Vec<u8> {
    let text = read("research/fixtures/wire/wire-bodies.json");
    let needle = format!("\"wire_id\": {wire_id},");
    let at = text.find(&needle).expect("wire id present");
    let body_key = "\"body\": \"";
    let body_at = text[at..].find(body_key).expect("body after the id") + body_key.len() + at;
    let rest = &text[body_at..];
    let end = rest.find('"').expect("closing quote after body");
    hex_bytes(&rest[..end])
}

/// One captured `0x08` state bundle body, marker included.
fn bundle_body(source: &str) -> Vec<u8> {
    let text = read("research/fixtures/wire/wire-fixtures.json");
    let needle = format!("\"source\": \"{source}\"");
    let at = text.find(&needle).expect("bundle source present");
    let body_key = "\"body\": \"";
    let body_at = text[..at].rfind(body_key).expect("body before source") + body_key.len();
    let rest = &text[body_at..];
    let end = rest.find('"').expect("closing quote after body");
    hex_bytes(&rest[..end])
}

/// The four record-1 variants in stream order: 0x98, 0x9a, 0x9c, 0x9e.
fn state_bundle_bodies() -> [Vec<u8>; 4] {
    [
        bundle_body("0x98_T0x8_R.bin"),
        bundle_body("0x9a_T0x8_R.bin"),
        bundle_body("0x9c_T0x8_R.bin"),
        bundle_body("0x9e_T0x8_R.bin"),
    ]
}

/// The captured `0x9e` state bundle body, the snapshot the other tests use as
/// their baseline.
fn state_bundle_body() -> Vec<u8> {
    bundle_body("0x9e_T0x8_R.bin")
}

/// The nine measured `(key, type_index, payload_len)` extents of the bundle.
fn state_extents() -> Vec<(u64, u64, usize)> {
    let text = read("research/derived/state-bundle-fragments.json");
    let mut out = Vec::new();
    let mut current: Option<(u64, u64, usize)> = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("\"key\": ") {
            if let Some(done) = current.take() {
                out.push(done);
            }
            current = Some((number(rest), 0, 0));
        } else if let (Some(rest), Some(slot)) =
            (line.strip_prefix("\"type_index\": "), current.as_mut())
        {
            slot.1 = number(rest);
        } else if let (Some(rest), Some(slot)) =
            (line.strip_prefix("\"payload_length\": "), current.as_mut())
        {
            slot.2 = number(rest) as usize;
        }
    }
    if let Some(done) = current {
        out.push(done);
    }
    assert_eq!(out.len(), 9, "the captured record carries nine fragments");
    out
}

fn number(field: &str) -> u64 {
    field
        .trim_end_matches(',')
        .parse()
        .expect("a number in the measured layout")
}

/// The full spawn baseline: the committed wire-id-8 body plus its `00 01 08` marker.
fn spawn_baseline() -> Vec<u8> {
    let body = wire_body(8);
    assert_eq!(
        body.len(),
        46_404,
        "the committed spawn body is 46,404 bytes"
    );
    let mut full = vec![0x00, 0x01, 0x08];
    full.extend_from_slice(&body);
    full
}

fn captured_actor_guid() -> [u8; 16] {
    wire_body(0xa4)
        .try_into()
        .expect("the 0xa4 body is the 16-byte actor GUID")
}

fn ladder_result_from_states(
    actor_guid: [u8; 16],
    states: &[Vec<u8>; 4],
) -> Result<PostV3Ladder, LadderError> {
    PostV3Ladder::from_captured(
        &CapturedRungs {
            ping: &wire_body(PING_WIRE_ID),
            calendar_connected: &wire_body(CALENDAR_WIRE_ID),
            coatlicue_timing: &wire_body(COATLICUE_WIRE_ID),
            self_identification: &wire_body(SELF_IDENT_WIRE_ID),
            client_add_entry: &wire_body(CLIENT_ADD_ENTRY_WIRE_ID),
            time_synch: &wire_body(TIME_SYNCH_WIRE_ID),
            grid_tracking: &wire_body(GRID_TRACKING_WIRE_ID),
            level_info: &wire_body(LEVEL_INFO_WIRE_ID),
            spawn_baseline: &spawn_baseline(),
            state_bundles: [&states[0], &states[1], &states[2], &states[3]],
            actor_guid,
        },
        &state_extents(),
        &Decision::Accepted,
    )
}

fn ladder_with_actor(actor_guid: [u8; 16]) -> PostV3Ladder {
    let states = state_bundle_bodies();
    let mut ladder = ladder_result_from_states(actor_guid, &states)
        .expect("the captured corpus builds the ladder");
    let remote =
        RemoteActorTemplate::from_captured(&bundle_body("0x8a_T0x8_R.bin"), &spawn_baseline())
            .expect("the remote-actor fixture decodes");
    ladder.set_remote_actor_template(remote);
    ladder
}

/// The player every queued remote actor in these tests is.
fn player() -> Arc<RemotePlayer> {
    Arc::new(RemotePlayer {
        character_id: [0x77; 16],
        name: "Azoth_Dev_2".to_owned(),
        outfit: None,
        slice_guid: None,
        vitals: None,
    })
}

/// The widths of the remote record the server sends. The identity and the
/// paperdoll are not as long as the captured ones.
fn sent_remote_extents() -> Vec<FragmentExtent> {
    let mut extents = RemoteActorState::EXTENTS.to_vec();
    for extent in &mut extents {
        match extent.type_index {
            3935 => extent.payload_len = 48 + player().name.len(),
            3183 => extent.payload_len = 157,
            _ => {}
        }
    }
    extents
}

fn ladder() -> PostV3Ladder {
    ladder_with_actor(captured_actor_guid())
}

/// Decode one Carrier record payload into `(wire id, body)`.
fn split_payload(payload: &[u8]) -> (u32, Vec<u8>) {
    // [VLQ32 size][00 01][prefix-varint type][body]. The VLQ32's leading one-bits
    // give its own width; the type is read with the verified prefix-varint reader.
    let vlq_len = 1 + payload[0].leading_ones() as usize;
    assert_eq!(&payload[vlq_len..vlq_len + 2], &[0x00, 0x01], "type marker");
    let mut reader = everfall_wire::Reader::new(&payload[vlq_len + 2..]);
    let wire_id = reader.prefix_varint("type").expect("type varint") as u32;
    let header = vlq_len + 2 + reader.position();
    (wire_id, payload[header..].to_vec())
}

/// Decode a datagram's single record payload into `(wire id, body)`.
fn record_payload(datagram: &[u8]) -> (u32, Vec<u8>) {
    let decoded = Datagram::decode(datagram).expect("the reply is a plaintext datagram");
    assert_eq!(decoded.records().len(), 1, "one record per ladder datagram");
    split_payload(decoded.records()[0].payload())
}

/// Build one planned datagram with a deterministic envelope sequence.
fn build(plan: &PostV3Ladder, index: usize) -> Vec<u8> {
    plan.datagram(index, index as u16 + 1, 1, 1)
        .expect("the planned datagram builds")
}

/// The records of one rung, decoded from their own datagrams and rejoined.
fn rung_records(plan: &PostV3Ladder, rung: Rung) -> Vec<u8> {
    let mut joined = Vec::new();
    for (index, record) in plan.records().iter().enumerate() {
        if record.rung() != rung {
            continue;
        }
        let datagram = build(plan, index);
        let decoded = Datagram::decode(&datagram).expect("plaintext datagram");
        joined.extend_from_slice(decoded.records()[0].payload());
    }
    joined
}

#[test]
fn the_ladder_plans_the_rungs_in_the_captures_order_at_the_reference_pacing() {
    let plan = ladder();
    let records = plan.records();
    assert!(!records.is_empty(), "the ladder plans datagrams");
    // The heartbeat is not a plan record: it is due first and then repeats. It
    // still has to be due BEFORE the plan starts, which is what this pins.
    assert_eq!(plan.heartbeat().first_offset_ms(), HEARTBEAT_OFFSET_MS);
    assert!(plan.heartbeat().first_offset_ms() < records[0].offset_ms());
    assert_eq!(
        records[0].rung(),
        Rung::CalendarConnected,
        "0x40a is the first planned rung, right after the ping"
    );
    assert_eq!(
        records[0].offset_ms(),
        HEARTBEAT_OFFSET_MS + MESSAGE_INTERVAL_MS
    );
    assert_eq!(records[1].rung(), Rung::CoatlicueTiming, "then 0x1be");
    assert_eq!(
        records[2].rung(),
        Rung::SelfIdentification,
        "and only then the self-identification record"
    );
    assert!(
        records[2].chunk().is_some(),
        "the 12.7 KB self-identification record is chunked"
    );
    let first = |rung| {
        records
            .iter()
            .position(|record| record.rung() == rung)
            .expect("the rung is planned")
    };
    let client_add_positions: Vec<usize> = records
        .iter()
        .enumerate()
        .filter(|(_, record)| record.rung() == Rung::ClientAddEntry)
        .map(|(index, _)| index)
        .collect();
    assert_eq!(client_add_positions.len(), 2, "0xa4 is sent twice");
    let spawn_point = first(Rung::SpawnPoint);
    let time_synch = first(Rung::TimeSynch);
    let grid_tracking = first(Rung::GridTracking);
    let level_info = first(Rung::LevelInfo);
    let spawn = first(Rung::Spawn);
    let state = first(Rung::State);
    assert!(
        spawn_point < client_add_positions[0]
            && client_add_positions[0] < time_synch
            && time_synch < grid_tracking
            && grid_tracking < client_add_positions[1]
            && client_add_positions[1] < level_info
            && level_info < spawn
            && spawn < state,
        "capture order between 0x651 and 0x663 is 0xa4, 0x14f, 0x18a6, 0xa4, then 0x663, spawn, state"
    );
    assert_eq!(
        records
            .iter()
            .filter(|record| record.rung() == Rung::LevelInfo)
            .count(),
        1,
        "level info is a single record"
    );
    let spawn_records: Vec<_> = records
        .iter()
        .filter(|record| record.rung() == Rung::Spawn)
        .collect();
    assert_eq!(spawn_records.len(), 43, "the spawn baseline is 43 chunks");
    for (index, record) in spawn_records.iter().enumerate() {
        let chunk = record.chunk().expect("a spawn record is chunked");
        assert_eq!(chunk.index(), index);
        assert_eq!(chunk.count(), 43);
        let expected_len = if index + 1 == 43 { 210 } else { 1100 };
        assert_eq!(record.payload().len(), expected_len);
    }
    assert!(records.iter().any(|record| record.rung() == Rung::State));

    let offsets: Vec<u32> = records
        .iter()
        .map(everfall_world::PlannedRecord::offset_ms)
        .collect();
    assert!(
        offsets.windows(2).all(|pair| pair[1] >= pair[0]),
        "the plan is monotonic"
    );
    assert!(
        offsets
            .windows(2)
            .any(|pair| pair[1] - pair[0] == CHUNK_GAP_MS),
        "chunks are paced {CHUNK_GAP_MS} ms apart"
    );
    assert!(
        offsets
            .windows(2)
            .any(|pair| pair[1] - pair[0] == MESSAGE_INTERVAL_MS),
        "rungs are separated by the message interval"
    );
}

#[test]
fn the_self_identification_datagram_re_encodes_the_captured_card() {
    let captured = wire_body(SELF_IDENT_WIRE_ID);
    let plan = ladder();
    let joined = rung_records(&plan, Rung::SelfIdentification);
    let (wire_id, body) = split_payload(&joined);
    assert_eq!(wire_id, SELF_IDENT_WIRE_ID);
    assert_eq!(body, captured, "the card re-encoded the body byte for byte");

    let decoded = FlowWorldEntryRungSelfIdentification::decode(&body).expect("the card decodes");
    assert_eq!(decoded.grid_side, 56);
    assert_eq!(decoded.grid_cells.len(), 12_544);
}

#[test]
fn the_level_info_datagram_re_encodes_the_captured_card() {
    let captured = wire_body(LEVEL_INFO_WIRE_ID);
    let plan = ladder();
    let joined = rung_records(&plan, Rung::LevelInfo);
    let (wire_id, body) = split_payload(&joined);
    assert_eq!(wire_id, LEVEL_INFO_WIRE_ID);
    assert_eq!(body, captured, "the card re-encoded the body byte for byte");

    let decoded = FlowWorldEntryRungLevelInfo::decode(&captured).expect("the card decodes");
    assert_eq!(decoded.level_name, "NewWorld_VitaeEterna");
    assert_eq!(decoded.level_path, "coatlicue/NewWorld_VitaeEterna");
}

#[test]
fn the_state_rung_carries_the_emitter_payload_chunked() {
    let plan = ladder();
    let framed = plan.rung_payload(Rung::State);
    // The Carrier payload is `VLQ32(len) + the emitter's 0x08 bundle`.
    let vlq_len = 1 + framed[0].leading_ones() as usize;
    assert_eq!(
        &framed[vlq_len..vlq_len + 3],
        &[0x00, 0x01, 0x08],
        "the state payload is the emitter's 0x08 bundle"
    );

    let chunks = plan
        .records()
        .iter()
        .filter(|record| record.rung() == Rung::State)
        .count();
    assert!(chunks > 1, "a 7 KB bundle cannot ride one record");
    for record in plan.records() {
        if record.rung() == Rung::State {
            assert!(record.payload().len() <= 1_100, "under the measured cut");
        }
    }
    let joined = rung_records(&plan, Rung::State);
    assert_eq!(
        joined, framed,
        "the state rung is the emitter's bytes, chunked"
    );
}

#[test]
fn a_session_sends_the_ladder_only_after_the_post_v3_delay() {
    let mut session = RepSession::new();
    session.set_ladder(ladder());

    let clock = 0x9947_9CB9;
    session
        .on_app_data(&hex_bytes(CONNECT_REQUEST), clock)
        .expect("flight builds");
    session
        .on_app_data(&hex_bytes(V3_REGISTRATION), clock)
        .expect("registration builds");
    assert!(session.v3_responded());
    assert!(session.post_v3_armed());

    // The reference's `Tick` runs its keepalive before the replay pump, so the
    // first datagram after the registration answer is the SM_CLOCK_SYNC
    // keepalive; the 0x15d ping is due at once too and takes the next tick.
    let keepalive = session.tick(clock).expect("tick");
    assert_eq!(keepalive.len(), 1, "the keepalive holds the transport open");
    assert!(is_keepalive(&keepalive[0]), "and it is a system record");
    // The capture's first post-registration record is the 0x15d ping, and it is
    // due one message interval before the plan's first rung.
    let first = session.tick(clock + HEARTBEAT_OFFSET_MS).expect("tick");
    assert_eq!(first.len(), 1, "the heartbeat is due first");
    let (wire_id, _) = record_payload(&first[0]);
    assert_eq!(wire_id, PING_WIRE_ID);
    let second = session
        .tick(clock + HEARTBEAT_OFFSET_MS + MESSAGE_INTERVAL_MS)
        .expect("tick");
    assert_eq!(second.len(), 1, "then the first planned rung is due");
    let (wire_id, _) = record_payload(&second[0]);
    assert_eq!(wire_id, CALENDAR_WIRE_ID);
}

/// True when the datagram is the reference's `SM_CLOCK_SYNC` keepalive.
fn is_keepalive(datagram: &[u8]) -> bool {
    let decoded = Datagram::decode(datagram).expect("plaintext datagram");
    decoded.records().len() == 1
        && decoded.records()[0].channel() == 3
        && decoded.records()[0].system_message_id() == Some(everfall_wire::SM_CLOCK_SYNC)
}

/// True when the datagram is one of the repeating `0x15d` heartbeats.
///
/// A continuation chunk of a chunked rung rides channel 0 as well and starts in
/// the middle of a typed envelope, so the marker and the body length are checked
/// before the payload is read as one.
fn is_heartbeat(datagram: &[u8]) -> bool {
    let decoded = Datagram::decode(datagram).expect("plaintext datagram");
    let record = &decoded.records()[0];
    if decoded.records().len() != 1 || record.channel() != 0 {
        return false;
    }
    let payload = record.payload();
    let vlq_len = 1 + payload[0].leading_ones() as usize;
    if payload.len() <= vlq_len + 2 || payload[vlq_len..vlq_len + 2] != [0x00, 0x01] {
        return false;
    }
    let (wire_id, body) = split_payload(payload);
    wire_id == PING_WIRE_ID && body.len() == 8
}

/// A session with the captured corpus armed at `clock`.
fn armed_session(clock: u32) -> RepSession {
    let mut session = RepSession::new();
    session.set_ladder(ladder());
    session
        .on_app_data(&hex_bytes(CONNECT_REQUEST), clock)
        .expect("flight builds");
    session
        .on_app_data(&hex_bytes(V3_REGISTRATION), clock)
        .expect("registration builds");
    session
}

#[test]
fn a_late_tick_releases_one_record_and_re_arms_the_next_gap() {
    let clock = 0x9947_9CB9;
    let mut session = armed_session(clock);

    // The old scheduler swept every record whose absolute offset had passed, so a
    // single late tick dumped the whole ladder. A late tick now releases exactly
    // one datagram and schedules the next a gap later, from the send time.
    let first = session.tick(clock + 10_000).expect("tick");
    assert_eq!(
        first.len(),
        1,
        "a late tick releases one datagram, not the whole backlog"
    );
    assert!(
        is_keepalive(&first[0]),
        "and the first one due is the reference's keepalive"
    );
    let heartbeat = session.tick(clock + 10_000).expect("tick");
    assert_eq!(heartbeat.len(), 1, "the heartbeat takes the next tick");
    let record = session.tick(clock + 10_000).expect("tick");
    assert_eq!(
        record.len(),
        1,
        "and the first planned rung the one after that"
    );
    assert!(
        session.tick(clock + 10_000).expect("tick").is_empty(),
        "the same instant cannot release a fourth datagram"
    );
    assert!(
        session
            .tick(clock + 10_000 + CHUNK_GAP_MS)
            .expect("tick")
            .is_empty(),
        "the next rung is a whole message interval away, not a chunk gap"
    );
    let next = session
        .tick(clock + 10_000 + MESSAGE_INTERVAL_MS)
        .expect("tick");
    assert_eq!(next.len(), 1, "the next rung is due one interval later");
}

#[test]
fn the_ladder_comes_out_at_the_reference_pacing() {
    let plan = ladder();
    let expected: Vec<u32> = plan
        .records()
        .iter()
        .map(everfall_world::PlannedRecord::offset_ms)
        .collect();
    let last = *expected.last().expect("the ladder has records");
    let clock = 0x9947_9CB9;
    let mut session = armed_session(clock);

    let mut releases: Vec<(u32, Vec<u8>)> = Vec::new();
    for elapsed in 0..=last + 1 {
        let datagrams = session.tick(clock.wrapping_add(elapsed)).expect("tick");
        assert!(
            datagrams.len() <= 1,
            "one datagram per tick, got {} at {elapsed} ms",
            datagrams.len()
        );
        for datagram in datagrams {
            releases.push((elapsed, datagram));
        }
    }

    // The keepalive is the reference's, on its own 1 s clock, and the heartbeat
    // is its own 1 s clock; the ladder is the rest and keeps the plan's offsets.
    let mut keepalive_times: Vec<u32> = Vec::new();
    let mut heartbeat_times: Vec<u32> = Vec::new();
    let mut ladder: Vec<&(u32, Vec<u8>)> = Vec::new();
    for release in &releases {
        if is_keepalive(&release.1) {
            keepalive_times.push(release.0);
        } else if is_heartbeat(&release.1) {
            heartbeat_times.push(release.0);
        } else {
            ladder.push(release);
        }
    }
    assert_eq!(
        keepalive_times,
        vec![0],
        "one keepalive opens the stream, the window is shorter than its period"
    );
    assert_eq!(
        heartbeat_times,
        vec![HEARTBEAT_OFFSET_MS + 1],
        "the heartbeat is due at once; the keepalive takes the first tick, the ping the next"
    );

    assert_eq!(ladder.len(), expected.len(), "the whole ladder drains");
    let times: Vec<u32> = ladder.iter().map(|(at, _)| *at).collect();
    assert_eq!(
        times, expected,
        "each record leaves at the plan's reference offset, one per interval"
    );

    // The gaps are exactly the reference's: 4 ms between chunks of one message,
    // 30 ms between messages, and never zero.
    let gaps: Vec<u32> = times.windows(2).map(|pair| pair[1] - pair[0]).collect();
    assert!(
        gaps.contains(&CHUNK_GAP_MS),
        "chunks are separated by the chunk gap"
    );
    assert!(
        gaps.contains(&MESSAGE_INTERVAL_MS),
        "rungs are separated by the message interval"
    );
    assert!(
        gaps.iter()
            .all(|&gap| gap == CHUNK_GAP_MS || gap == MESSAGE_INTERVAL_MS),
        "no gap is anything but a chunk gap or a message interval: {gaps:?}"
    );

    // The flags are the reference's, and a chunked rung carries the constant
    // TOTAL as `numChunks`, not a countdown.
    let mut chunk_counts: Vec<u16> = Vec::new();
    for (index, (_, datagram)) in ladder.iter().enumerate() {
        let record = &plan.records()[index];
        let decoded = Datagram::decode(datagram).expect("plaintext datagram");
        assert_eq!(decoded.records().len(), 1, "one record per datagram");
        let wire = &decoded.records()[0];
        match record.chunk() {
            None => {
                assert_eq!(wire.flags(), 0x21, "a single record uses 0x21");
                assert_eq!(wire.num_chunks(), 1, "a single record declares one chunk");
            }
            Some(chunk) => {
                assert_eq!(wire.flags(), 0x25, "a chunked record uses 0x25");
                assert_eq!(
                    usize::from(wire.num_chunks()),
                    chunk.count(),
                    "numChunks is the constant total, not a countdown"
                );
                if record.rung() == Rung::SelfIdentification {
                    chunk_counts.push(wire.num_chunks());
                }
            }
        }
    }
    assert!(
        chunk_counts.windows(2).all(|pair| pair[0] == pair[1]),
        "every chunk of a rung declares the same total: {chunk_counts:?}"
    );
}

/// The Carrier envelope sequence of one datagram.
fn envelope(datagram: &[u8]) -> u16 {
    u16::from_be_bytes([datagram[2], datagram[3]])
}

#[test]
fn a_ladder_datagram_never_reuses_an_envelope_an_ack_already_carried() {
    // The ACK reply echoes the client's envelope, so the server's own datagrams
    // must stay above it: measured 2026-12-03, a 0x40a that reused the envelope
    // of an earlier ACK was the first record that never reached its handler.
    let clock = 0x9947_9CB9;
    let mut session = armed_session(clock);
    let client = Datagram::new(
        Envelope::new(40, Compression::Plaintext),
        vec![MessageRecord::new(0, vec![0_u8; 8]).with_reliable()],
    )
    .encode()
    .expect("the client datagram encodes");
    session
        .on_app_data(&client, clock)
        .expect("the session answers");

    let later: Vec<Vec<u8>> = (1..200)
        .flat_map(|elapsed| session.tick(clock + elapsed).expect("tick"))
        .collect();
    assert!(!later.is_empty(), "the ladder keeps sending");
    assert!(
        later.iter().all(|datagram| envelope(datagram) > 40),
        "every server datagram after the client's envelope 40 is numbered above it"
    );
}

#[test]
fn acks_leave_at_most_once_per_coalescing_window() {
    // The reference ACKs once 50 ms have passed since its last ACK. Three client
    // datagrams at +100, +110 and +160 ms get an ACK, none, and an ACK.
    let clock = 0x9947_9CB9;
    let mut session = armed_session(clock);
    let acked = |session: &mut RepSession, envelope: u16, at: u32| {
        let client = Datagram::new(
            Envelope::new(envelope, Compression::Plaintext),
            vec![MessageRecord::new(0, vec![0_u8; 8]).with_reliable()],
        )
        .encode()
        .expect("the client datagram encodes");
        !session
            .on_app_data(&client, clock + at)
            .expect("the session answers")
            .is_empty()
    };
    assert!(
        acked(&mut session, 40, 100),
        "the first datagram is acknowledged"
    );
    assert!(
        !acked(&mut session, 41, 110),
        "10 ms later is inside the window"
    );
    assert!(
        acked(&mut session, 42, 160),
        "60 ms after the last ACK it leaves again"
    );
}

/// The reliable sequence of a datagram's single record.
fn reliable_sequence(datagram: &[u8]) -> u16 {
    Datagram::decode(datagram)
        .expect("plaintext datagram")
        .records()[0]
        .reliable_sequence()
}

fn is_state_datagram(datagram: &[u8]) -> bool {
    let Ok(decoded) = Datagram::decode(datagram) else {
        return false;
    };
    decoded
        .records()
        .iter()
        .any(|record| record.channel() == 0 && state_record_id(record.payload()).is_some())
}

/// A client datagram that only says the peer is alive (empty `SM_CT_ACKS`).
fn talking_peer_ack() -> Vec<u8> {
    let record = MessageRecord::new(3, vec![0x20, 0x06]);
    Datagram::new(Envelope::new(0, Compression::Plaintext), vec![record])
        .encode()
        .expect("quiet peer encodes")
}

/// Tick with a talking peer: the 500 ms silence probe counts any inbound datagram,
/// so these no-silence stream tests must keep the peer speaking on every tick.
fn tick_with_talking_peer(
    session: &mut RepSession,
    clock_ms: u32,
) -> Result<Vec<Vec<u8>>, everfall_world::rep::RepError> {
    let _ = session
        .on_app_data(&talking_peer_ack(), clock_ms)
        .expect("quiet peer");
    session.tick(clock_ms)
}

/// A client datagram whose `SM_CT_ACKS` acknowledges `first..=last`.
fn client_acks(envelope: u16, first: u16, last: u16) -> Vec<u8> {
    let mut payload = vec![0x40];
    payload.extend_from_slice(&last.to_be_bytes());
    payload.extend_from_slice(&first.to_be_bytes());
    payload.push(0x06);
    Datagram::new(
        Envelope::new(envelope, Compression::Plaintext),
        vec![MessageRecord::new(3, payload)],
    )
    .encode()
    .expect("the client ACK encodes")
}

#[test]
fn an_unacknowledged_record_is_resent_in_a_new_envelope_with_its_own_sequence() {
    let clock = 0x9947_9CB9;
    let mut session = armed_session(clock);
    let keepalive = tick_with_talking_peer(&mut session, clock).expect("tick");
    let ping = tick_with_talking_peer(&mut session, clock + 1)
        .expect("tick")
        .remove(0);
    assert!(is_keepalive(&keepalive[0]));
    assert_eq!(
        reliable_sequence(&ping),
        1,
        "the ping is the first post-V3 reliable record"
    );

    assert!(
        session.resend_due(clock + 200).expect("resend").is_empty(),
        "nothing is overdue before 300 ms"
    );
    let resent = session.resend_due(clock + 301).expect("resend");
    let sequences: Vec<u16> = resent.iter().map(|d| reliable_sequence(d)).collect();
    assert_eq!(
        sequences,
        vec![0, 1],
        "the 0x3 (rel 0) and the ping (rel 1), oldest first"
    );
    assert!(
        resent.iter().all(|d| envelope(d) > envelope(&ping)),
        "a resend never reuses an envelope the client may have seen"
    );

    // The wait doubles: 600 ms after the first resend, not 300.
    let _ = session
        .on_app_data(&talking_peer_ack(), clock + 700)
        .expect("quiet peer");
    assert!(session.resend_due(clock + 700).expect("resend").is_empty());
    assert_eq!(session.resend_due(clock + 902).expect("resend").len(), 2);
}

#[test]
fn an_acknowledged_record_is_never_resent() {
    let clock = 0x9947_9CB9;
    let mut session = armed_session(clock);
    session.tick(clock).expect("tick");
    let ping = session.tick(clock + 1).expect("tick").remove(0);
    assert_eq!(
        session.in_flight(),
        2,
        "the 0x3 and the ping wait for their ACKs"
    );

    // The client acknowledges every server envelope up to the ping's.
    session
        .on_app_data(&client_acks(9, 6, envelope(&ping)), clock + 20)
        .expect("the ACK is read");
    assert_eq!(session.in_flight(), 0, "the ACK settles both");
    assert!(
        session
            .resend_due(clock + 5_000)
            .expect("resend")
            .is_empty()
    );
}

/// The live `1098` record payload of 2026-12-03, 74 bytes, verbatim.
///
/// `.azoth/logs/runs/run-20261203-python-raw/python-stream.jsonl`, the only inbound
/// datagram of that run that carries a typed `0x1098` marker. Its head names the
/// client's own `TimeComponent` client facet.
const LIVE_TIME_SYNC_PAYLOAD: &str = "241a954abc4b3185bfbe37c3d8592618e0\
    0001984293a3e477cb5fd51ebf85314bbc4a951a1900303f0dea49\
    000000282f00f0079327d1a94ccc870660b0bf85314bbc4a951a000097c9";

/// A `0x1098` datagram whose payload is the live record above, on channel 0.
fn live_time_sync(envelope: u16) -> Vec<u8> {
    Datagram::new(
        Envelope::new(envelope, Compression::Plaintext),
        vec![MessageRecord::new(0, hex_bytes(LIVE_TIME_SYNC_PAYLOAD))],
    )
    .encode()
    .expect("the time sync encodes")
}

/// The wire id a datagram's record declares.
fn wire_id(datagram: &[u8]) -> u32 {
    let decoded = Datagram::decode(datagram).expect("plaintext datagram");
    let payload = decoded.records()[0].payload();
    let typed = everfall_wire::decode_typed_request(payload).expect("typed reply");
    typed.wire_id
}

#[test]
fn the_clients_time_sync_teaches_the_facet_and_the_reply_is_addressed_to_it() {
    let clock = 0x9947_9CB9;
    let mut session = armed_session(clock);
    assert_eq!(
        session.time_facet(),
        None,
        "nothing has told us the facet yet"
    );

    session
        .on_app_data(&live_time_sync(30), clock + 10)
        .expect("the time sync is read");
    assert_eq!(
        session.time_facet(),
        Some(0x93a3_e477_cb5f_d51e),
        "the facet id comes from the client's own request, not from a capture"
    );

    let replies = session
        .answer_time(0xbf85_314b_bc4a_951a, 830_808_248_302_084_279, clock + 20)
        .expect("the time reply builds");
    assert_eq!(replies.len(), 2, "SyncTimeChange and SyncDayPhase");
    assert_eq!(wire_id(&replies[0]), 0x1096);
    assert_eq!(wire_id(&replies[1]), 0x1097);

    // Both are addressed to the facet the client named, and both name the actor.
    for reply in &replies {
        let decoded = Datagram::decode(reply).expect("plaintext datagram");
        let typed = everfall_wire::decode_typed_request(decoded.records()[0].payload())
            .expect("typed reply");
        assert_eq!(typed.local_facet_id, 0x93a3_e477_cb5f_d51e);
        assert_eq!(typed.local_actor_id_word0, 0xbf85_314b_bc4a_951a);
    }
}

#[test]
fn a_time_reply_before_the_facet_is_known_sends_nothing() {
    let mut session = RepSession::new();
    assert_eq!(
        session
            .answer_time(0, 0, 0)
            .expect("no facet is not an error")
            .len(),
        0,
        "a reply to an unknown facet is refused by the client, so it is not sent"
    );
}

/// The first record id of a `0x08` bundle payload, when the payload is one.
///
/// A state record is `[VLQ32 length][00 01 08][prologue][payload]`; the stream's
/// recurring bundle is record 1, the local player's own metadata slot.
fn state_record_id(payload: &[u8]) -> Option<u8> {
    let vlq_len = 1 + payload[0].leading_ones() as usize;
    let marker_end = vlq_len + 3;
    if payload.len() <= marker_end || payload[vlq_len..vlq_len + 2] != [0x00, 0x01] {
        return None;
    }
    if payload[vlq_len + 2] != 0x08 {
        return None;
    }
    // [01][varint seq][01 01 01 01 00 00][varint len][record id]
    let mut reader = everfall_wire::Reader::new(&payload[marker_end..]);
    reader.u8("prologue head").ok()?;
    reader.prefix_varint("replication_seq").ok()?;
    let tail = reader.take("prologue tail", 6).ok()?;
    if tail != [0x01, 0x01, 0x01, 0x01, 0x00, 0x00] {
        return None;
    }
    reader.prefix_varint("payload_len").ok()?;
    reader.u8("record_id").ok()
}

/// The `0x08` payload's replication counter, so a test can watch it advance.
fn state_replication_seq(payload: &[u8]) -> Option<u64> {
    let vlq_len = 1 + payload[0].leading_ones() as usize;
    if payload.len() <= vlq_len + 2 || payload[vlq_len..vlq_len + 2] != [0x00, 0x01] {
        return None;
    }
    if payload[vlq_len + 2] != 0x08 {
        return None;
    }
    let mut reader = everfall_wire::Reader::new(&payload[vlq_len + 3..]);
    reader.u8("prologue head").ok()?;
    reader.prefix_varint("replication_seq").ok()
}

#[test]
fn queued_remote_actor_sends_record_90_and_client_remove_entry() {
    let clock = 0x9947_9CB9;
    let mut session = armed_session(clock);
    let last_offset = ladder()
        .records()
        .last()
        .map(everfall_world::PlannedRecord::offset_ms)
        .expect("the plan has records");
    for elapsed in 0..=last_offset {
        tick_with_talking_peer(&mut session, clock + elapsed).expect("drain plan");
    }

    let actor = [0x5a; 16];
    let position = PlanarPoint::new(9342.75, 2787.5);
    let now = clock + last_offset + 10;
    session.queue_remote_change(RemoteActorChange::Present {
        actor,
        player: player(),
        position,
        height: 87.5,
        pose: standing(clock),
        at_ms: now,
    });
    assert_eq!(session.pending_remote_len(), 1);
    let added = tick_with_talking_peer(&mut session, now).expect("remote add-entry tick");
    assert_eq!(added.len(), 1, "one add-entry datagram");
    let (add_wire, add_body) = record_payload(&added[0]);
    assert_eq!(
        add_wire, 0xa4,
        "ClientAddEntryMsg registers the remote actor"
    );
    assert_eq!(add_body, actor, "add body is the 16-byte actor id");
    let present = session
        .tick(now + CHUNK_GAP_MS)
        .expect("remote present tick");
    assert_eq!(present.len(), 1, "one remote-actor datagram");
    let (wire, body) = record_payload(&present[0]);
    assert_eq!(
        wire, 0x08,
        "remote actor state is a replicated-state bundle"
    );
    let decoded = Datagram::decode(&present[0]).expect("plaintext");
    let payload = decoded.records()[0].payload();
    let vlq_len = 1 + payload[0].leading_ones() as usize;
    let bundle = Bundle::<RemoteActorState>::decode(&payload[vlq_len..], &sent_remote_extents())
        .expect("record 90 bundle");
    assert_eq!(bundle.records()[0].record_id(), 90);
    assert_eq!(bundle.replication_seq(), 0x80);
    let emitted_actor = bundle
        .components()
        .find_map(RemoteActorState::gde_metadata)
        .expect("actor id")
        .actor_id();
    assert_eq!(emitted_actor, actor);
    let (x, y) = bundle
        .components()
        .find_map(RemoteActorState::alc)
        .expect("movement")
        .position();
    assert_eq!(x.to_bits(), position.x.to_bits());
    assert_eq!(y.to_bits(), position.y.to_bits());
    let mut components = bundle.clone();
    let identity = components
        .components_mut()
        .find_map(RemoteActorState::player_mut)
        .expect("identity");
    assert_eq!(identity.character_id, player().character_id);
    assert_eq!(identity.character_name, player().name);
    assert_eq!(identity.platform_account_id, 0, "no captured account");
    let level = components
        .components_mut()
        .find_map(RemoteActorState::level_mut)
        .expect("level");
    assert_eq!(level.level_index, 64, "our level 65, not the captured 70");
    assert_eq!(body.len(), payload.len() - vlq_len - 3);
    assert_eq!(session.pending_remote_len(), 0);

    session.queue_remote_change(RemoteActorChange::Absent { actor });
    let removed = session
        .tick(now + 2 * CHUNK_GAP_MS)
        .expect("remote remove tick");
    assert_eq!(removed.len(), 1, "one remove-entry datagram");
    let (remove_wire, remove_body) = record_payload(&removed[0]);
    assert_eq!(remove_wire, 0xa8, "ClientRemoveEntryMsg");
    assert_eq!(remove_body, actor, "remove body is the 16-byte actor id");
}

#[test]
fn a_remote_players_outfit_renders_into_its_own_paperdoll() {
    let remote =
        RemoteActorTemplate::from_captured(&bundle_body("0x8a_T0x8_R.bin"), &spawn_baseline())
            .expect("the remote-actor fixture decodes");

    let spawn = Bundle::<SpawnBaselineState>::decode(&spawn_baseline(), &SPAWN_BASELINE_EXTENTS)
        .expect("the spawn baseline decodes");
    let mut outfit = spawn.worn().expect("the paperdoll decodes");
    outfit.retain(ItemStack::is_visible);
    let before = outfit.len();
    assert!(
        before > 1,
        "the captured outfit wears more than one visible item"
    );
    outfit.pop();
    assert_ne!(
        outfit.len(),
        before,
        "the remote player's outfit is a different length"
    );

    let player = Arc::new(RemotePlayer {
        character_id: [0x44_u8; 16],
        name: "Azoth_Outfit".to_owned(),
        outfit: Some(Outfit {
            items: outfit.clone(),
            change: 7,
            takes_shield: [false; 2],
            weapon_kinds: [WeaponKind::Unarmed; 2],
            equip_load: everfall_world::EquipLoad::Normal,
        }),
        slice_guid: None,
        vitals: None,
    });
    let update = RemoteActorUpdate {
        actor: [0x5a_u8; 16],
        interest_id: 90,
        player,
        position: PlanarPoint::new(9342.75, 2787.5),
        height: 87.5,
        pose: standing(0),
        index: 0,
        layers: [LayerProgress {
            state_began_index: 0,
            seconds: 0.0,
        }; 3],
        world_time_us: 0,
    };
    let rendered = remote
        .render(&update, 1)
        .expect("the template renders the outfit");
    let paperdoll = rendered
        .components()
        .find_map(RemoteActorState::paperdoll)
        .expect("paperdoll component");
    assert_eq!(
        paperdoll.visible_paperdoll_slots.elements,
        outfit.iter().map(|slot| slot.slot).collect::<Vec<_>>(),
        "the rendered paperdoll shows the player's own outfit slots"
    );
    assert_eq!(
        paperdoll
            .visible_item_visual_data
            .elements
            .iter()
            .map(|visual| visual.number)
            .collect::<Vec<_>>(),
        outfit
            .iter()
            .map(|slot| u64::from(slot.item.number))
            .collect::<Vec<_>>(),
        "the rendered paperdoll shows the player's own item numbers"
    );
    assert_eq!(
        [
            paperdoll.visible_paperdoll_slots.delta,
            paperdoll.visible_item_visual_data.delta,
        ],
        [Some(7), Some(7)],
        "a client only takes new clothes with a new change number"
    );
    rendered.encode().expect("the rendered bundle encodes");
}

/// The client applies a remote state only when its time is near the client's own
/// clock, so a state must carry that clock and not the captured time.
#[test]
fn a_still_remote_actor_keeps_sending_states_on_the_clients_clock() {
    let clock = 0x9947_9CB9;
    let mut session = armed_session(clock);
    let last_offset = ladder()
        .records()
        .last()
        .map(everfall_world::PlannedRecord::offset_ms)
        .expect("the plan has records");
    let time_synch_offset = ladder()
        .records()
        .iter()
        .find(|record| record.rung() == Rung::TimeSynch)
        .map(everfall_world::PlannedRecord::offset_ms)
        .expect("the plan sends the world time");
    for elapsed in 0..=last_offset {
        tick_with_talking_peer(&mut session, clock + elapsed).expect("drain plan");
    }
    session.set_player_state_flowing(false, clock + last_offset);
    let actor = [0x5a; 16];
    session.queue_remote_change(RemoteActorChange::Present {
        actor,
        player: player(),
        position: PlanarPoint::new(9342.75, 2787.5),
        height: 87.5,
        pose: standing(clock),
        at_ms: clock + last_offset,
    });

    let mut states = Vec::new();
    let mut poses = Vec::new();
    for elapsed in last_offset + 1..last_offset + 800 {
        for datagram in tick_with_talking_peer(&mut session, clock + elapsed).expect("tick") {
            let Ok(decoded) = Datagram::decode(&datagram) else {
                continue;
            };
            let Some(record) = decoded.records().first() else {
                continue;
            };
            let payload = record.payload();
            let vlq_len = 1 + payload[0].leading_ones() as usize;
            let Ok(bundle) =
                Bundle::<RemoteActorState>::decode(&payload[vlq_len..], &sent_remote_extents())
            else {
                continue;
            };
            let alc = bundle
                .components()
                .find_map(RemoteActorState::alc)
                .expect("movement");
            states.push((elapsed, alc.state_id(), alc.world_time_us()));
            poses.push(alc.full_body());
        }
    }

    assert!(states.len() >= 3, "the state repeats: {states:?}");
    for (index, &(elapsed, id, time_us)) in states.iter().enumerate() {
        assert_eq!(usize::from(id), 0x88f3 + index, "ids advance by one");
        // The send that opens the actor is one chunk after its state was made, and a
        // repeated state says it is 100 ms old.
        let synch_us = 0x0b88_8d68_8141_abb4 / 1000;
        let sent_us = synch_us + u64::from(elapsed - time_synch_offset) * 1000;
        assert!(
            sent_us.abs_diff(time_us) <= 105_000,
            "state {index} is {} us from the client's clock",
            sent_us.abs_diff(time_us)
        );
    }
    for pair in states.windows(2) {
        assert!(pair[1].0 - pair[0].0 <= 300, "too long between states");
    }
    for pair in poses.windows(2) {
        assert_eq!(pair[0].0, pair[1].0, "a new start would restart the idle");
        assert!(pair[0].1.seconds() < pair[1].1.seconds(), "time goes on");
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one scenario covers coalescing, removal and reconnect on the shared counter"
)]
fn remote_queue_coalesces_before_sending_and_keeps_a_shared_replication_counter() {
    let clock = 0x9947_9CB9;
    let mut session = armed_session(clock);
    let last_offset = ladder()
        .records()
        .last()
        .map(everfall_world::PlannedRecord::offset_ms)
        .expect("the plan has records");
    for elapsed in 0..=last_offset {
        tick_with_talking_peer(&mut session, clock + elapsed).expect("drain plan");
    }

    let actor = [0x5a; 16];
    let p1 = PlanarPoint::new(9342.75, 2787.5);
    let p2 = PlanarPoint::new(9343.0, 2788.0);
    let p3 = PlanarPoint::new(9344.0, 2789.0);
    let now = clock + last_offset + 10;

    session.queue_remote_change(RemoteActorChange::Present {
        actor,
        player: player(),
        position: p1,
        height: 87.5,
        pose: standing(clock),
        at_ms: now,
    });
    session.queue_remote_change(RemoteActorChange::Present {
        actor,
        player: player(),
        position: p2,
        height: 87.5,
        pose: standing(clock),
        at_ms: now,
    });
    assert_eq!(
        session.pending_remote_len(),
        1,
        "two moves of one actor coalesce"
    );
    let added = tick_with_talking_peer(&mut session, now).expect("remote add-entry tick");
    assert_eq!(added.len(), 1);
    let (add_wire, add_body) = record_payload(&added[0]);
    assert_eq!(
        add_wire, 0xa4,
        "ClientAddEntryMsg registers the remote actor"
    );
    assert_eq!(add_body, actor);
    let first = session
        .tick(now + CHUNK_GAP_MS)
        .expect("remote present tick");
    assert_eq!(first.len(), 1);
    let decoded = Datagram::decode(&first[0]).expect("plaintext datagram");
    let payload = decoded.records()[0].payload();
    let vlq_len = 1 + payload[0].leading_ones() as usize;
    let bundle = Bundle::<RemoteActorState>::decode(&payload[vlq_len..], &sent_remote_extents())
        .expect("record 90 bundle");
    assert_eq!(bundle.replication_seq(), 0x80);
    assert_eq!(
        bundle
            .components()
            .find_map(RemoteActorState::alc)
            .expect("movement")
            .position(),
        (p2.x, p2.y),
        "the newest position is the one emitted"
    );

    // A queued move followed by a removal collapses to the single removal.
    session.queue_remote_change(RemoteActorChange::Present {
        actor,
        player: player(),
        position: p3,
        height: 87.5,
        pose: standing(clock),
        at_ms: now,
    });
    session.queue_remote_change(RemoteActorChange::Absent { actor });
    assert_eq!(session.pending_remote_len(), 1);
    let removed = session
        .tick(now + 2 * CHUNK_GAP_MS)
        .expect("remote remove tick");
    assert_eq!(removed.len(), 1, "one remove-entry datagram");
    let (remove_wire, remove_body) = record_payload(&removed[0]);
    assert_eq!(remove_wire, 0xa8, "ClientRemoveEntryMsg");
    assert_eq!(remove_body, actor, "remove body is the 16-byte actor id");
    let decoded_removed = Datagram::decode(&removed[0]).expect("plaintext datagram");
    let remove_record = &decoded_removed.records()[0];
    assert_eq!(remove_record.channel(), 0);
    assert!(remove_record.is_reliable());
    assert_eq!(session.pending_remote_len(), 0);

    // A reconnect after the removal sends a new record 90, and the removal did
    // not consume the shared replication counter.
    session.queue_remote_change(RemoteActorChange::Present {
        actor,
        player: player(),
        position: p1,
        height: 87.5,
        pose: standing(clock),
        at_ms: now,
    });
    let readded = session
        .tick(now + 3 * CHUNK_GAP_MS)
        .expect("remote re-add tick");
    assert_eq!(readded.len(), 1);
    let (readd_wire, readd_body) = record_payload(&readded[0]);
    assert_eq!(readd_wire, 0xa4, "re-entry registers the actor again");
    assert_eq!(readd_body, actor);
    let reentered = session
        .tick(now + 4 * CHUNK_GAP_MS)
        .expect("remote re-enter tick");
    assert_eq!(reentered.len(), 1);
    let decoded = Datagram::decode(&reentered[0]).expect("plaintext datagram");
    let payload = decoded.records()[0].payload();
    let vlq_len = 1 + payload[0].leading_ones() as usize;
    let bundle = Bundle::<RemoteActorState>::decode(&payload[vlq_len..], &sent_remote_extents())
        .expect("record 90 bundle after reconnect");
    assert_eq!(bundle.replication_seq(), 0x81);
    assert_eq!(
        bundle
            .components()
            .find_map(RemoteActorState::alc)
            .expect("movement")
            .position(),
        (p1.x, p1.y)
    );
}

#[test]
fn remote_moves_do_not_resend_client_add_entry_and_reentry_registers_again() {
    let clock = 0x9947_9CB9;
    let mut session = armed_session(clock);
    let last_offset = ladder()
        .records()
        .last()
        .map(everfall_world::PlannedRecord::offset_ms)
        .expect("the plan has records");
    for elapsed in 0..=last_offset {
        tick_with_talking_peer(&mut session, clock + elapsed).expect("drain plan");
    }

    let actor = [0x5c; 16];
    let p1 = PlanarPoint::new(9342.75, 2787.5);
    let p2 = PlanarPoint::new(9343.5, 2788.25);
    let now = clock + last_offset + 10;

    session.queue_remote_change(RemoteActorChange::Present {
        actor,
        player: player(),
        position: p1,
        height: 87.5,
        pose: standing(clock),
        at_ms: now,
    });
    let added = tick_with_talking_peer(&mut session, now).expect("entry add tick");
    assert_eq!(record_payload(&added[0]).0, 0xa4);
    let entry = tick_with_talking_peer(&mut session, now + CHUNK_GAP_MS).expect("entry state tick");
    assert_eq!(record_payload(&entry[0]).0, 0x08);

    // A move of a registered actor is only a record-90 state update.
    session.queue_remote_change(RemoteActorChange::Present {
        actor,
        player: player(),
        position: p2,
        height: 87.5,
        pose: standing(clock),
        at_ms: now,
    });
    let moved = session
        .tick(now + 2 * CHUNK_GAP_MS)
        .expect("move state tick");
    assert_eq!(
        record_payload(&moved[0]).0,
        0x08,
        "a move must not resend ClientAddEntryMsg"
    );

    session.queue_remote_change(RemoteActorChange::Absent { actor });
    let removed =
        tick_with_talking_peer(&mut session, now + 3 * CHUNK_GAP_MS).expect("remove tick");
    assert_eq!(record_payload(&removed[0]).0, 0xa8);

    // After a removal the next presence registers the actor again before record 90.
    session.queue_remote_change(RemoteActorChange::Present {
        actor,
        player: player(),
        position: p1,
        height: 87.5,
        pose: standing(clock),
        at_ms: now,
    });
    let readded = session
        .tick(now + 4 * CHUNK_GAP_MS)
        .expect("re-entry add tick");
    assert_eq!(record_payload(&readded[0]).0, 0xa4);
    let reentry = session
        .tick(now + 5 * CHUNK_GAP_MS)
        .expect("re-entry state tick");
    assert_eq!(record_payload(&reentry[0]).0, 0x08);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one deterministic scenario drains the plan and watches one local burst followed by the queued remote state"
)]
fn local_state_stream_goes_first_and_remote_state_shares_the_counter() {
    let clock = 0x9947_9CB9;
    let mut session = armed_session(clock);
    let last_offset = ladder()
        .records()
        .last()
        .map(everfall_world::PlannedRecord::offset_ms)
        .expect("the plan has records");
    for elapsed in 0..=last_offset {
        tick_with_talking_peer(&mut session, clock + elapsed).expect("drain plan");
    }

    let actor = [0x6b; 16];
    let position = PlanarPoint::new(9342.75, 2787.5);
    let stream_due = clock + last_offset + MESSAGE_INTERVAL_MS;
    session.queue_remote_change(RemoteActorChange::Present {
        actor,
        player: player(),
        position,
        height: 87.5,
        pose: standing(clock),
        at_ms: stream_due,
    });
    assert_eq!(session.pending_remote_len(), 1);

    let mut local_chunks = 0usize;
    let mut local_total = 0usize;
    let mut local_seq = None;
    let mut last_local_at = None;
    let mut remote_at = None;
    let mut remote_seq = None;
    let mut remote_datagram = None;
    let mut remote_add_at = None;
    let mut remote_add_datagram = None;
    for elapsed in 0..=80_u32 {
        for datagram in
            tick_with_talking_peer(&mut session, stream_due + elapsed).expect("stream tick")
        {
            if is_keepalive(&datagram) || is_heartbeat(&datagram) {
                continue;
            }
            let decoded = Datagram::decode(&datagram).expect("plaintext datagram");
            let record = &decoded.records()[0];
            let payload = record.payload();
            if is_chunk(&datagram) {
                assert!(
                    remote_at.is_none(),
                    "a remote change split the local chunk run at {elapsed} ms"
                );
                if local_chunks == 0 {
                    assert_eq!(
                        state_record_id(payload),
                        Some(1),
                        "the local player stream takes the first tick"
                    );
                    local_total = usize::from(record.num_chunks());
                    local_seq = state_replication_seq(payload);
                }
                local_chunks += 1;
                last_local_at = Some(elapsed);
            } else {
                let (wire_id, body) = split_payload(payload);
                if wire_id == 0xa4 {
                    assert!(remote_add_at.is_none(), "one add entry per entry");
                    assert_eq!(body, actor, "add entry names the remote actor");
                    remote_add_at = Some(elapsed);
                    remote_add_datagram = Some(datagram.clone());
                } else {
                    assert_eq!(wire_id, 0x08, "remote actor state bundle");
                    assert_eq!(
                        state_record_id(payload),
                        Some(90),
                        "the queued remote actor bundle"
                    );
                    assert_eq!(
                        remote_add_at,
                        Some(elapsed.saturating_sub(CHUNK_GAP_MS)),
                        "the add entry lands one chunk gap before record 90"
                    );
                    remote_at = Some(elapsed);
                    remote_seq = state_replication_seq(payload);
                    remote_datagram = Some(datagram.clone());
                }
            }
        }
    }

    assert!(
        local_total > 1,
        "the local player's burst is a chunked record: {local_total}"
    );
    assert_eq!(local_chunks, local_total, "the local burst finishes whole");
    let last_local_at = last_local_at.expect("a local stream chunk left");
    let remote_at = remote_at.expect("the queued remote actor left after the burst");
    assert!(
        remote_at > last_local_at,
        "the local stream has priority: local ended at {last_local_at} ms, remote left at {remote_at} ms"
    );
    assert_eq!(
        local_seq,
        Some(everfall_world::ladder::STATE_STREAM_SEQ_FLOOR)
    );
    assert_eq!(
        remote_seq,
        local_seq.map(|seq| seq + 1),
        "the local and remote state share one advancing counter"
    );
    assert_eq!(session.pending_remote_len(), 0);

    let remote_add_datagram = remote_add_datagram.expect("remote add-entry datagram");
    let (add_wire, add_body) = record_payload(&remote_add_datagram);
    assert_eq!(
        add_wire, 0xa4,
        "ClientAddEntryMsg registers the remote actor"
    );
    assert_eq!(add_body, actor);

    let remote_datagram = remote_datagram.expect("remote datagram");
    let decoded = Datagram::decode(&remote_datagram).expect("plaintext datagram");
    let payload = decoded.records()[0].payload();
    let vlq_len = 1 + payload[0].leading_ones() as usize;
    let bundle = Bundle::<RemoteActorState>::decode(&payload[vlq_len..], &sent_remote_extents())
        .expect("record 90 bundle");
    assert_eq!(
        bundle
            .components()
            .find_map(RemoteActorState::gde_metadata)
            .expect("actor id")
            .actor_id(),
        actor
    );
    assert_eq!(
        bundle
            .components()
            .find_map(RemoteActorState::alc)
            .expect("movement")
            .position(),
        (position.x, position.y)
    );
}

#[test]
fn the_local_player_state_stream_repeats_record_one_past_the_plan() {
    // The plan ends at the last rung's offset; the stream starts after it and
    // repeats every STATE_STREAM_PERIOD_MS. Measured on the reference
    // (rep.py, STATE_STREAM_PLAYER_PERIOD_S = 0.25): record 1, the local
    // player's own bundle, is what the client needs to keep simulating the
    // player and to keep its ALC "last response" stamp young.
    let clock = 0x9947_9CB9;
    let mut session = armed_session(clock);
    let last_offset = ladder()
        .records()
        .last()
        .map(everfall_world::PlannedRecord::offset_ms)
        .expect("the plan has records");

    // The plan's own state rung is ALSO record 1 (the spawn bundle), so the plan
    // and the stream are told apart by WHEN they leave, not by record id.
    let mut stream: Vec<(u32, Vec<u8>)> = Vec::new();
    let mut plan_records_seen = 0;
    // 1 ms steps: the plan spaces chunks 4 ms apart, so a coarser poll drops
    // records that were due between two ticks.
    for elapsed in 0..=last_offset + 1400 {
        for datagram in tick_with_talking_peer(&mut session, clock + elapsed).expect("tick") {
            if is_keepalive(&datagram) || is_heartbeat(&datagram) {
                continue;
            }
            if elapsed <= last_offset {
                plan_records_seen += 1;
            } else if state_record_id(
                Datagram::decode(&datagram)
                    .expect("plaintext datagram")
                    .records()[0]
                    .payload(),
            ) == Some(1)
            {
                stream.push((elapsed, datagram));
            }
        }
    }

    assert_eq!(
        plan_records_seen, 70,
        "the plan's 70 records still leave, unchanged"
    );
    assert!(
        !stream.is_empty(),
        "the local player's state keeps flowing after the plan"
    );

    let times: Vec<u32> = stream.iter().map(|(at, _)| *at).collect();
    assert_eq!(
        times[0],
        last_offset + MESSAGE_INTERVAL_MS,
        "the first streamed bundle follows the plan's last rung"
    );

    // Every send re-counters the bundle: the client's replication gate drops a
    // bundle whose counter is not strictly greater than its high-water.
    let seqs: Vec<u64> = stream
        .iter()
        .map(|(_, datagram)| {
            let decoded = Datagram::decode(datagram).expect("plaintext datagram");
            state_replication_seq(decoded.records()[0].payload()).expect("a 0x08 bundle")
        })
        .collect();
    assert!(
        seqs.windows(2).all(|pair| pair[1] > pair[0]),
        "the stream's counters only advance: {seqs:?}"
    );
    assert!(
        seqs[0] >= everfall_world::ladder::STATE_STREAM_SEQ_FLOOR,
        "the first streamed counter is past the capture's own, got {}",
        seqs[0]
    );

    // The bundle is chunked like the plan's, so it carries the same shape.
    let first = Datagram::decode(&stream[0].1).expect("plaintext datagram");
    assert_eq!(first.records().len(), 1, "one record per stream datagram");
}

/// True when the datagram is one chunk of a chunked reliable data record.
fn is_chunk(datagram: &[u8]) -> bool {
    let decoded = Datagram::decode(datagram).expect("plaintext datagram");
    decoded
        .records()
        .iter()
        .any(|record| record.channel() == 0 && record.is_reliable() && record.num_chunks() > 1)
}

/// True when the datagram is a single-record reliable data-channel record.
fn is_reliable_single_data(datagram: &[u8]) -> bool {
    let decoded = Datagram::decode(datagram).expect("plaintext datagram");
    decoded
        .records()
        .iter()
        .any(|record| record.channel() == 0 && record.is_reliable() && record.num_chunks() == 1)
}

#[test]
fn the_heartbeat_never_lands_between_the_chunks_of_a_state_burst() {
    let clock = 0x9947_9CB9;
    let mut session = armed_session(clock);
    let last_offset = ladder()
        .records()
        .last()
        .map(everfall_world::PlannedRecord::offset_ms)
        .expect("the plan has records");

    // Drain the plan at its own offsets. The keepalive opens tick 0 and the
    // heartbeat takes tick 1, so its next deadline is 1001 ms after the clock.
    for elapsed in 0..=last_offset {
        tick_with_talking_peer(&mut session, clock + elapsed).expect("tick");
    }

    // A late driver wake starts the periodic state burst at 994 ms, so the
    // 1 s heartbeat falls due at 1001 ms while the burst still has chunks left.
    let mut emitted: Vec<(u32, Vec<u8>)> = Vec::new();
    let mut waits: Vec<(u32, Option<u32>)> = Vec::new();
    for elapsed in 994..=1_050 {
        for datagram in tick_with_talking_peer(&mut session, clock + elapsed).expect("tick") {
            emitted.push((elapsed, datagram));
        }
        waits.push((elapsed, session.ladder_wait_ms(clock + elapsed)));
    }

    let chunk_positions: Vec<usize> = emitted
        .iter()
        .enumerate()
        .filter(|(_, (_, datagram))| is_chunk(datagram))
        .map(|(index, _)| index)
        .collect();
    assert!(
        chunk_positions.len() > 1,
        "the stream sends a burst of chunks: {chunk_positions:?}"
    );
    let first = chunk_positions[0];
    let last = *chunk_positions.last().expect("the burst has chunks");
    let first_decoded = Datagram::decode(&emitted[first].1).expect("plaintext datagram");
    assert_eq!(
        chunk_positions.len(),
        usize::from(first_decoded.records()[0].num_chunks()),
        "every chunk of the burst leaves in the window"
    );

    for (at, datagram) in &emitted[first..=last] {
        assert!(
            !is_reliable_single_data(datagram),
            "a reliable channel-0 record landed at {at} ms between chunks first={} last={}",
            emitted[first].0,
            emitted[last].0
        );
    }
    assert!(
        emitted[last + 1..]
            .iter()
            .any(|(_, datagram)| is_heartbeat(datagram)),
        "the postponed heartbeat leaves after the burst: {:?}",
        emitted
            .iter()
            .map(|(at, datagram)| (*at, is_heartbeat(datagram), is_chunk(datagram)))
            .collect::<Vec<_>>()
    );
    let last_at = emitted[last].0;
    let first_at = emitted[first].0;
    for (at, wait) in &waits {
        if *at >= first_at && *at < last_at {
            assert!(
                wait.is_some_and(|wait| wait > 0),
                "the due heartbeat must not report a zero wait at {at} ms while chunks remain: {wait:?}"
            );
        }
    }
    let wait_after_last = waits
        .iter()
        .find(|(at, _)| *at == last_at)
        .map(|(_, wait)| *wait)
        .expect("the last chunk's wait was recorded");
    assert_eq!(
        wait_after_last,
        Some(0),
        "the due heartbeat wakes the driver right after the last chunk"
    );
}

#[test]
fn a_heartbeat_waits_while_the_plan_is_mid_way_through_its_state_chunks() {
    let clock = 0x9947_9CB9;
    let mut session = armed_session(clock);
    let plan = ladder();
    let records = plan.records();
    let first_offset = records[0].offset_ms();
    // The second State chunk forces the plan branch of the mid-message guard:
    // the next planned record is a continuation chunk (index 1 > 0).
    let target = records
        .iter()
        .position(|record| {
            record.rung() == Rung::State && record.chunk().is_some_and(|chunk| chunk.index() == 1)
        })
        .expect("the State rung has a second chunk");
    let last_state = records
        .iter()
        .rposition(|record| record.rung() == Rung::State)
        .expect("the State rung has chunks");
    let target_gap = records[target].offset_ms() - first_offset;
    let last_state_gap = records[last_state].offset_ms() - first_offset;

    let opening = session.tick(clock).expect("tick");
    assert!(
        opening.len() == 1 && is_keepalive(&opening[0]),
        "the keepalive takes tick 0"
    );
    let ping_at = clock + 600;
    let ping = session.tick(ping_at).expect("tick");
    assert!(
        ping.len() == 1 && is_heartbeat(&ping[0]),
        "the first heartbeat takes the next tick it is given"
    );

    // The keepalive was due at +1000 ms, so ticking at `start` lets it go
    // first; the plan then starts one tick later at `start`, and its records
    // land on the offsets relative to that first record. Placing `start` so
    // the State continuation chunk is due at the second heartbeat makes the
    // heartbeat overdue while the plan is mid-message, with the state burst
    // still empty because the plan has not drained.
    let heartbeat_due = ping_at + HEARTBEAT_PERIOD_MS;
    let start = heartbeat_due - target_gap;
    let keepalive = session.tick(start).expect("tick");
    assert!(
        keepalive.len() == 1 && is_keepalive(&keepalive[0]),
        "the overdue keepalive leaves before the delayed plan"
    );

    let mut emitted: Vec<(u32, Vec<u8>)> = Vec::new();
    let mut waits: Vec<(u32, Option<u32>)> = Vec::new();
    for elapsed in 0..=last_state_gap + 1 {
        let now = start + elapsed;
        for datagram in session.tick(now).expect("tick") {
            emitted.push((elapsed, datagram));
        }
        waits.push((elapsed, session.ladder_wait_ms(now)));
    }

    let at_due: Vec<&(u32, Vec<u8>)> = emitted
        .iter()
        .filter(|(elapsed, _)| *elapsed == target_gap)
        .collect();
    assert_eq!(
        at_due.len(),
        1,
        "one datagram leaves at the second heartbeat deadline: {:?}",
        emitted.iter().map(|(at, _)| *at).collect::<Vec<_>>()
    );
    let decoded = Datagram::decode(&at_due[0].1).expect("plaintext datagram");
    assert_eq!(
        decoded.records()[0].payload(),
        records[target].payload(),
        "the due deadline sends the planned State continuation chunk, not the heartbeat"
    );
    assert!(is_chunk(&at_due[0].1), "and it is a chunk");
    assert!(
        !is_heartbeat(&at_due[0].1),
        "the overdue heartbeat does not interleave with the State chunks"
    );
    assert!(
        !emitted
            .iter()
            .any(|(elapsed, datagram)| *elapsed <= last_state_gap && is_heartbeat(datagram)),
        "the heartbeat stays out of the whole State burst"
    );
    assert!(
        emitted.iter().any(|(elapsed, datagram)| {
            *elapsed == last_state_gap + 1 && is_heartbeat(datagram)
        }),
        "the heartbeat leaves right after the last State chunk"
    );
    for (elapsed, wait) in &waits {
        if *elapsed >= target_gap && *elapsed < last_state_gap {
            assert!(
                wait.is_some_and(|wait| wait > 0),
                "the overdue heartbeat must not report a zero wait at {elapsed} ms while the plan still has State chunks: {wait:?}"
            );
        }
    }
    let wait_after_target = waits
        .iter()
        .find(|(elapsed, _)| *elapsed == target_gap)
        .map(|(_, wait)| *wait)
        .expect("the target chunk's wait was recorded");
    assert_eq!(
        wait_after_target,
        Some(CHUNK_GAP_MS),
        "the driver waits for the next chunk, not for the overdue heartbeat"
    );
}

fn periodic_selection(known: u64) -> Vec<u8> {
    use everfall_wire::Writer;
    use everfall_wire::generated::MsgObjectivesUpdateTrackedObjectives;

    let guid = 42u128.to_le_bytes();
    let mut session = RepSession::with_journal(guid, [known]);
    let plan = ladder();
    let end = plan.records().last().expect("plan").offset_ms();
    session.set_ladder(plan);
    session
        .on_app_data(&hex_bytes(CONNECT_REQUEST), 0)
        .expect("connect");
    session
        .on_app_data(&hex_bytes(V3_REGISTRATION), 0)
        .expect("register");
    for now in 0..=end {
        tick_with_talking_peer(&mut session, now).expect("entry");
    }
    let mut frame = guid.to_vec();
    frame.extend(everfall_wire::RECORD_TYPE_MARKER);
    Writer::new(&mut frame)
        .prefix_varint(u64::from(MsgObjectivesUpdateTrackedObjectives::WIRE_ID))
        .expect("type");
    MsgObjectivesUpdateTrackedObjectives {
        local_actor_id_word0: 42,
        local_facet_id: 7,
        tracked_objective_ids: vec![11, 12],
    }
    .encode(&mut frame)
    .expect("body");
    let mut payload = Vec::new();
    Writer::new(&mut payload)
        .vlq32(frame.len() as u64)
        .expect("frame");
    payload.extend(frame);
    let request = Datagram::new(
        Envelope::new(8, Compression::Plaintext),
        vec![
            MessageRecord::new(0, payload)
                .with_reliable()
                .with_reliable_sequence(9),
        ],
    )
    .encode()
    .expect("datagram");
    let report = session
        .on_app_data_reported(&request, end + 1)
        .expect("deliver");
    assert!(matches!(
        report.journal[0].as_ref().expect("decision").decision,
        Decision::Corrected(_)
    ));

    first_streamed_bundle(&mut session, end)
}

/// Drive the session until `count` complete periodic state bundles after `end`
/// are reassembled, in send order.
fn streamed_bundles_after(session: &mut RepSession, end: u32, count: usize) -> Vec<Vec<u8>> {
    let mut out = Vec::with_capacity(count);
    let mut joined = Vec::new();
    let mut remaining = 0usize;
    for now in end + 1..=end + 4_000 {
        for data in tick_with_talking_peer(session, now).expect("stream") {
            if is_keepalive(&data) || is_heartbeat(&data) {
                continue;
            }
            let datagram = Datagram::decode(&data).expect("chunk");
            let record = &datagram.records()[0];
            if joined.is_empty() {
                assert_eq!(state_record_id(record.payload()), Some(1));
                remaining = usize::from(record.num_chunks());
            }
            joined.extend_from_slice(record.payload());
            remaining -= 1;
            if remaining == 0 {
                out.push(std::mem::take(&mut joined));
                if out.len() == count {
                    return out;
                }
            }
        }
    }
    assert_eq!(out.len(), count, "captured {count} periodic bursts");
    out
}

/// Drive the session until the first chunked periodic state bundle after `end`
/// is reassembled.
fn first_streamed_bundle(session: &mut RepSession, end: u32) -> Vec<u8> {
    let mut joined = Vec::new();
    let mut remaining = 0;
    for now in end + 1..=end + 1000 {
        for data in tick_with_talking_peer(session, now).expect("stream") {
            if is_keepalive(&data) || is_heartbeat(&data) {
                continue;
            }
            let datagram = Datagram::decode(&data).expect("chunk");
            let record = &datagram.records()[0];
            if joined.is_empty() {
                assert_eq!(state_record_id(record.payload()), Some(1));
                remaining = record.num_chunks();
            }
            joined.extend(record.payload());
            remaining -= 1;
            if remaining == 0 {
                return joined;
            }
        }
    }
    joined
}

#[test]
fn a_catalog_change_replaces_only_the_tracked_member_in_the_periodic_player_bundle() {
    use everfall_wire::generated::{
        CodecObjectivesReplicatedStateEntry, CodecObjectivesTrackedObjectives,
    };
    use everfall_wire::{Bundle, FragmentExtent, LocalPlayerState, Reader};
    let mut extents: Vec<_> = state_extents()
        .into_iter()
        .map(|(key, type_index, payload_len)| FragmentExtent {
            key,
            type_index,
            payload_len,
        })
        .collect();
    let baseline =
        Bundle::<LocalPlayerState>::decode(&state_bundle_body(), &extents).expect("baseline");
    let original = baseline
        .components()
        .find_map(LocalPlayerState::objectives)
        .expect("objectives");
    // Zero changes, absent member counter, one ID and its BE value.
    extents
        .iter_mut()
        .find(|e| e.type_index == 3857)
        .expect("3857")
        .payload_len += 3 + 8;
    for known in [11, 12] {
        let bytes = periodic_selection(known);
        let mut frame = Reader::new(&bytes);
        let size = frame.prefix_varint("length").expect("length");
        assert_eq!(size, frame.remaining() as u64);
        let bundle = Bundle::<LocalPlayerState>::decode(&bytes[frame.position()..], &extents)
            .expect("state");
        let objectives = bundle
            .components()
            .find_map(LocalPlayerState::objectives)
            .expect("journal");
        let entries = &objectives.groups[0].entries;
        assert_eq!(
            entries[0],
            CodecObjectivesReplicatedStateEntry::TrackedObjectives(
                CodecObjectivesTrackedObjectives::Snapshot {
                    counter: None,
                    ids: vec![known]
                }
            )
        );
        assert_eq!(entries[1..], original.groups[0].entries);
    }
}

#[test]
fn a_real_45_byte_container_request_clears_the_next_streamed_snapshot() {
    use everfall_wire::generated::{
        CodecObjectivesReplicatedStateEntry, CodecObjectivesTrackedObjectives,
        MsgObjectivesUpdateTrackedObjectives,
    };
    use everfall_wire::{Bundle, FragmentExtent, LocalPlayerState, Reader};

    let guid: [u8; 16] = [
        0x1a, 0x95, 0x4a, 0xbc, 0x4b, 0x31, 0x85, 0xbf, 0xbe, 0x37, 0xc3, 0xd8, 0x59, 0x26, 0x18,
        0xe0,
    ];
    let mut session = RepSession::with_journal(guid, [11, 12]);
    assert_eq!(
        session.seed_tracked_objectives([11, 12]),
        Some(Decision::Accepted)
    );
    let plan = ladder();
    let end = plan.records().last().expect("plan").offset_ms();
    session.set_ladder(plan);
    session
        .on_app_data(&hex_bytes(CONNECT_REQUEST), 0)
        .expect("connect");
    session
        .on_app_data(&hex_bytes(V3_REGISTRATION), 0)
        .expect("register");
    for now in 0..=end {
        session.tick(now).expect("entry");
    }

    let request = Datagram::new(
        Envelope::new(8, Compression::Plaintext),
        vec![
            MessageRecord::new(0, hex_bytes(REAL_45_BYTE_TRACKING_PAYLOAD))
                .with_reliable()
                .with_reliable_sequence(9),
        ],
    )
    .encode()
    .expect("datagram");
    let report = session
        .on_app_data_reported(&request, end + 1)
        .expect("deliver");
    let decision = report.journal[0].as_ref().expect("decision");
    assert_eq!(decision.card, MsgObjectivesUpdateTrackedObjectives::UID);
    assert_eq!(decision.facet_id, 0x180f_8d4e_5736_97c6);
    assert_eq!(decision.actor.word0(), 0xbf85_314b_bc4a_951a);
    assert_eq!(decision.decision, Decision::Accepted);
    assert_eq!(session.tracked_objectives().expect("state").count(), 0);

    let mut extents: Vec<_> = state_extents()
        .into_iter()
        .map(|(key, type_index, payload_len)| FragmentExtent {
            key,
            type_index,
            payload_len,
        })
        .collect();
    // Zero count: change count 0, absent counter, and an empty ID list.
    extents
        .iter_mut()
        .find(|extent| extent.type_index == 3857)
        .expect("3857")
        .payload_len += 3;
    let bytes = first_streamed_bundle(&mut session, end);
    let mut frame = Reader::new(&bytes);
    let size = frame.prefix_varint("length").expect("length");
    assert_eq!(size, frame.remaining() as u64);
    let bundle =
        Bundle::<LocalPlayerState>::decode(&bytes[frame.position()..], &extents).expect("state");
    let objectives = bundle
        .components()
        .find_map(LocalPlayerState::objectives)
        .expect("objectives");
    let entries = &objectives.groups[0].entries;
    assert_eq!(
        entries[0],
        CodecObjectivesReplicatedStateEntry::TrackedObjectives(
            CodecObjectivesTrackedObjectives::Snapshot {
                counter: None,
                ids: vec![]
            }
        )
    );
}

#[test]
fn the_periodic_state_stream_carries_the_seeded_selection_without_a_client_request() {
    use everfall_wire::generated::{
        CodecObjectivesReplicatedStateEntry, CodecObjectivesTrackedObjectives,
    };
    use everfall_wire::{Bundle, FragmentExtent, LocalPlayerState, Reader};
    let mut extents: Vec<_> = state_extents()
        .into_iter()
        .map(|(key, type_index, payload_len)| FragmentExtent {
            key,
            type_index,
            payload_len,
        })
        .collect();
    let baseline_extents = extents.clone();
    let baseline =
        Bundle::<LocalPlayerState>::decode(&state_bundle_body(), &extents).expect("baseline");
    let original = baseline
        .components()
        .find_map(LocalPlayerState::objectives)
        .expect("objectives");
    let plan = ladder();
    let plan_state = plan.rung_payload(Rung::State);

    // Two IDs: zero changes, absent member counter, count 2 and two BE values.
    extents
        .iter_mut()
        .find(|extent| extent.type_index == 3857)
        .expect("3857")
        .payload_len += 3 + 8 * 2;

    let guid = 42u128.to_le_bytes();
    let mut session = RepSession::with_journal(guid, [11, 12]);
    assert_eq!(
        session.seed_tracked_objectives([11, 12]),
        Some(Decision::Accepted)
    );
    let end = plan.records().last().expect("plan").offset_ms();
    session.set_ladder(plan);
    session
        .on_app_data(&hex_bytes(CONNECT_REQUEST), 0)
        .expect("connect");
    session
        .on_app_data(&hex_bytes(V3_REGISTRATION), 0)
        .expect("register");
    for now in 0..=end {
        tick_with_talking_peer(&mut session, now).expect("entry");
    }
    let bytes = first_streamed_bundle(&mut session, end);
    let mut frame = Reader::new(&bytes);
    let size = frame.prefix_varint("length").expect("length");
    assert_eq!(size, frame.remaining() as u64);
    let bundle =
        Bundle::<LocalPlayerState>::decode(&bytes[frame.position()..], &extents).expect("state");
    let objectives = bundle
        .components()
        .find_map(LocalPlayerState::objectives)
        .expect("objectives");
    let entries = &objectives.groups[0].entries;
    assert_eq!(
        entries[0],
        CodecObjectivesReplicatedStateEntry::TrackedObjectives(
            CodecObjectivesTrackedObjectives::Snapshot {
                counter: None,
                ids: vec![11, 12]
            }
        )
    );
    assert_eq!(entries[1..], original.groups[0].entries);

    // The plan's already-framed State rung keeps the captured baseline.
    let mut plan_frame = Reader::new(&plan_state);
    plan_frame.prefix_varint("length").expect("length");
    let plan_bundle =
        Bundle::<LocalPlayerState>::decode(&plan_state[plan_frame.position()..], &baseline_extents)
            .expect("plan state");
    let plan_objectives = plan_bundle
        .components()
        .find_map(LocalPlayerState::objectives)
        .expect("plan objectives");
    assert_eq!(
        plan_objectives.groups[0].entries, original.groups[0].entries,
        "seeding does not touch the entry ladder"
    );
}

fn fragment_extents() -> Vec<everfall_wire::FragmentExtent> {
    state_extents()
        .into_iter()
        .map(
            |(key, type_index, payload_len)| everfall_wire::FragmentExtent {
                key,
                type_index,
                payload_len,
            },
        )
        .collect()
}

/// Drive a fresh session through the plan and capture the next periodic bursts.
fn bursts_after_entry(session: &mut RepSession, plan: PostV3Ladder, count: usize) -> Vec<Vec<u8>> {
    let end = plan.records().last().expect("plan").offset_ms();
    session.set_ladder(plan);
    session
        .on_app_data(&hex_bytes(CONNECT_REQUEST), 0)
        .expect("connect");
    session
        .on_app_data(&hex_bytes(V3_REGISTRATION), 0)
        .expect("register");
    for now in 0..=end {
        tick_with_talking_peer(&mut *session, now).expect("entry");
    }
    streamed_bundles_after(session, end, count)
}

#[test]
fn the_periodic_state_stream_rotates_the_four_variants_in_the_reference_order() {
    use everfall_wire::{Bundle, LocalPlayerState, Reader};

    let mut session = RepSession::new();
    let bursts = bursts_after_entry(&mut session, ladder(), 6);
    let sources = state_bundle_bodies();
    let extents = fragment_extents();
    let order = [0usize, 1, 2, 3, 0, 1];

    let mut seqs = Vec::new();
    for (burst_index, payload) in bursts.iter().enumerate() {
        let variant = order[burst_index];
        let mut frame = Reader::new(payload);
        let size = frame.prefix_varint("length").expect("length");
        assert_eq!(size, frame.remaining() as u64);
        let inner = &payload[frame.position()..];
        let bundle = Bundle::<LocalPlayerState>::decode(inner, &extents).expect("burst decodes");
        let seq = bundle.replication_seq();
        assert_eq!(
            seq,
            everfall_world::ladder::STATE_STREAM_SEQ_FLOOR + burst_index as u64
        );
        seqs.push(seq);

        let source = Bundle::<LocalPlayerState>::decode(&sources[variant], &extents)
            .expect("captured variant decodes");
        let expected = source.with_replication_seq(seq).encode().expect("encodes");
        assert_eq!(
            inner, expected,
            "burst {burst_index} preserves source variant {variant} byte for byte"
        );

        assert_eq!(
            payload.len(),
            7_170,
            "every variant keeps the same record payload length"
        );
        assert_eq!(payload.len() % 1_100, 570, "last chunk payload");
    }
    assert!(seqs.windows(2).all(|pair| pair[1] > pair[0]));

    let encode_at = |variant: usize, seq: u64| {
        Bundle::<LocalPlayerState>::decode(&sources[variant], &extents)
            .expect("captured variant decodes")
            .with_replication_seq(seq)
            .encode()
            .expect("encodes")
    };
    let b98 = encode_at(0, 0x80);
    let b9a = encode_at(1, 0x80);
    let b9c = encode_at(2, 0x80);
    let b9e = encode_at(3, 0x80);
    assert_eq!(b98, b9a);
    assert_eq!(b98, b9c);
    let differing: Vec<usize> = (0..b98.len()).filter(|&i| b98[i] != b9e[i]).collect();
    assert_eq!(
        differing,
        vec![5_359, 5_360, 5_361],
        "only the 3-byte ALC fragment key16/type11 payload distinguishes 0x98 from 0x9e"
    );
}

/// What one record tells an observer about the actors its client draws.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Drawn {
    Add([u8; 16]),
    Remove([u8; 16]),
    /// A state bundle: the interest ids it stops, and its first record id.
    State(Vec<u16>, u8),
}

/// Tick `session` over `clock`, without the resends of records already seen.
fn drawn(session: &mut RepSession, clock: core::ops::Range<u32>) -> Vec<Drawn> {
    let mut seen: Vec<Vec<u8>> = Vec::new();
    let mut out = Vec::new();
    for now in clock {
        for datagram in tick_with_talking_peer(&mut *session, now).expect("tick") {
            let decoded = Datagram::decode(&datagram).expect("plaintext");
            for record in decoded.records() {
                let payload = record.payload();
                let Some(first) = payload.first() else {
                    continue;
                };
                let vlq_len = 1 + first.leading_ones() as usize;
                let Some([0, 1, wire, ..]) = payload.get(vlq_len..) else {
                    continue;
                };
                if seen.iter().any(|old| old == payload) {
                    continue;
                }
                if *wire == 0x08 {
                    let mut reader = everfall_wire::Reader::new(&payload[vlq_len + 3..]);
                    reader.u8("sequence present").expect("head");
                    reader.prefix_varint("replication_seq").expect("seq");
                    reader.take("flags", 4).expect("flags");
                    let stop_count = reader.u8("stop_count").expect("stops");
                    assert_eq!(reader.u8("interest_ids").expect("total"), stop_count);
                    let stops = (0..stop_count)
                        .map(|_| reader.u16be("interest_ids").expect("id"))
                        .collect();
                    reader.prefix_varint("payload_len").expect("length");
                    out.push(Drawn::State(stops, reader.u8("record_id").expect("record")));
                } else if payload.len() == vlq_len + 4 + 16 {
                    let (wire, actor) = split_payload(payload);
                    let actor: [u8; 16] = actor.try_into().expect("actor id");
                    match wire {
                        0xa4 => out.push(Drawn::Add(actor)),
                        0xa8 => out.push(Drawn::Remove(actor)),
                        _ => continue,
                    }
                } else {
                    continue;
                }
                seen.push(payload.to_vec());
            }
        }
    }
    out
}

#[test]
fn an_actor_that_leaves_is_stopped_alone_even_while_the_observer_walks() {
    let guid = 42u128.to_le_bytes();
    let mut session = RepSession::with_journal(guid, [11, 12]);
    let plan = ladder();
    let start = plan.records().last().expect("plan").offset_ms() + 1;
    bursts_after_entry(&mut session, plan, 1);
    let start = start + 5_000;
    session.set_player_state_flowing(false, start);
    drawn(&mut session, start..start + 200);

    let present = |actor, at_ms| RemoteActorChange::Present {
        actor,
        player: player(),
        position: PlanarPoint::new(9342.75, 2787.5),
        height: 87.5,
        pose: standing(0),
        at_ms,
    };
    let (a, b, c) = ([0xAA; 16], [0xBB; 16], [0xCC; 16]);
    session.queue_remote_change(present(a, start + 200));
    session.queue_remote_change(present(b, start + 200));
    let enter = drawn(&mut session, start + 200..start + 300);
    assert_eq!(
        enter,
        [
            Drawn::Add(a),
            Drawn::State(vec![], 90),
            Drawn::Add(b),
            Drawn::State(vec![], 91),
        ],
        "each actor has a slot of its own"
    );

    session.queue_remote_change(RemoteActorChange::Absent { actor: a });
    let leave = drawn(&mut session, start + 300..start + 1_000);
    assert_eq!(
        leave[..2],
        [Drawn::State(vec![90], 1), Drawn::Remove(a)],
        "the stop travels with the observer's own record, before the removal"
    );
    assert!(leave.len() > 2, "B is still refreshed");
    assert!(
        leave[2..]
            .iter()
            .all(|event| *event == Drawn::State(vec![], 91)),
        "nothing draws A again: {leave:?}"
    );

    session.queue_remote_change(present(c, start + 1_000));
    let next = drawn(&mut session, start + 1_000..start + 1_100);
    assert!(next.contains(&Drawn::Add(c)));
    assert!(
        next.contains(&Drawn::State(vec![], 90)),
        "a free slot is used again: {next:?}"
    );
}

#[test]
fn the_seeded_tracked_selection_reaches_all_four_rotating_bundles() {
    use everfall_wire::generated::{
        CodecObjectivesReplicatedStateEntry, CodecObjectivesTrackedObjectives,
    };
    use everfall_wire::{Bundle, LocalPlayerState, Reader};

    let guid = 42u128.to_le_bytes();
    let mut session = RepSession::with_journal(guid, [11, 12]);
    assert_eq!(
        session.seed_tracked_objectives([11, 12]),
        Some(Decision::Accepted)
    );
    let bursts = bursts_after_entry(&mut session, ladder(), 5);
    let sources = state_bundle_bodies();
    let baseline_extents = fragment_extents();
    let mut tracked_extents = baseline_extents.clone();
    tracked_extents
        .iter_mut()
        .find(|extent| extent.type_index == 3857)
        .expect("3857")
        .payload_len += 3 + 8 * 2;

    let original: Vec<_> = Bundle::<LocalPlayerState>::decode(&sources[3], &baseline_extents)
        .expect("baseline")
        .components()
        .find_map(LocalPlayerState::objectives)
        .expect("objectives")
        .groups[0]
        .entries
        .clone();
    let alc_of = |bundle: &Bundle<LocalPlayerState>| {
        bundle
            .components()
            .find_map(LocalPlayerState::alc)
            .cloned()
            .expect("ALC component")
    };
    let order = [0usize, 1, 2, 3, 0];
    for (burst_index, payload) in bursts.iter().enumerate() {
        let variant = order[burst_index];
        let mut frame = Reader::new(payload);
        let size = frame.prefix_varint("length").expect("length");
        assert_eq!(size, frame.remaining() as u64);
        let bundle =
            Bundle::<LocalPlayerState>::decode(&payload[frame.position()..], &tracked_extents)
                .expect("tracked burst decodes");
        assert_eq!(
            bundle.replication_seq(),
            everfall_world::ladder::STATE_STREAM_SEQ_FLOOR + burst_index as u64
        );
        let objectives = bundle
            .components()
            .find_map(LocalPlayerState::objectives)
            .expect("objectives");
        let entries = &objectives.groups[0].entries;
        assert_eq!(
            entries[0],
            CodecObjectivesReplicatedStateEntry::TrackedObjectives(
                CodecObjectivesTrackedObjectives::Snapshot {
                    counter: None,
                    ids: vec![11, 12]
                }
            ),
            "burst {burst_index} (variant {variant}) carries the tracked replacement"
        );
        assert_eq!(entries[1..], original[..]);

        let source = Bundle::<LocalPlayerState>::decode(&sources[variant], &baseline_extents)
            .expect("captured variant");
        assert_eq!(
            alc_of(&bundle),
            alc_of(&source),
            "burst {burst_index} keeps variant {variant}'s own ALC bytes"
        );
        assert_eq!(
            payload.len(),
            7_170 + 3 + 8 * 2,
            "tracked snapshot adds the same geometry to every variant"
        );
    }
}

#[test]
fn tracked_objective_counts_keep_the_same_last_datagram_size_for_every_variant() {
    use everfall_world::ladder::build_datagram;

    let cases: [(Option<usize>, usize); 5] = [
        (None, 584),
        (Some(0), 587),
        (Some(1), 595),
        (Some(5), 627),
        (Some(6), 635),
    ];
    for (selected, expected_datagram_len) in cases {
        let mut plan = ladder();
        if let Some(count) = selected {
            plan.set_tracked_objectives((0..count as u64).collect())
                .expect("selection fits");
        }
        for burst in 0..4 {
            let chunks = plan.state_stream_chunks().expect("burst");
            assert_eq!(chunks.len(), 7, "every variant is seven chunks");
            let (payload, chunk) = chunks.last().expect("last chunk");
            let last = chunk.expect("last chunk is chunked");
            assert_eq!((last.index(), last.count()), (6, 7));
            let datagram = build_datagram(payload, Some(last), 1, 1, 1).expect("frames");
            assert_eq!(
                datagram.len(),
                expected_datagram_len,
                "selection {selected:?}, burst {burst} (variant {})",
                burst % 4
            );
        }
    }
}

#[test]
fn a_malformed_state_variant_names_its_index() {
    let mut states = state_bundle_bodies();
    states[1].pop();
    let error = ladder_result_from_states(captured_actor_guid(), &states)
        .expect_err("a truncated 0x9a variant must fail");
    assert!(
        matches!(error, LadderError::StateBundle { index: 1, .. }),
        "got {error:?}"
    );
    assert!(
        error.to_string().contains("state bundle variant 1"),
        "the message names the variant: {error}"
    );
}

fn record_bodies(plan: &PostV3Ladder, rung: Rung) -> Vec<(u32, Vec<u8>)> {
    plan.records()
        .iter()
        .enumerate()
        .filter(|(_, record)| record.rung() == rung)
        .map(|(index, _)| record_payload(&build(plan, index)))
        .collect()
}

#[test]
fn the_new_rungs_reencode_their_generated_cards_and_carry_the_actor() {
    let actor = captured_actor_guid();
    let plan = ladder();

    let time_records = record_bodies(&plan, Rung::TimeSynch);
    assert_eq!(time_records.len(), 1);
    let (wire_id, time_body) = &time_records[0];
    assert_eq!(*wire_id, TIME_SYNCH_WIRE_ID);
    assert_eq!(time_body, &wire_body(TIME_SYNCH_WIRE_ID));
    let time_card = MsgTimeSynch0x14f::decode(time_body).expect("0x14f card decodes");
    let mut re_encoded = Vec::new();
    time_card
        .encode(&mut re_encoded)
        .expect("0x14f card encodes");
    assert_eq!(re_encoded, *time_body);
    assert_eq!(time_card.world_time_ns, 0x0b88_8d68_8141_abb4);

    let grid_records = record_bodies(&plan, Rung::GridTracking);
    assert_eq!(grid_records.len(), 1);
    let (wire_id, grid_body) = &grid_records[0];
    assert_eq!(*wire_id, GRID_TRACKING_WIRE_ID);
    let grid_card = MsgGridTrackingUpdatePhasing::decode(grid_body).expect("0x18a6 card decodes");
    let mut word = [0_u8; 8];
    word.copy_from_slice(&actor[..8]);
    assert_eq!(grid_card.local_actor_id_word0, u64::from_le_bytes(word));
    assert_eq!(grid_card.local_facet_id, 0xf8cb_ed57_c68b_18f4);
    assert_eq!(grid_card.sequence_counter, 1);
    assert_eq!(grid_card.tail_discriminator, 2);
    let mut re_encoded = Vec::new();
    grid_card
        .encode(&mut re_encoded)
        .expect("0x18a6 card encodes");
    assert_eq!(re_encoded, *grid_body);
    let captured_grid = wire_body(GRID_TRACKING_WIRE_ID);
    let changed: Vec<usize> = (0..grid_body.len())
        .filter(|&index| grid_body[index] != captured_grid[index])
        .collect();
    assert_eq!(
        changed,
        vec![grid_body.len() - 1],
        "only the counter moves from the captured second instance"
    );
    assert_eq!(grid_body[grid_body.len() - 1], 1);

    let add_records = record_bodies(&plan, Rung::ClientAddEntry);
    assert_eq!(add_records.len(), 2, "0xa4 is sent twice");
    for (wire_id, add_body) in add_records {
        assert_eq!(wire_id, CLIENT_ADD_ENTRY_WIRE_ID);
        assert_eq!(add_body, actor.to_vec());
        let card = MsgClientAddEntry::decode(&add_body).expect("0xa4 card decodes");
        let mut re_encoded = Vec::new();
        card.encode(&mut re_encoded).expect("0xa4 card encodes");
        assert_eq!(re_encoded, add_body);
    }
}

#[test]
fn an_unsealed_spawn_and_invalid_identity_fail_closed() {
    let actor = [0xab_u8; 16];
    let character = [0x11_u8; 16];
    let mut plan = ladder_with_actor(actor);
    let spawn_index = plan
        .records()
        .iter()
        .position(|record| record.rung() == Rung::Spawn)
        .expect("the spawn is planned");
    assert_eq!(
        plan.datagram(spawn_index, 1, 1, 1),
        Err(LadderError::UnsealedSpawn),
        "an unsealed spawn is never framed"
    );
    assert!(matches!(
        plan.seal_spawn_identity([0_u8; 16], actor),
        Err(LadderError::SpawnIdentity {
            field: "local_player_uuid"
        })
    ));
    assert!(matches!(
        plan.seal_spawn_identity(character, [0_u8; 16]),
        Err(LadderError::SpawnIdentity { field: "actor_id" })
    ));
    assert!(!plan.spawn_sealed());
    assert_eq!(
        plan.datagram(spawn_index, 1, 1, 1),
        Err(LadderError::UnsealedSpawn)
    );
}

#[test]
fn sealing_the_spawn_places_identity_at_measured_offsets() {
    let actor = [0xab_u8; 16];
    let character = [0x11_u8; 16];
    let mut plan = ladder_with_actor(actor);

    let add = record_bodies(&plan, Rung::ClientAddEntry);
    assert_eq!(add[0].1, actor.to_vec(), "0xa4 carries the session actor");
    let grid = record_bodies(&plan, Rung::GridTracking);
    let grid_card = MsgGridTrackingUpdatePhasing::decode(&grid[0].1).expect("0x18a6 card decodes");
    let mut actor_word = [0_u8; 8];
    actor_word.copy_from_slice(&actor[..8]);
    assert_eq!(
        grid_card.local_actor_id_word0,
        u64::from_le_bytes(actor_word),
        "0x18a6 head names the same session actor"
    );

    let spawn_index = plan
        .records()
        .iter()
        .position(|record| record.rung() == Rung::Spawn)
        .expect("the spawn is planned");
    plan.seal_spawn_identity(character, actor)
        .expect("the spawn seals");
    assert!(plan.spawn_sealed());

    let spawn_records: Vec<_> = plan
        .records()
        .iter()
        .filter(|record| record.rung() == Rung::Spawn)
        .collect();
    assert_eq!(spawn_records.len(), 43);
    for (index, record) in spawn_records.iter().enumerate() {
        let chunk = record.chunk().expect("spawn chunk metadata");
        assert_eq!(chunk.index(), index);
        assert_eq!(chunk.count(), 43);
        let expected_len = if index == 42 { 210 } else { 1_100 };
        assert_eq!(record.payload().len(), expected_len);
        if index > 0 {
            assert_eq!(
                record.offset_ms() - spawn_records[index - 1].offset_ms(),
                CHUNK_GAP_MS
            );
        }
    }

    let payload = plan.rung_payload(Rung::Spawn);
    assert_eq!(payload.len(), 3 + 46_407);
    let vlq_len = 1 + payload[0].leading_ones() as usize;
    assert_eq!(vlq_len, 3, "VLQ32(46407) is three bytes");
    let inner = &payload[vlq_len..];
    assert_eq!(inner.len(), 46_407);
    assert_eq!(&inner[..3], &[0x00, 0x01, SPAWN_WIRE_ID as u8]);
    assert_eq!(&inner[3 + 11_794..3 + 11_810], &character);
    assert_eq!(&inner[3 + 29_742..3 + 29_758], &actor);

    let template = spawn_baseline();
    let changed: Vec<usize> = (0..template.len())
        .filter(|&index| inner[index] != template[index])
        .collect();
    let mut expected: Vec<usize> = (3 + 11_794..3 + 11_810)
        .chain(3 + 29_742..3 + 29_758)
        .collect();
    expected.sort_unstable();
    assert_eq!(changed, expected, "only the two identity spans change");

    let decoded = Bundle::<SpawnBaselineState>::decode(inner, &SPAWN_BASELINE_EXTENTS)
        .expect("spawn decodes");
    assert_eq!(
        decoded
            .components()
            .find_map(SpawnBaselineState::player)
            .expect("player component")
            .local_player_uuid(),
        character
    );
    assert_eq!(
        decoded
            .components()
            .find_map(SpawnBaselineState::gde_metadata)
            .expect("gde metadata component")
            .actor_id(),
        actor
    );
    assert_eq!(decoded.encode().expect("re-encode"), inner);

    let datagram = plan
        .datagram(spawn_index, 1, 1, 1)
        .expect("the sealed spawn frames");
    let decoded = Datagram::decode(&datagram).expect("plaintext datagram");
    assert_eq!(decoded.records()[0].num_chunks(), 43);
    assert_eq!(decoded.records()[0].payload().len(), 1_100, "first chunk");
    assert_eq!(
        decoded.records()[0].payload(),
        spawn_records[0].payload(),
        "first spawn chunk is the sealed slice"
    );
}

/// The spawn payload's inner body length, with its VLQ32 length prefix stripped.
fn sealed_spawn_inner_len(plan: &PostV3Ladder) -> usize {
    let payload = plan.rung_payload(Rung::Spawn);
    let vlq_len = 1 + payload[0].leading_ones() as usize;
    payload.len() - vlq_len
}

#[test]
fn a_wardrobe_outfit_of_a_different_length_decodes_from_the_sealed_spawn() {
    let actor = [0x88_u8; 16];
    let character = [0x99_u8; 16];

    let mut baseline = ladder_with_actor(actor);
    baseline
        .seal_spawn_identity(character, actor)
        .expect("the baseline spawn seals");
    let baseline_inner_len = sealed_spawn_inner_len(&baseline);

    let mut plan = ladder_with_actor(actor);
    let mut outfit = plan.captured_outfit().expect("the captured outfit decodes");
    let captured_len = outfit.len();
    outfit.pop().expect("the captured outfit wears something");
    assert_ne!(
        outfit.len(),
        captured_len,
        "the wardrobe outfit is a different length"
    );
    // The paperdoll groups visible items (clothes, weapons, shield) before hidden
    // ones, each ascending by slot, once Inventory's slot-keyed map round-trips
    // through it; sort the same way to compare against the decoded result.
    outfit.sort_by_key(|stack| (!stack.is_visible(), stack.slot));

    let backpack = plan
        .captured_backpack()
        .expect("the captured backpack decodes");
    let worn: BTreeMap<u32, Stored> = outfit
        .iter()
        .map(|stack| {
            (
                stack.slot,
                Stored {
                    item: stack.item.clone(),
                    fits: vec![stack.slot],
                    takes_shield: false,
                    weapon_kind: WeaponKind::Unarmed,
                    weight_tenths: 0,
                },
            )
        })
        .collect();
    let backpack: BTreeMap<u16, Stored> = backpack
        .iter()
        .filter_map(|item| {
            item.place.map(|place| {
                (
                    place,
                    Stored {
                        item: item.clone(),
                        fits: Vec::new(),
                        takes_shield: false,
                        weapon_kind: WeaponKind::Unarmed,
                        weight_tenths: 0,
                    },
                )
            })
        })
        .collect();
    let mut wardrobe = Wardrobe::default();
    wardrobe.insert(character, Inventory::new(worn, backpack, CAPTURED_CHANGE));
    plan.set_wardrobe(Arc::new(wardrobe));
    plan.seal_spawn_identity(character, actor)
        .expect("the spawn seals with the wardrobe outfit");

    let payload = plan.rung_payload(Rung::Spawn);
    let vlq_len = 1 + payload[0].leading_ones() as usize;
    let inner = &payload[vlq_len..];
    assert_ne!(
        inner.len(),
        baseline_inner_len,
        "a shorter outfit changes the spawn record's length"
    );

    // Only the paperdoll fragment's width changed; carry that difference into its extent
    // so the decoder's strict width check matches the re-sealed bytes.
    let width_delta = inner.len().cast_signed() - baseline_inner_len.cast_signed();
    let mut extents = SPAWN_BASELINE_EXTENTS.to_vec();
    for extent in &mut extents {
        if extent.type_index == 3183 {
            extent.payload_len = extent.payload_len.wrapping_add_signed(width_delta);
        }
    }
    let bundle = Bundle::<SpawnBaselineState>::decode(inner, &extents)
        .expect("the re-sealed spawn still decodes");
    assert_eq!(
        bundle.worn().expect("the paperdoll decodes"),
        outfit,
        "the sealed spawn wears the wardrobe outfit, not the captured one"
    );
}

fn synthetic_registration_payload(signature: &str, character_id: &str) -> Vec<u8> {
    let mut out = vec![0_u8; 32];
    out[24..27].copy_from_slice(&[0x00, 0x01, 0x13]);
    for (tag, text) in [
        (4_u32, "6033"),
        (3, "460"),
        (2, "1"),
        (1, "Javelin"),
        (5, "6024067"),
        (0, "[RETAIL]"),
    ] {
        out.extend_from_slice(&tag.to_be_bytes());
        out.push(text.len() as u8);
        out.extend_from_slice(text.as_bytes());
    }
    out.push(0);
    for text in [
        signature,
        "127.0.0.1:9000",
        "00000000-0000-4000-8000-000000000004",
        character_id,
    ] {
        out.push(text.len() as u8);
        out.extend_from_slice(text.as_bytes());
    }
    out.extend_from_slice(b"rest of the request is not read");
    out
}

#[test]
fn a_registration_without_a_valid_character_uuid_fails_closed_before_the_spawn() {
    let payload =
        synthetic_registration_payload("sig:14ebb013-eba6-473e-88e4-85f6d45a63d0", "not-a-uuid");
    let datagram = Datagram::new(
        Envelope::new(7, Compression::Plaintext),
        vec![MessageRecord::new(0, payload).with_reliable()],
    )
    .encode()
    .expect("the synthetic V3 encodes");
    let mut session = RepSession::new();
    session.set_ladder(ladder());
    let answer = session
        .on_app_data_reported(&datagram, 0)
        .expect("a bad character id is not a server error");
    assert!(answer.replies.is_empty(), "no 0x3 is sent without identity");
    assert!(matches!(
        answer.parse_error,
        Some(RepParseError::Registration(_))
    ));
    assert!(!session.v3_responded());
    assert!(
        session.tick(0).expect("tick").is_empty(),
        "no armed ladder and no spawn without a V3 answer"
    );
    assert!(
        session
            .tick(1_000)
            .expect("tick")
            .iter()
            .all(|datagram| !is_chunk(datagram)),
        "no spawn chunk leaves after a rejected registration"
    );
}

#[test]
fn the_heartbeat_never_lands_between_the_43_spawn_chunks() {
    let clock = 0x9947_9CB9;
    let mut session = armed_session(clock);
    let plan = ladder();
    let records = plan.records();
    let first_offset = records[0].offset_ms();
    let spawn_offsets: Vec<u32> = records
        .iter()
        .filter(|record| record.rung() == Rung::Spawn)
        .map(everfall_world::PlannedRecord::offset_ms)
        .collect();
    assert_eq!(spawn_offsets.len(), 43);
    let first_spawn_gap = spawn_offsets[0] - first_offset;
    let last_spawn_gap = *spawn_offsets.last().expect("spawn offsets") - first_offset;
    let target_gap = spawn_offsets[1] - first_offset;

    let opening = session.tick(clock).expect("tick");
    assert!(
        opening.len() == 1 && is_keepalive(&opening[0]),
        "the keepalive takes tick 0"
    );
    let ping_at = clock + 600;
    let ping = session.tick(ping_at).expect("tick");
    assert!(
        ping.len() == 1 && is_heartbeat(&ping[0]),
        "the first heartbeat takes the next tick it is given"
    );
    let heartbeat_due = ping_at + HEARTBEAT_PERIOD_MS;
    let start = heartbeat_due - target_gap;
    assert!(
        start >= clock + 1_000,
        "the keepalive is already due at start"
    );
    let keepalive = session.tick(start).expect("tick");
    assert!(
        keepalive.len() == 1 && is_keepalive(&keepalive[0]),
        "the overdue keepalive leaves before the delayed plan"
    );

    let mut emitted: Vec<(u32, Vec<u8>)> = Vec::new();
    for elapsed in 0..=last_spawn_gap + 1 {
        for datagram in session.tick(start + elapsed).expect("tick") {
            emitted.push((elapsed, datagram));
        }
    }
    let window: Vec<&(u32, Vec<u8>)> = emitted
        .iter()
        .filter(|(elapsed, _)| *elapsed >= first_spawn_gap && *elapsed <= last_spawn_gap)
        .collect();
    assert_eq!(
        window.len(),
        43,
        "every spawn chunk leaves once in its burst: {:?}",
        emitted.iter().map(|(at, _)| *at).collect::<Vec<_>>()
    );
    for (elapsed, datagram) in window {
        assert!(
            is_chunk(datagram),
            "only a spawn chunk leaves at {elapsed} ms"
        );
        assert!(
            !is_heartbeat(datagram),
            "no heartbeat inside the spawn burst"
        );
        assert!(
            !is_reliable_single_data(datagram),
            "no single record lands inside the spawn burst at {elapsed} ms"
        );
        let decoded = Datagram::decode(datagram).expect("plaintext datagram");
        assert_eq!(decoded.records()[0].num_chunks(), 43);
    }
    assert!(
        emitted
            .iter()
            .any(|(elapsed, datagram)| *elapsed == last_spawn_gap + 1 && is_heartbeat(datagram)),
        "the postponed heartbeat leaves right after the last spawn chunk"
    );
    assert!(
        emitted
            .iter()
            .all(|(elapsed, datagram)| !(*elapsed <= last_spawn_gap && is_heartbeat(datagram))),
        "the heartbeat stays out of the whole plan up to the spawn burst"
    );
}

const TIME_REPLY_ACTOR_WORD0: u64 = 0xbf85_314b_bc4a_951a;
const TIME_REPLY_TIME_OF_DAY: u64 = 830_808_248_302_084_279;
const LIVE_TIME_FACET_ID: u64 = 0x93a3_e477_cb5f_d51e;

#[derive(Clone, Copy)]
enum BurstResends {
    Due,
    Acknowledged,
}

#[derive(Debug)]
struct BurstRun {
    session: RepSession,
    emitted: Vec<(u32, Vec<u8>)>,
    waits: Vec<(u32, Option<u32>)>,
    chunk_positions: Vec<usize>,
    last_chunk_at: u32,
    after: u32,
    post_burst_resends: Vec<Vec<u8>>,
    sent_payloads: std::collections::HashMap<u16, Vec<u8>>,
}

fn drain_plan_recording_payloads(
    session: &mut RepSession,
    clock: u32,
    last_offset: u32,
) -> std::collections::HashMap<u16, Vec<u8>> {
    let mut sent_payloads = std::collections::HashMap::new();
    for elapsed in 0..=last_offset {
        for datagram in tick_with_talking_peer(&mut *session, clock + elapsed).expect("tick") {
            let decoded = Datagram::decode(&datagram).expect("plaintext datagram");
            let record = &decoded.records()[0];
            if record.channel() == 0 && record.is_reliable() {
                sent_payloads.insert(record.reliable_sequence(), record.payload().to_vec());
            }
        }
    }
    sent_payloads
}

fn inject_time_sync_between_chunks(session: &mut RepSession, now: u32) -> Vec<Vec<u8>> {
    let replies = session
        .on_app_data(&live_time_sync(30), now)
        .expect("the time sync is read");
    for reply in &replies {
        assert!(
            !is_reliable_single_data(reply),
            "the time sync's own ACK is not a reliable channel-0 data record"
        );
    }
    assert_eq!(session.time_facet(), Some(LIVE_TIME_FACET_ID));
    assert!(
        session
            .answer_time(TIME_REPLY_ACTOR_WORD0, TIME_REPLY_TIME_OF_DAY, now)
            .expect("the time reply is built and deferred")
            .is_empty(),
        "the 0x1096/0x1097 replies wait for the burst to end"
    );
    assert!(
        session.resend_due(now).expect("resend waits").is_empty(),
        "overdue resends wait for the burst to end"
    );
    replies
}

fn acknowledge_in_flight(session: &mut RepSession, emitted: &[(u32, Vec<u8>)], now: u32) {
    let max_envelope = emitted
        .iter()
        .map(|(_, datagram)| envelope(datagram))
        .max()
        .expect("the burst sent a datagram");
    let ack = client_acks(max_envelope.wrapping_add(1), 0, max_envelope);
    assert!(
        session
            .on_app_data(&ack, now)
            .expect("the client ACK is read")
            .is_empty(),
        "an ACK-only datagram needs no carrier reply"
    );
    assert_eq!(
        session.in_flight(),
        0,
        "the ACK settles every record sent before the last chunk"
    );
}

fn drive_state_burst_with_live_time_sync(clock: u32, resends: BurstResends) -> BurstRun {
    let mut session = armed_session(clock);
    let last_offset = ladder()
        .records()
        .last()
        .map(everfall_world::PlannedRecord::offset_ms)
        .expect("the plan has records");
    let sent_payloads = drain_plan_recording_payloads(&mut session, clock, last_offset);
    let mut emitted: Vec<(u32, Vec<u8>)> = Vec::new();
    let mut waits: Vec<(u32, Option<u32>)> = Vec::new();
    let mut burst_total: Option<usize> = None;
    let mut burst_seen = 0usize;
    let mut first_chunk_at: Option<u32> = None;
    let mut last_chunk_at: Option<u32> = None;
    let mut post_burst_resends: Vec<Vec<u8>> = Vec::new();
    let mut injected = false;

    for elapsed in (last_offset + 1)..=(last_offset + 1400) {
        let now = clock + elapsed;
        let ticked = tick_with_talking_peer(&mut session, now).expect("tick");
        let mut last_chunk_tick = false;
        for datagram in ticked {
            if is_chunk(&datagram) {
                let decoded = Datagram::decode(&datagram).expect("plaintext datagram");
                let total = usize::from(decoded.records()[0].num_chunks());
                if burst_total.is_none() {
                    burst_total = Some(total);
                    assert!(total > 1, "the periodic state bundle is chunked");
                    first_chunk_at = Some(elapsed);
                }
                burst_seen += 1;
                if burst_seen == total {
                    last_chunk_at = Some(elapsed);
                    last_chunk_tick = true;
                }
            }
            emitted.push((elapsed, datagram));
        }
        if !injected && first_chunk_at == Some(elapsed) {
            for reply in inject_time_sync_between_chunks(&mut session, now) {
                emitted.push((elapsed, reply));
            }
            if matches!(resends, BurstResends::Acknowledged) {
                acknowledge_in_flight(&mut session, &emitted, now);
            }
            injected = true;
        }
        if injected && burst_total.is_some_and(|total| burst_seen < total) {
            assert!(
                session.resend_due(now).expect("resend waits").is_empty(),
                "no resend leaves between chunks at {elapsed} ms"
            );
        }
        if last_chunk_tick {
            let wait = session.ladder_wait_ms(now);
            assert_eq!(
                wait,
                Some(0),
                "after the last chunk the pending time replies wake the driver at once"
            );
            waits.push((elapsed, wait));
            post_burst_resends = session.resend_due(now).expect("resends after burst");
            assert_eq!(
                session.ladder_wait_ms(now),
                Some(0),
                "the pending time replies still keep the wait at zero"
            );
            break;
        }
        waits.push((elapsed, session.ladder_wait_ms(now)));
    }

    assert!(injected, "the 0x1098 landed mid-burst");
    let last_chunk_at = last_chunk_at.expect("the state burst left");
    let total = burst_total.expect("the state burst started");
    let chunk_positions: Vec<usize> = emitted
        .iter()
        .enumerate()
        .filter(|(_, (_, datagram))| is_chunk(datagram))
        .map(|(index, _)| index)
        .collect();
    assert_eq!(
        chunk_positions.len(),
        total,
        "every chunk of the streamed burst leaves once"
    );
    BurstRun {
        session,
        emitted,
        waits,
        chunk_positions,
        last_chunk_at,
        after: clock + last_chunk_at + 1,
        post_burst_resends,
        sent_payloads,
    }
}

fn assert_no_reliable_record_between_chunks(run: &BurstRun) {
    let first = run.chunk_positions[0];
    let last = *run.chunk_positions.last().expect("the burst has chunks");
    for (at, datagram) in &run.emitted[first..=last] {
        assert!(
            !is_reliable_single_data(datagram),
            "a reliable channel-0 record landed at {at} ms between chunks"
        );
    }
    let first_at = run.emitted[first].0;
    for (at, wait) in &run.waits {
        if *at >= first_at && *at < run.last_chunk_at {
            assert!(
                wait.is_some_and(|wait| wait > 0),
                "a pending reply or resend must not report a zero wait at {at} ms while chunks remain: {wait:?}"
            );
        }
    }
}

fn decode_resend_batch(batch: Vec<Vec<u8>>, sequences: &mut Vec<u16>, payloads: &mut Vec<Vec<u8>>) {
    for datagram in batch {
        let decoded = Datagram::decode(&datagram).expect("plaintext datagram");
        let record = &decoded.records()[0];
        assert_eq!(record.channel(), 0, "a resend stays on channel 0");
        assert!(record.is_reliable(), "a resend stays reliable");
        sequences.push(record.reliable_sequence());
        payloads.push(record.payload().to_vec());
    }
}

fn immediate_time_reply_payloads(clock: u32) -> Vec<Vec<u8>> {
    let mut control = RepSession::new();
    control
        .on_app_data(&live_time_sync(1), clock)
        .expect("the time sync is read");
    let replies = control
        .answer_time(TIME_REPLY_ACTOR_WORD0, TIME_REPLY_TIME_OF_DAY, clock)
        .expect("the time replies build");
    assert_eq!(
        replies
            .iter()
            .map(|datagram| wire_id(datagram))
            .collect::<Vec<_>>(),
        vec![0x1096, 0x1097],
        "SyncTimeChange then SyncDayPhase"
    );
    replies
        .iter()
        .map(|datagram| {
            let decoded = Datagram::decode(datagram).expect("plaintext datagram");
            let record = &decoded.records()[0];
            assert_eq!(record.channel(), 0);
            assert!(record.is_reliable());
            assert_eq!(record.num_chunks(), 1);
            record.payload().to_vec()
        })
        .collect()
}

#[test]
fn time_replies_wait_for_the_state_burst_to_end() {
    let clock = 0x9947_9CB9;
    let expected_payloads = immediate_time_reply_payloads(clock);
    let mut run = drive_state_burst_with_live_time_sync(clock, BurstResends::Acknowledged);
    assert_no_reliable_record_between_chunks(&run);
    assert!(
        run.post_burst_resends.is_empty(),
        "no overdue resend can explain the zero wait after the last chunk"
    );

    let in_flight_before = run.session.in_flight();
    let replies = tick_with_talking_peer(&mut run.session, run.after).expect("tick after burst");
    assert_eq!(
        replies.len(),
        2,
        "both deferred time replies leave on the first tick after the burst"
    );
    assert_eq!(
        replies
            .iter()
            .map(|datagram| wire_id(datagram))
            .collect::<Vec<_>>(),
        vec![0x1096, 0x1097],
        "the deferred replies keep their order"
    );
    for (reply, expected) in replies.iter().zip(&expected_payloads) {
        let decoded = Datagram::decode(reply).expect("plaintext datagram");
        let record = &decoded.records()[0];
        assert_eq!(record.channel(), 0);
        assert!(record.is_reliable());
        assert_eq!(record.num_chunks(), 1);
        assert_eq!(
            record.payload(),
            expected.as_slice(),
            "the deferred time reply is byte-for-byte the immediate one"
        );
        run.emitted.push((run.last_chunk_at + 1, reply.clone()));
    }
    assert_eq!(
        run.session.in_flight(),
        in_flight_before + 2,
        "both time replies are tracked in flight"
    );
    assert!(
        run.session
            .resend_due(run.after)
            .expect("resend check")
            .is_empty(),
        "still no resend is due after the time replies drain"
    );
    assert!(
        run.session
            .ladder_wait_ms(run.after)
            .is_some_and(|wait| wait > 0),
        "draining the pending time replies clears the zero wait, isolating it as the cause"
    );

    let last = *run.chunk_positions.last().expect("the burst has chunks");
    let after_last: Vec<Vec<u8>> = run.emitted[last + 1..]
        .iter()
        .filter_map(|(_, datagram)| {
            let decoded = Datagram::decode(datagram).ok()?;
            let record = decoded.records().first()?;
            (record.channel() == 0 && record.is_reliable() && record.num_chunks() == 1)
                .then(|| record.payload().to_vec())
        })
        .collect();
    assert_eq!(
        after_last, expected_payloads,
        "the two time replies leave once, right after the last chunk"
    );
}

#[test]
fn resends_wait_for_the_state_burst_to_end() {
    let clock = 0x9947_9CB9;
    let mut run = drive_state_burst_with_live_time_sync(clock, BurstResends::Due);
    assert_no_reliable_record_between_chunks(&run);

    let first_batch = std::mem::take(&mut run.post_burst_resends);
    assert_eq!(
        first_batch.len(),
        4,
        "overdue records leave in the first post-burst resend call"
    );
    let mut resent_sequences: Vec<u16> = Vec::new();
    let mut resent_payloads: Vec<Vec<u8>> = Vec::new();
    decode_resend_batch(first_batch, &mut resent_sequences, &mut resent_payloads);
    assert_eq!(
        &resent_sequences[..4],
        &[0, 1, 2, 3],
        "the first post-burst resends are the oldest in-flight records"
    );

    loop {
        let batch = run.session.resend_due(run.after).expect("resend drain");
        if batch.is_empty() {
            break;
        }
        decode_resend_batch(batch, &mut resent_sequences, &mut resent_payloads);
    }
    let mut seen = std::collections::HashSet::new();
    for (sequence, payload) in resent_sequences.iter().zip(&resent_payloads) {
        assert!(
            seen.insert(*sequence),
            "reliable sequence {sequence} was resent twice"
        );
        if let Some(original) = run.sent_payloads.get(sequence) {
            assert_eq!(
                payload, original,
                "a resend keeps the original payload bytes"
            );
        } else {
            assert_eq!(*sequence, 0, "only the registration was sent outside tick");
        }
    }

    tick_with_talking_peer(&mut run.session, run.after).expect("tick after burst");
    assert!(
        run.session
            .ladder_wait_ms(run.after)
            .is_some_and(|wait| wait > 0),
        "after pending replies and resends drain, the wait is not zero"
    );
}

#[test]
fn spawn_position_wire_reads_the_captured_frames_and_survives_sealing() {
    let offset = everfall_wire::MOVEMENT_FRAME_OFFSET;
    let mut plan = ladder();
    let before = plan.spawn_position_wire().expect("spawn position readable");
    assert!(
        (before.x - 9_341.441).abs() < 2e-3,
        "wire x should be 9341.4414, got {}",
        before.x
    );
    assert!(
        (before.y - 2790.1104).abs() < 2e-3,
        "wire y should be 2790.1104, got {}",
        before.y
    );
    let accessor_x = before.x - offset.0;
    let accessor_y = before.y - offset.1;
    assert!(
        (accessor_x - 9_343.642).abs() < 2e-3,
        "accessor x should be 9343.6416, got {accessor_x}"
    );
    assert!(
        (accessor_y - 2786.7327).abs() < 2e-3,
        "accessor y should be 2786.7327, got {accessor_y}"
    );

    plan.seal_spawn_identity([0x55; 16], [0x66; 16])
        .expect("sealing the spawn identity");
    let after = plan
        .spawn_position_wire()
        .expect("spawn position still readable after seal");
    assert_eq!(before, after, "sealing identity does not move position");
}

#[test]
fn an_invalid_spawn_position_is_not_guessed() {
    let states = state_bundle_bodies();
    // Encoded baseline offsets: 3-byte marker + 11-byte prologue + record payload.
    for (offset, value) in [
        (38_346, f32::NAN),
        (38_346, 70_000.0),
        (38_346, 0.0),
        (38_350, -1.0),
        (38_350, f32::INFINITY),
    ] {
        let mut spawn = spawn_baseline();
        spawn[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
        let plan = PostV3Ladder::from_captured(
            &CapturedRungs {
                ping: &wire_body(PING_WIRE_ID),
                calendar_connected: &wire_body(CALENDAR_WIRE_ID),
                coatlicue_timing: &wire_body(COATLICUE_WIRE_ID),
                self_identification: &wire_body(SELF_IDENT_WIRE_ID),
                client_add_entry: &wire_body(CLIENT_ADD_ENTRY_WIRE_ID),
                time_synch: &wire_body(TIME_SYNCH_WIRE_ID),
                grid_tracking: &wire_body(GRID_TRACKING_WIRE_ID),
                level_info: &wire_body(LEVEL_INFO_WIRE_ID),
                spawn_baseline: &spawn,
                state_bundles: [&states[0], &states[1], &states[2], &states[3]],
                actor_guid: captured_actor_guid(),
            },
            &state_extents(),
            &Decision::Accepted,
        )
        .expect("the untyped spawn bytes still decode");
        assert_eq!(
            plan.spawn_position_wire(),
            None,
            "offset {offset} with value {value} must be refused"
        );
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one deterministic scenario pins pause mid-burst, 2 s quiet ticks, journal/time and resume"
)]
fn pausing_the_player_state_stream_finishes_the_burst_and_resumes_next_variant() {
    use everfall_wire::{Bundle, LocalPlayerState, Reader};

    let clock = 0x9947_9CB9;
    let guid: [u8; 16] = [
        0x1a, 0x95, 0x4a, 0xbc, 0x4b, 0x31, 0x85, 0xbf, 0xbe, 0x37, 0xc3, 0xd8, 0x59, 0x26, 0x18,
        0xe0,
    ];
    let mut session = RepSession::with_journal(guid, [11, 12]);
    session.set_ladder(ladder());
    session
        .on_app_data(&hex_bytes(CONNECT_REQUEST), clock)
        .expect("connect");
    session
        .on_app_data(&hex_bytes(V3_REGISTRATION), clock)
        .expect("register");
    let last_offset = ladder()
        .records()
        .last()
        .map(everfall_world::PlannedRecord::offset_ms)
        .expect("the plan has records");

    let mut all_emitted: Vec<(u32, Vec<u8>)> = Vec::new();
    for elapsed in 0..=last_offset {
        for datagram in tick_with_talking_peer(&mut session, clock + elapsed).expect("plan tick") {
            all_emitted.push((elapsed, datagram));
        }
    }
    let burst_start = last_offset + MESSAGE_INTERVAL_MS;
    let first_datagrams = session
        .tick(clock + burst_start)
        .expect("first burst chunk");
    assert_eq!(first_datagrams.len(), 1);
    let first_decoded = Datagram::decode(&first_datagrams[0]).expect("plaintext datagram");
    let first_record = &first_decoded.records()[0];
    let total_chunks = usize::from(first_record.num_chunks());
    assert!(total_chunks > 1, "the periodic state bundle is chunked");
    let mut burst_chunks: Vec<Vec<u8>> = vec![first_record.payload().to_vec()];
    all_emitted.push((burst_start, first_datagrams[0].clone()));

    let second_at = burst_start + CHUNK_GAP_MS;
    let second_datagrams =
        tick_with_talking_peer(&mut session, clock + second_at).expect("second burst chunk");
    assert_eq!(second_datagrams.len(), 1);
    assert!(is_chunk(&second_datagrams[0]));
    let second_decoded = Datagram::decode(&second_datagrams[0]).expect("plaintext datagram");
    burst_chunks.push(second_decoded.records()[0].payload().to_vec());
    all_emitted.push((second_at, second_datagrams[0].clone()));

    let pause_at = burst_start + CHUNK_GAP_MS + 1;
    session.set_player_state_flowing(false, clock + pause_at);
    assert!(session.is_player_state_paused());

    let mut paused_chunks = 0usize;
    let mut paused_heartbeats = 0u32;
    let mut paused_keepalives = 0u32;
    let mut last_paused_elapsed = pause_at;
    for step in 1..=100_u32 {
        let elapsed = pause_at + step * 20;
        last_paused_elapsed = elapsed;
        for datagram in tick_with_talking_peer(&mut session, clock + elapsed).expect("paused tick")
        {
            if is_chunk(&datagram) {
                let decoded = Datagram::decode(&datagram).expect("plaintext datagram");
                burst_chunks.push(decoded.records()[0].payload().to_vec());
                paused_chunks += 1;
            } else if is_heartbeat(&datagram) {
                paused_heartbeats += 1;
            } else if is_keepalive(&datagram) {
                paused_keepalives += 1;
            }
            all_emitted.push((elapsed, datagram));
        }
    }
    assert_eq!(
        paused_chunks,
        total_chunks - 2,
        "only the in-flight burst finishes while paused"
    );
    assert_eq!(burst_chunks.len(), total_chunks);
    assert!(
        (1..=3).contains(&paused_heartbeats),
        "heartbeat keeps ~1/s while paused: {paused_heartbeats}"
    );
    assert!(
        (1..=3).contains(&paused_keepalives),
        "keepalive keeps ~1/s while paused: {paused_keepalives}"
    );

    let extents = fragment_extents();
    let sources = state_bundle_bodies();
    let mut joined = Vec::new();
    for chunk in &burst_chunks {
        joined.extend_from_slice(chunk);
    }
    let mut frame = Reader::new(&joined);
    let size = frame.prefix_varint("length").expect("length");
    assert_eq!(size, frame.remaining() as u64);
    let inner = &joined[frame.position()..];
    let expected = Bundle::<LocalPlayerState>::decode(&sources[0], &extents)
        .expect("variant 0x98 decodes")
        .with_replication_seq(everfall_world::ladder::STATE_STREAM_SEQ_FLOOR)
        .encode()
        .expect("variant 0x98 encodes");
    assert_eq!(inner, expected, "in-flight burst kept variant and counter");

    let last_now = clock + last_paused_elapsed;
    loop {
        let datagrams = tick_with_talking_peer(&mut session, last_now).expect("flush due");
        if datagrams.is_empty() {
            break;
        }
        for datagram in datagrams {
            all_emitted.push((last_paused_elapsed, datagram));
        }
    }
    acknowledge_in_flight(&mut session, &all_emitted, last_now);
    let quiet_wait = session.ladder_wait_ms(last_now);
    assert!(
        quiet_wait.is_some_and(|wait| wait > 0),
        "paused stream must not report Some(0): {quiet_wait:?}"
    );
    assert!(session.is_player_state_paused());

    session
        .on_app_data(&live_time_sync(30), last_now)
        .expect("time sync read while paused");
    assert_eq!(session.time_facet(), Some(LIVE_TIME_FACET_ID));
    let replies = session
        .answer_time(TIME_REPLY_ACTOR_WORD0, TIME_REPLY_TIME_OF_DAY, last_now)
        .expect("time replies while paused");
    assert_eq!(replies.len(), 2);
    assert_eq!(wire_id(&replies[0]), 0x1096);
    assert_eq!(wire_id(&replies[1]), 0x1097);
    let request = Datagram::new(
        Envelope::new(8, Compression::Plaintext),
        vec![
            MessageRecord::new(0, hex_bytes(REAL_45_BYTE_TRACKING_PAYLOAD))
                .with_reliable()
                .with_reliable_sequence(9),
        ],
    )
    .encode()
    .expect("tracking datagram");
    let report = session
        .on_app_data_reported(&request, last_now)
        .expect("journal while paused");
    assert_eq!(
        report.journal[0].as_ref().expect("decision").decision,
        Decision::Accepted
    );
    assert!(session.is_player_state_paused());

    let resume_at = last_now + quiet_wait.expect("a positive wait");
    loop {
        let datagrams =
            tick_with_talking_peer(&mut session, resume_at).expect("flush before resume");
        if datagrams.is_empty() {
            break;
        }
    }
    session.set_player_state_flowing(true, resume_at);
    assert!(!session.is_player_state_paused());
    let mut resumed_payloads = Vec::new();
    for step in 0..7_u32 {
        let now = resume_at + step * CHUNK_GAP_MS;
        let datagrams = tick_with_talking_peer(&mut session, now).expect("resumed tick");
        assert_eq!(
            datagrams.len(),
            1,
            "one chunk per tick at resumed step {step}"
        );
        assert!(is_chunk(&datagrams[0]));
        let decoded = Datagram::decode(&datagrams[0]).expect("plaintext datagram");
        assert_eq!(usize::from(decoded.records()[0].num_chunks()), total_chunks);
        resumed_payloads.push(decoded.records()[0].payload().to_vec());
    }
    let mut resumed_joined = Vec::new();
    for chunk in &resumed_payloads {
        resumed_joined.extend_from_slice(chunk);
    }
    let mut frame = Reader::new(&resumed_joined);
    let size = frame.prefix_varint("length").expect("length");
    assert_eq!(size, frame.remaining() as u64);
    let inner = &resumed_joined[frame.position()..];
    // The paused journal request cleared the selection, which adds the empty
    // tracked-objectives snapshot geometry to the resumed variant.
    let mut tracked_extents = extents.clone();
    tracked_extents
        .iter_mut()
        .find(|extent| extent.type_index == 3857)
        .expect("3857")
        .payload_len += 3;
    let resumed = Bundle::<LocalPlayerState>::decode(inner, &tracked_extents)
        .expect("resumed bundle decodes cleanly with all chunks present");
    assert_eq!(
        resumed.replication_seq(),
        everfall_world::ladder::STATE_STREAM_SEQ_FLOOR + 1,
        "resumed burst uses a fresh counter"
    );
    let source = Bundle::<LocalPlayerState>::decode(&sources[1], &extents)
        .expect("variant 0x9a source decodes");
    let alc_of = |bundle: &Bundle<LocalPlayerState>| {
        bundle
            .components()
            .find_map(LocalPlayerState::alc)
            .cloned()
            .expect("ALC component")
    };
    assert_eq!(
        alc_of(&resumed),
        alc_of(&source),
        "resumed burst uses the next variant (0x9a)"
    );
    let objectives = resumed
        .components()
        .find_map(LocalPlayerState::objectives)
        .expect("objectives component");
    let entries = &objectives.groups[0].entries;
    assert!(
        matches!(
            &entries[0],
            everfall_wire::generated::CodecObjectivesReplicatedStateEntry::TrackedObjectives(
                everfall_wire::generated::CodecObjectivesTrackedObjectives::Snapshot { ids, .. }
            ) if ids.is_empty()
        ),
        "journal request cleared the tracked ids: {:?}",
        entries[0]
    );
}

#[test]
fn pausing_and_resuming_without_a_ladder_never_reports_a_zero_stream_wait() {
    let clock = 0x9947_9CB9;
    let mut bare = RepSession::new();
    bare.set_player_state_flowing(false, clock);
    bare.set_player_state_flowing(true, clock);
    assert!(!bare.is_player_state_paused());
    assert_eq!(bare.ladder_wait_ms(clock), None);
    assert!(bare.tick(clock).expect("tick").is_empty());
    assert_eq!(bare.ladder_wait_ms(clock), None);

    // A registered session without a ladder still has keepalive deadlines; the
    // paused/resumed stream must not add a stale zero stream deadline.
    let mut session = RepSession::new();
    session
        .on_app_data(&hex_bytes(CONNECT_REQUEST), clock)
        .expect("connect");
    session
        .on_app_data(&hex_bytes(V3_REGISTRATION), clock)
        .expect("register");
    let keepalive = session.tick(clock).expect("keepalive due");
    assert_eq!(keepalive.len(), 1);
    assert!(is_keepalive(&keepalive[0]));
    session.set_player_state_flowing(false, clock + 5);
    session.set_player_state_flowing(true, clock + 10);
    assert!(!session.is_player_state_paused());
    let wait = session.ladder_wait_ms(clock + 10);
    assert!(
        wait.is_some_and(|wait| wait > 0),
        "no stale zero stream deadline without a ladder: {wait:?}"
    );
    assert!(
        session.tick(clock + 10).expect("tick").is_empty(),
        "no stream burst without a ladder"
    );
    assert_eq!(session.ladder_wait_ms(clock + 10), wait);
}

#[test]
fn registration_answer_exposes_the_character_uuid_for_correlation() {
    let payload = synthetic_registration_payload(
        "sig:14ebb013-eba6-473e-88e4-85f6d45a63d0",
        "11223344-5566-7788-99aa-bbccddeeff00",
    );
    let datagram = Datagram::new(
        Envelope::new(7, Compression::Plaintext),
        vec![MessageRecord::new(0, payload).with_reliable()],
    )
    .encode()
    .expect("the synthetic V3 encodes");
    let mut session = RepSession::new();
    let answer = session
        .on_app_data_reported(&datagram, 0)
        .expect("registration answer");
    assert_eq!(
        answer.character_id,
        Some([
            0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee,
            0xff, 0x00,
        ])
    );
    assert_eq!(
        session.session_uuid(),
        Some([
            0x14, 0xeb, 0xb0, 0x13, 0xeb, 0xa6, 0x47, 0x3e, 0x88, 0xe4, 0x85, 0xf6, 0xd4, 0x5a,
            0x63, 0xd0,
        ])
    );
    assert_eq!(
        session.world_id(),
        Some([
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x40, 0x00, 0x80, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x04,
        ])
    );
}

#[test]
fn a_new_characters_registration_uses_its_own_character_id() {
    let payload = synthetic_registration_payload(
        "sig:14ebb013-eba6-473e-88e4-85f6d45a63d0",
        "33333333-3333-4333-8333-333333333333",
    );
    let datagram = Datagram::new(
        Envelope::new(7, Compression::Plaintext),
        vec![MessageRecord::new(0, payload).with_reliable()],
    )
    .encode()
    .expect("the synthetic V3 encodes");
    let mut session = RepSession::new();
    let answer = session
        .on_app_data_reported(&datagram, 0)
        .expect("registration answer");
    assert_eq!(
        answer.character_id,
        Some([
            0x33, 0x33, 0x33, 0x33, 0x33, 0x33, 0x43, 0x33, 0x83, 0x33, 0x33, 0x33, 0x33, 0x33,
            0x33, 0x33,
        ])
    );
    assert_ne!(answer.character_id, Some([0x11; 16]));
}

#[test]
fn per_actor_ladders_encode_actor_in_a4_grid_and_sealed_spawn() {
    use everfall_wire::generated::{MsgClientAddEntry, MsgGridTrackingUpdatePhasing};

    let actor_a: [u8; 16] = [
        0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee,
        0xff,
    ];
    let actor_b: [u8; 16] = [
        0xff, 0xee, 0xdd, 0xcc, 0xbb, 0xaa, 0x99, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22, 0x11,
        0x00,
    ];
    let character = [0x55; 16];
    let mut plan_a = ladder_with_actor(actor_a);
    let mut plan_b = ladder_with_actor(actor_b);
    assert_eq!(plan_a.actor_guid(), actor_a);
    assert_eq!(plan_b.actor_guid(), actor_b);

    let first_rung_payload = |plan: &PostV3Ladder, rung: Rung| -> Vec<u8> {
        let index = plan
            .records()
            .iter()
            .position(|record| record.rung() == rung)
            .expect("rung planned");
        let datagram = build(plan, index);
        let decoded = Datagram::decode(&datagram).expect("plaintext datagram");
        decoded.records()[0].payload().to_vec()
    };

    // 0xa4 ClientAddEntry carries each actor GUID.
    let (wire_a4, body_a4_a) = split_payload(&first_rung_payload(&plan_a, Rung::ClientAddEntry));
    assert_eq!(wire_a4, 0xa4);
    let entry_a = MsgClientAddEntry::decode(&body_a4_a).expect("0xa4 A decodes");
    let (_, body_a4_b) = split_payload(&first_rung_payload(&plan_b, Rung::ClientAddEntry));
    let entry_b = MsgClientAddEntry::decode(&body_a4_b).expect("0xa4 B decodes");
    assert_eq!(entry_a.actor_id, actor_a);
    assert_eq!(entry_b.actor_id, actor_b);
    assert_ne!(entry_a.actor_id, entry_b.actor_id);

    // 0x18a6 GridTracking carries the first actor word (LE of GUID[0..8]).
    let (wire_18a6, body_18a6_a) = split_payload(&first_rung_payload(&plan_a, Rung::GridTracking));
    assert_eq!(wire_18a6, 0x18a6);
    let grid_a = MsgGridTrackingUpdatePhasing::decode(&body_18a6_a).expect("0x18a6 A decodes");
    let (_, body_18a6_b) = split_payload(&first_rung_payload(&plan_b, Rung::GridTracking));
    let grid_b = MsgGridTrackingUpdatePhasing::decode(&body_18a6_b).expect("0x18a6 B decodes");
    let word = |actor: [u8; 16]| {
        let mut bytes = [0_u8; 8];
        bytes.copy_from_slice(&actor[..8]);
        u64::from_le_bytes(bytes)
    };
    assert_eq!(grid_a.local_actor_id_word0, word(actor_a));
    assert_eq!(grid_b.local_actor_id_word0, word(actor_b));
    assert_ne!(grid_a.local_actor_id_word0, grid_b.local_actor_id_word0);

    // Sealed spawn baseline carries each actor_id and keeps the same position.
    plan_a
        .seal_spawn_identity(character, actor_a)
        .expect("seal spawn A");
    plan_b
        .seal_spawn_identity(character, actor_b)
        .expect("seal spawn B");
    let spawn_a = plan_a.rung_payload(Rung::Spawn);
    let spawn_b = plan_b.rung_payload(Rung::Spawn);
    assert_ne!(spawn_a, spawn_b);
    assert!(spawn_a.windows(16).any(|window| window == actor_a));
    assert!(!spawn_a.windows(16).any(|window| window == actor_b));
    assert!(spawn_b.windows(16).any(|window| window == actor_b));
    assert!(!spawn_b.windows(16).any(|window| window == actor_a));
    assert_eq!(
        plan_a.spawn_position_wire(),
        plan_b.spawn_position_wire(),
        "actor choice does not move the spawn position"
    );
}

#[test]
fn silence_pauses_new_state_and_sends_one_probe_until_the_peer_speaks() {
    let clock = 0x9947_9CB9;
    let mut session = armed_session(clock);
    let last_offset = ladder()
        .records()
        .last()
        .map(everfall_world::PlannedRecord::offset_ms)
        .expect("the plan has records");
    for elapsed in 0..=last_offset {
        let _ = tick_with_talking_peer(&mut session, clock + elapsed).expect("plan tick");
    }
    let stream_due = clock + last_offset + MESSAGE_INTERVAL_MS;
    let active_end = stream_due + 100;
    for at in stream_due..=active_end {
        let _ = tick_with_talking_peer(&mut session, at).expect("active stream");
    }
    let in_flight_before = session.in_flight();
    let silent_from = active_end + 500;
    let mut state_after_silence = 0_usize;
    let mut probes_after_silence = 0_usize;
    let mut zero_waits = 0_usize;
    for now in (active_end + 1)..=(active_end + 2_500) {
        for datagram in session.tick(now).expect("tick") {
            if now >= silent_from && is_state_datagram(&datagram) {
                state_after_silence += 1;
            }
        }
        let resent = session.resend_due(now).expect("resend");
        if now >= silent_from {
            probes_after_silence += resent.len();
            if session.ladder_wait_ms(now) == Some(0) {
                zero_waits += 1;
            }
        }
    }
    assert!(
        zero_waits <= 10,
        "the paused stream does not keep the loop at wait 0: {zero_waits} zero waits"
    );
    assert_eq!(
        state_after_silence, 0,
        "no new periodic state during the silent stretch"
    );
    assert!(
        probes_after_silence <= 4,
        "only one probe per backoff step: {probes_after_silence}"
    );
    assert!(
        session.in_flight() <= in_flight_before + 20,
        "state and heartbeat do not pile up without limit: {} -> {}",
        in_flight_before,
        session.in_flight()
    );
    let wake = active_end + 2_501;
    let _ = session
        .on_app_data(&talking_peer_ack(), wake)
        .expect("quiet peer");
    assert_eq!(
        session.resend_due(wake).expect("wake resends").len(),
        4,
        "normal 4-per-call resends resume at once"
    );
    let mut resumed = false;
    for now in wake..=wake + 10 {
        let _ = session
            .on_app_data(&talking_peer_ack(), now)
            .expect("quiet peer");
        for datagram in session.tick(now).expect("wake tick") {
            if is_state_datagram(&datagram) {
                resumed = true;
            }
        }
        if resumed {
            break;
        }
    }
    assert!(
        resumed,
        "periodic state resumes at once when the peer speaks"
    );
}

#[test]
fn model_measures_silence_and_wake_burst() {
    let clock = 0x9947_9CB9;
    let mut session = armed_session(clock);
    let last_offset = ladder()
        .records()
        .last()
        .map(everfall_world::PlannedRecord::offset_ms)
        .expect("the plan has records");
    for elapsed in 0..=last_offset {
        let _ = tick_with_talking_peer(&mut session, clock + elapsed).expect("plan tick");
    }
    let stream_due = clock + last_offset + MESSAGE_INTERVAL_MS;
    let active_end = stream_due + 100;
    for at in stream_due..=active_end {
        let _ = tick_with_talking_peer(&mut session, at).expect("active stream");
    }
    let in_flight_before = session.in_flight();
    let mut resends_total = 0_usize;
    let mut resends_after_500 = 0_usize;
    let mut state_total = 0_usize;
    let mut state_after_500 = 0_usize;
    for now in (active_end + 1)..=(active_end + 2_500) {
        for datagram in session.tick(now).expect("tick") {
            if is_state_datagram(&datagram) {
                state_total += 1;
                if now >= active_end + 500 {
                    state_after_500 += 1;
                }
            }
        }
        let resent = session.resend_due(now).expect("resend").len();
        resends_total += resent;
        if now >= active_end + 500 {
            resends_after_500 += resent;
        }
    }
    let growth = session.in_flight().saturating_sub(in_flight_before);
    let wake = active_end + 2_501;
    let _ = session
        .on_app_data(&talking_peer_ack(), wake)
        .expect("quiet peer");
    let wake_first = session.resend_due(wake).expect("wake").len();
    println!(
        "SILENCE_METRICS total_resends={resends_total} resends_after_500={resends_after_500} state_total={state_total} state_after_500={state_after_500} in_flight_growth={growth} wake_first={wake_first}"
    );
    assert!(resends_total > 0, "the model must run");
}

#[derive(Clone, Copy, Debug)]
struct ModelChunk {
    seq: u64,
    initial_at: u32,
    due: u32,
    last_sent: u32,
    resends: u32,
    initial_sent: bool,
    delivered: bool,
}

#[derive(Clone, Copy, Debug)]
struct ModelBundle {
    total: u16,
    delivered: u16,
    applied: bool,
}

struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 32) as u32
    }
}

fn resend_wait(resends: u32) -> u32 {
    300_u32.checked_shl(resends).unwrap_or(1_200).min(1_200)
}

/// Run one deterministic overtaking trial; returns Some(overtaken) or None if unresolved.
fn model_trial(
    initial: &[(u64, u32)],
    important: u64,
    loss_percent: u32,
    seed: u64,
) -> Option<bool> {
    let mut rng = Lcg(seed ^ 0x9e37_79b9);
    let mut chunks: Vec<ModelChunk> = initial
        .iter()
        .map(|&(seq, at)| ModelChunk {
            seq,
            initial_at: at,
            due: at,
            last_sent: at,
            resends: 0,
            initial_sent: false,
            delivered: false,
        })
        .collect();
    let mut bundles: BTreeMap<u64, ModelBundle> = BTreeMap::new();
    for &(seq, _) in initial {
        bundles
            .entry(seq)
            .and_modify(|bundle| bundle.total += 1)
            .or_insert(ModelBundle {
                total: 1,
                delivered: 0,
                applied: false,
            });
    }
    let mut high_water: Option<u64> = None;
    let horizon = 3_000_u32;
    for now in 0..=horizon {
        let mut delivered_bundles: Vec<u64> = Vec::new();
        // Initial sends due now (not limited by the resend burst cap).
        for chunk in &mut chunks {
            if !chunk.initial_sent && chunk.due == now {
                chunk.initial_sent = true;
                chunk.last_sent = now;
                if rng.next() % 100 >= loss_percent {
                    chunk.delivered = true;
                    if let Some(bundle) = bundles.get_mut(&chunk.seq) {
                        bundle.delivered += 1;
                        if bundle.delivered == bundle.total && !bundle.applied {
                            delivered_bundles.push(chunk.seq);
                        }
                    }
                } else {
                    chunk.due = now + resend_wait(0);
                }
            }
        }
        // Resends: oldest sent first, at most four per millisecond.
        let mut due: Vec<usize> = (0..chunks.len())
            .filter(|&i| {
                let chunk = chunks[i];
                chunk.initial_sent && !chunk.delivered && chunk.due <= now
            })
            .collect();
        due.sort_by_key(|&i| (chunks[i].last_sent, chunks[i].initial_at, i));
        due.truncate(4);
        for index in due {
            let chunk = &mut chunks[index];
            chunk.last_sent = now;
            if rng.next() % 100 >= loss_percent {
                chunk.delivered = true;
                if let Some(bundle) = bundles.get_mut(&chunk.seq) {
                    bundle.delivered += 1;
                    if bundle.delivered == bundle.total && !bundle.applied {
                        delivered_bundles.push(chunk.seq);
                    }
                }
            } else {
                chunk.resends = chunk.resends.saturating_add(1);
                chunk.due = now + resend_wait(chunk.resends);
            }
        }
        for seq in delivered_bundles {
            if let Some(bundle) = bundles.get_mut(&seq) {
                if bundle.applied {
                    continue;
                }
                bundle.applied = true;
            }
            let accepted = high_water.is_none_or(|high| seq >= high);
            if accepted {
                high_water = Some(seq);
            }
            if seq == important && accepted {
                return Some(false);
            }
            if seq > important {
                return Some(true);
            }
        }
    }
    None
}

fn model_schedule(kind: &str, phase: u32) -> (Vec<(u64, u32)>, u64) {
    let mut initial = Vec::new();
    match kind {
        "spawn" => {
            for index in 0..43_u32 {
                initial.push((1, 344 + 4 * index));
            }
            for index in 0..7_u32 {
                initial.push((36, 542 + 4 * index));
            }
            for bundle in 0..4_u32 {
                let seq = 128 + u64::from(bundle);
                for index in 0..7_u32 {
                    initial.push((seq, 596 + 250 * bundle + 4 * index));
                }
            }
            (initial, 1)
        }
        "create" => {
            initial.push((100, 0));
            let gap = 40 + 20 * phase;
            for bundle in 0..4_u32 {
                let seq = 101 + u64::from(bundle);
                for index in 0..7_u32 {
                    initial.push((seq, gap + 250 * bundle + 4 * index));
                }
            }
            (initial, 100)
        }
        _ => {
            let gap = 80 + 20 * phase;
            for index in 0..18_u32 {
                initial.push((100, 4 * index));
            }
            for bundle in 0..4_u32 {
                let seq = 101 + u64::from(bundle);
                for index in 0..7_u32 {
                    initial.push((seq, gap + 250 * bundle + 4 * index));
                }
            }
            (initial, 100)
        }
    }
}

#[test]
fn high_water_bundles_can_be_overtaken_by_a_later_bundle_under_loss() {
    let plan = ladder();
    let spawn_first = plan
        .records()
        .iter()
        .find(|record| record.rung() == Rung::Spawn)
        .expect("spawn");
    assert_eq!(
        spawn_first
            .chunk()
            .map(everfall_world::ladder::Chunk::count),
        Some(43)
    );
    let spawn_seq = state_replication_seq(spawn_first.payload()).expect("spawn seq");
    assert_eq!(spawn_seq, 1);
    let state_first = plan
        .records()
        .iter()
        .find(|record| record.rung() == Rung::State)
        .expect("state");
    assert_eq!(
        state_first
            .chunk()
            .map(everfall_world::ladder::Chunk::count),
        Some(7)
    );
    let state_seq = state_replication_seq(state_first.payload()).expect("plan state seq");
    assert_eq!(state_seq, 36);
    assert!(
        spawn_seq < state_seq && state_seq < everfall_world::ladder::STATE_STREAM_SEQ_FLOOR,
        "captured spawn and plan state precede the periodic floor"
    );

    let seeds = 200_u64;
    for loss in [1_u32, 5, 20] {
        for kind in ["spawn", "create", "stop"] {
            let phases = if kind == "spawn" { 1 } else { 4 };
            let trials = seeds * phases;
            let mut overtaken = 0_u64;
            let mut unresolved = 0_u64;
            for seed in 0..seeds {
                for phase in 0..phases {
                    let (schedule, important) = model_schedule(kind, phase as u32);
                    let key = seed.wrapping_mul(31).wrapping_add(phase);
                    match model_trial(&schedule, important, loss, key) {
                        Some(true) => overtaken += 1,
                        Some(false) => {}
                        None => unresolved += 1,
                    }
                }
            }
            let basis_points = overtaken * 10_000 / trials;
            println!(
                "OVERTAKE loss={loss}% kind={kind} overtaken={overtaken}/{trials} ({}.{:02}%) unresolved={unresolved}",
                basis_points / 100,
                basis_points % 100
            );
            if loss == 20 {
                assert!(overtaken > 0, "{kind} can be overtaken at 20% loss");
            }
        }
    }
}

fn journal_talking_session(talk_until: u32) -> RepSession {
    let guid = 42u128.to_le_bytes();
    let mut session = RepSession::with_journal(guid, [11, 12]);
    let plan = ladder();
    session.set_ladder(plan);
    session
        .on_app_data(&hex_bytes(CONNECT_REQUEST), 0)
        .expect("connect");
    session
        .on_app_data(&hex_bytes(V3_REGISTRATION), 0)
        .expect("register");
    for now in 0..=talk_until {
        let _ = tick_with_talking_peer(&mut session, now).expect("talking tick");
    }
    session
}

fn tick_silently(session: &mut RepSession, from: u32, to: u32) {
    for now in from..=to {
        let _ = session.tick(now).expect("silent tick");
    }
}

fn assert_all_reliable_records_releasable(session: &mut RepSession) {
    assert!(session.in_flight() > 0, "records were sent");
    let _ = session
        .on_app_data(&client_acks(1, 0, 4_095), 5_000)
        .expect("ACK range");
    assert_eq!(
        session.in_flight(),
        0,
        "nothing lost: every record is releasable"
    );
}

#[test]
fn waking_after_a_leave_sends_stop_then_remove_in_order() {
    let mut session = journal_talking_session(800);
    let actor = [0x6b; 16];
    session.queue_remote_change(RemoteActorChange::Present {
        actor,
        player: player(),
        position: PlanarPoint::new(9342.75, 2787.5),
        height: 87.5,
        pose: standing(801),
        at_ms: 801,
    });
    for now in 801..=1_000 {
        let _ = tick_with_talking_peer(&mut session, now).expect("present");
    }
    tick_silently(&mut session, 1_001, 1_600);
    session.queue_remote_change(RemoteActorChange::Absent { actor });
    tick_silently(&mut session, 1_601, 1_700);
    let events = drawn(&mut session, 1_701..1_801);
    let stop = events
        .iter()
        .position(|event| *event == Drawn::State(vec![90], 1))
        .expect("stop-list bundle on wake");
    let remove = events
        .iter()
        .position(|event| *event == Drawn::Remove(actor))
        .expect("remove entry on wake");
    assert!(stop < remove, "stop precedes removal: {events:?}");
    assert_eq!(
        events
            .iter()
            .filter(|event| **event == Drawn::Remove(actor))
            .count(),
        1,
        "actor removed once"
    );
    assert_eq!(session.pending_remote_len(), 0, "nothing left queued");
    assert_all_reliable_records_releasable(&mut session);
}

#[test]
fn waking_after_a_leave_and_return_keeps_the_returned_state() {
    let mut session = journal_talking_session(800);
    let actor = [0x6b; 16];
    let present = |at_ms| RemoteActorChange::Present {
        actor,
        player: player(),
        position: PlanarPoint::new(9342.75, 2787.5),
        height: 87.5,
        pose: standing(at_ms),
        at_ms,
    };
    session.queue_remote_change(present(801));
    for now in 801..=1_000 {
        let _ = tick_with_talking_peer(&mut session, now).expect("present");
    }
    tick_silently(&mut session, 1_001, 1_600);
    session.queue_remote_change(RemoteActorChange::Absent { actor });
    session.queue_remote_change(present(1_600));
    tick_silently(&mut session, 1_601, 1_700);
    let events = drawn(&mut session, 1_701..1_901);
    assert_eq!(
        events,
        vec![
            Drawn::State(vec![], 1),
            Drawn::State(vec![90], 1),
            Drawn::Remove(actor),
            Drawn::Add(actor),
            Drawn::State(vec![], 90),
        ],
        "stop, remove, add and the returned state are kept in order"
    );
    assert_eq!(session.pending_remote_len(), 0, "nothing left queued");
    assert_all_reliable_records_releasable(&mut session);
}

#[test]
fn waking_after_a_gear_change_during_silence_sends_the_new_gear() {
    let mut session = journal_talking_session(800);
    let actor = [0x6b; 16];
    let position = PlanarPoint::new(9342.75, 2787.5);
    session.queue_remote_change(RemoteActorChange::Present {
        actor,
        player: player(),
        position,
        height: 87.5,
        pose: standing(801),
        at_ms: 801,
    });
    for now in 801..=1_000 {
        let _ = tick_with_talking_peer(&mut session, now).expect("present");
    }
    tick_silently(&mut session, 1_001, 1_600);
    let spawn = Bundle::<SpawnBaselineState>::decode(&spawn_baseline(), &SPAWN_BASELINE_EXTENTS)
        .expect("spawn baseline");
    let mut outfit = spawn.worn().expect("paperdoll");
    outfit.retain(ItemStack::is_visible);
    let old_number = outfit[0].item.number;
    let new_number = if old_number < 127 {
        old_number + 1
    } else {
        old_number - 1
    };
    outfit[0].item.number = new_number;
    let changed = Arc::new(RemotePlayer {
        character_id: player().character_id,
        name: player().name.clone(),
        outfit: Some(Outfit {
            items: outfit,
            change: 8,
            takes_shield: [false; 2],
            weapon_kinds: [WeaponKind::Unarmed; 2],
            equip_load: everfall_world::EquipLoad::Normal,
        }),
        slice_guid: None,
        vitals: None,
    });
    session.queue_remote_change(RemoteActorChange::Present {
        actor,
        player: changed,
        position,
        height: 87.5,
        pose: standing(1_600),
        at_ms: 1_600,
    });
    tick_silently(&mut session, 1_601, 1_700);
    let mut saw_change = false;
    for now in 1_701..=1_801 {
        for datagram in tick_with_talking_peer(&mut session, now).expect("wake tick") {
            let Ok(decoded) = Datagram::decode(&datagram) else {
                continue;
            };
            let Some(record) = decoded.records().first() else {
                continue;
            };
            let payload = record.payload();
            let vlq_len = 1 + payload[0].leading_ones() as usize;
            let Ok(bundle) =
                Bundle::<RemoteActorState>::decode(&payload[vlq_len..], &sent_remote_extents())
            else {
                continue;
            };
            if bundle.records()[0].record_id() != 90 {
                continue;
            }
            let Some(paperdoll) = remote_paperdoll(&payload[vlq_len..]) else {
                continue;
            };
            if paperdoll.visible_paperdoll_slots.delta == Some(8) {
                assert_eq!(
                    paperdoll
                        .visible_item_visual_data
                        .elements
                        .first()
                        .map(|v| v.number),
                    Some(u64::from(new_number)),
                    "new gear item is in the wake state"
                );
                saw_change = true;
            }
        }
    }
    assert!(saw_change, "gear change during silence is sent on wake");
    assert_all_reliable_records_releasable(&mut session);
}

fn remote_paperdoll(body: &[u8]) -> Option<everfall_wire::generated::CodecRemotePlayerPaperdoll> {
    let mut reader = everfall_wire::Reader::new(body);
    reader.take("marker", 3).ok()?;
    reader.u8("head").ok()?;
    reader.prefix_varint("seq").ok()?;
    reader.take("tail", 4).ok()?;
    reader.u8("stopped").ok()?;
    let listed = reader.u8("listed").ok()?;
    for _ in 0..listed {
        reader.take("interest", 2).ok()?;
    }
    reader.prefix_varint("payload_len").ok()?;
    reader.u8("record_id").ok()?;
    let _fragments = reader.u8("fragment_count").ok()?;
    for extent in sent_remote_extents() {
        let key = reader.prefix_varint("key").ok()?;
        let type_index = reader.prefix_varint("type").ok()?;
        if key == 62 && type_index == 3183 {
            let bytes = reader.take("paperdoll", extent.payload_len).ok()?;
            return everfall_wire::generated::CodecRemotePlayerPaperdoll::decode(bytes).ok();
        }
        reader.take("fragment", extent.payload_len).ok()?;
    }
    None
}

#[test]
fn changing_actor_re_targets_only_actor_fields_and_matches_a_fresh_ladder() {
    let old = captured_actor_guid();
    let bad = [
        0x1b, 0x2c, 0x3d, 0x4e, 0x5f, 0x60, 0x71, 0x82, 0x93, 0xa4, 0xb5, 0xc6, 0xd7, 0xe8, 0xf9,
        0x0a,
    ];
    let mut changed = ladder_with_actor(old)
        .with_actor_guid(bad)
        .expect("re-target unsealed ladder");
    let mut fresh = ladder_with_actor(bad);
    let character = [
        0x0a, 0x3b, 0x74, 0x22, 0x70, 0xd3, 0x43, 0x9f, 0x83, 0x8b, 0x90, 0xf1, 0xe1, 0x97, 0x1e,
        0x2a,
    ];
    changed
        .seal_spawn_identity(character, bad)
        .expect("seal changed ladder");
    fresh
        .seal_spawn_identity(character, bad)
        .expect("seal fresh ladder");
    assert_eq!(changed.records(), fresh.records());
    assert_eq!(changed.actor_guid(), bad);

    let adds: Vec<[u8; 16]> = changed
        .records()
        .iter()
        .filter(|record| record.rung() == Rung::ClientAddEntry)
        .map(|record| {
            let (wire_id, body) = split_payload(record.payload());
            assert_eq!(wire_id, 0xa4);
            MsgClientAddEntry::decode(&body)
                .expect("0xa4 body")
                .actor_id
        })
        .collect();
    assert_eq!(adds, vec![bad, bad], "both 0xa4 rungs carry the new actor");

    let grid_record = changed
        .records()
        .iter()
        .find(|record| record.rung() == Rung::GridTracking)
        .expect("grid tracking rung");
    let (wire_id, body) = split_payload(grid_record.payload());
    assert_eq!(wire_id, 0x18a6);
    let grid = MsgGridTrackingUpdatePhasing::decode(&body).expect("0x18a6 body");
    let mut first = [0_u8; 8];
    first.copy_from_slice(&bad[..8]);
    assert_eq!(grid.local_actor_id_word0, u64::from_le_bytes(first));
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one test decodes every entry rung for a good and a bad actor and compares fields"
)]
fn good_and_bad_actor_streams_decode_to_the_same_fields_except_actor_identity() {
    use everfall_wire::generated::{
        FlowWorldEntryRungCalendarConnected, FlowWorldEntryRungCoatlicueTiming,
    };
    use everfall_wire::{Bundle, FragmentExtent, LocalPlayerState};

    let good = [
        0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd, 0xee,
        0xff,
    ];
    let bad = [
        0x1b, 0x2c, 0x3d, 0x4e, 0x5f, 0x60, 0x71, 0x82, 0x93, 0xa4, 0xb5, 0xc6, 0xd7, 0xe8, 0xf9,
        0x0a,
    ];
    let character = [
        0x0a, 0x3b, 0x74, 0x22, 0x70, 0xd3, 0x43, 0x9f, 0x83, 0x8b, 0x90, 0xf1, 0xe1, 0x97, 0x1e,
        0x2a,
    ];
    let built = |actor: [u8; 16]| {
        let mut ladder = ladder_with_actor(actor);
        ladder
            .seal_spawn_identity(character, actor)
            .expect("seal spawn");
        ladder
    };
    let good_plan = built(good);
    let bad_plan = built(bad);

    // Same plan geometry, pacing and chunk limits for both GUIDs.
    assert_eq!(good_plan.records().len(), bad_plan.records().len());
    for (good_record, bad_record) in good_plan.records().iter().zip(bad_plan.records()) {
        assert_eq!(good_record.rung(), bad_record.rung());
        assert_eq!(good_record.offset_ms(), bad_record.offset_ms());
        assert_eq!(good_record.chunk(), bad_record.chunk());
        assert_eq!(good_record.payload().len(), bad_record.payload().len());
        if good_record.chunk().is_some() {
            assert!(
                good_record.payload().len() <= 1_100,
                "chunk stays under the measured 1,100-byte cut"
            );
        }
    }
    let spawn_chunks: Vec<_> = good_plan
        .records()
        .iter()
        .filter(|record| record.rung() == Rung::Spawn)
        .collect();
    assert_eq!(
        spawn_chunks.len(),
        43,
        "43-chunk spawn is unchanged by actor"
    );
    for (index, record) in spawn_chunks.iter().enumerate() {
        let chunk = record.chunk().expect("spawn chunk");
        assert_eq!(chunk.index(), index);
        assert_eq!(chunk.count(), 43);
        let expected_len = if index == 42 { 210 } else { 1_100 };
        assert_eq!(record.payload().len(), expected_len);
    }

    // 0xa4: decode both bodies and compare only actor_id.
    let good_adds = record_bodies(&good_plan, Rung::ClientAddEntry);
    let bad_adds = record_bodies(&bad_plan, Rung::ClientAddEntry);
    assert_eq!(good_adds.len(), 2);
    assert_eq!(bad_adds.len(), 2);
    for ((good_wire, good_body), (bad_wire, bad_body)) in good_adds.iter().zip(&bad_adds) {
        assert_eq!(*good_wire, CLIENT_ADD_ENTRY_WIRE_ID);
        assert_eq!(*bad_wire, CLIENT_ADD_ENTRY_WIRE_ID);
        assert_eq!(good_body.len(), 16, "fixed 16-byte actor body");
        assert_eq!(bad_body.len(), 16, "fixed 16-byte actor body");
        let good_card = MsgClientAddEntry::decode(good_body).expect("0xa4 decodes");
        let bad_card = MsgClientAddEntry::decode(bad_body).expect("0xa4 decodes");
        assert_eq!(good_card.actor_id, good);
        assert_eq!(bad_card.actor_id, bad);
    }

    // 0x18a6: one decoded field names the actor; every other field is equal.
    let good_grid = record_bodies(&good_plan, Rung::GridTracking);
    let bad_grid = record_bodies(&bad_plan, Rung::GridTracking);
    assert_eq!(good_grid.len(), 1);
    assert_eq!(bad_grid.len(), 1);
    let good_grid_card =
        MsgGridTrackingUpdatePhasing::decode(&good_grid[0].1).expect("0x18a6 decodes");
    let bad_grid_card =
        MsgGridTrackingUpdatePhasing::decode(&bad_grid[0].1).expect("0x18a6 decodes");
    let mut expected_grid = good_grid_card.clone();
    expected_grid.local_actor_id_word0 = bad_grid_card.local_actor_id_word0;
    assert_eq!(expected_grid, bad_grid_card);
    let mut word0 = [0_u8; 8];
    word0.copy_from_slice(&bad[..8]);
    assert_eq!(
        bad_grid_card.local_actor_id_word0,
        u64::from_le_bytes(word0)
    );

    // Every actor-independent card decodes to equal fields.
    assert_eq!(
        FlowWorldEntryRungCalendarConnected::decode(
            &split_payload(&rung_records(&good_plan, Rung::CalendarConnected)).1
        )
        .expect("0x40a decodes"),
        FlowWorldEntryRungCalendarConnected::decode(
            &split_payload(&rung_records(&bad_plan, Rung::CalendarConnected)).1
        )
        .expect("0x40a decodes"),
    );
    assert_eq!(
        FlowWorldEntryRungCoatlicueTiming::decode(
            &split_payload(&rung_records(&good_plan, Rung::CoatlicueTiming)).1
        )
        .expect("0x1be decodes"),
        FlowWorldEntryRungCoatlicueTiming::decode(
            &split_payload(&rung_records(&bad_plan, Rung::CoatlicueTiming)).1
        )
        .expect("0x1be decodes"),
    );
    assert_eq!(
        FlowWorldEntryRungSelfIdentification::decode(
            &split_payload(&rung_records(&good_plan, Rung::SelfIdentification)).1
        )
        .expect("0x65c decodes"),
        FlowWorldEntryRungSelfIdentification::decode(
            &split_payload(&rung_records(&bad_plan, Rung::SelfIdentification)).1
        )
        .expect("0x65c decodes"),
    );
    assert_eq!(
        MsgTimeSynch0x14f::decode(&split_payload(&rung_records(&good_plan, Rung::TimeSynch)).1)
            .expect("0x14f decodes"),
        MsgTimeSynch0x14f::decode(&split_payload(&rung_records(&bad_plan, Rung::TimeSynch)).1)
            .expect("0x14f decodes"),
    );
    assert_eq!(
        FlowWorldEntryRungLevelInfo::decode(
            &split_payload(&rung_records(&good_plan, Rung::LevelInfo)).1
        )
        .expect("0x663 decodes"),
        FlowWorldEntryRungLevelInfo::decode(
            &split_payload(&rung_records(&bad_plan, Rung::LevelInfo)).1
        )
        .expect("0x663 decodes"),
    );

    // First state rung decodes equal.
    let state_inner = |plan: &PostV3Ladder| {
        let framed = plan.rung_payload(Rung::State);
        let vlq_len = 1 + framed[0].leading_ones() as usize;
        assert_eq!(&framed[vlq_len..vlq_len + 3], &[0x00, 0x01, 0x08]);
        framed[vlq_len..].to_vec()
    };
    let extents: Vec<FragmentExtent> = state_extents()
        .iter()
        .map(|&(key, type_index, payload_len)| FragmentExtent {
            key,
            type_index,
            payload_len,
        })
        .collect();
    let good_state = Bundle::<LocalPlayerState>::decode(&state_inner(&good_plan), &extents)
        .expect("good state decodes");
    let bad_state = Bundle::<LocalPlayerState>::decode(&state_inner(&bad_plan), &extents)
        .expect("bad state decodes");
    assert_eq!(good_state, bad_state);

    // Spawn baseline: same 46,407-byte body and 43 chunks; every decoded fragment
    // equals except GDE metadata's actor_id.
    let spawn_inner = |plan: &PostV3Ladder| {
        let payload = plan.rung_payload(Rung::Spawn);
        let vlq_len = 1 + payload[0].leading_ones() as usize;
        assert_eq!(vlq_len, 3, "VLQ32(46407) is three bytes");
        assert_eq!(payload.len(), 3 + 46_407);
        payload[vlq_len..].to_vec()
    };
    let good_spawn_inner = spawn_inner(&good_plan);
    let bad_spawn_inner = spawn_inner(&bad_plan);
    assert_eq!(good_spawn_inner.len(), bad_spawn_inner.len());
    let spawn_diffs: Vec<usize> = (0..good_spawn_inner.len())
        .filter(|&at| good_spawn_inner[at] != bad_spawn_inner[at])
        .collect();
    assert_eq!(spawn_diffs.len(), 16, "only the actor GUID span differs");
    let at = spawn_diffs[0];
    assert_eq!(spawn_diffs, (at..at + 16).collect::<Vec<_>>());
    assert_eq!(&good_spawn_inner[at..at + 16], &good);
    assert_eq!(&bad_spawn_inner[at..at + 16], &bad);
    let good_spawn =
        Bundle::<SpawnBaselineState>::decode(&good_spawn_inner, &SPAWN_BASELINE_EXTENTS)
            .expect("good spawn decodes");
    let bad_spawn = Bundle::<SpawnBaselineState>::decode(&bad_spawn_inner, &SPAWN_BASELINE_EXTENTS)
        .expect("bad spawn decodes");
    let good_components: Vec<_> = good_spawn.components().collect();
    let bad_components: Vec<_> = bad_spawn.components().collect();
    assert_eq!(good_components.len(), bad_components.len());
    for (good_component, bad_component) in good_components.iter().zip(&bad_components) {
        if good_component.gde_metadata().is_some() {
            let mut expected = (*good_component).clone();
            expected
                .gde_metadata_mut()
                .expect("gde metadata")
                .set_actor_id(bad);
            assert_eq!(&expected, *bad_component);
        } else {
            assert_eq!(*good_component, *bad_component);
        }
    }
    assert_eq!(
        good_spawn
            .components()
            .find_map(SpawnBaselineState::gde_metadata)
            .expect("good actor")
            .actor_id(),
        good
    );
    assert_eq!(
        bad_spawn
            .components()
            .find_map(SpawnBaselineState::gde_metadata)
            .expect("bad actor")
            .actor_id(),
        bad
    );
}

#[test]
fn remote_presence_waits_for_a_slot_and_removes_only_shown_actors() {
    let clock = 0x9947_9CB9;
    let mut session = armed_session(clock);
    let last_offset = ladder()
        .records()
        .last()
        .map(everfall_world::PlannedRecord::offset_ms)
        .expect("the plan has records");
    for elapsed in 0..=last_offset {
        tick_with_talking_peer(&mut session, clock + elapsed).expect("drain plan");
    }
    let now = clock + last_offset + 10;
    let unseen = [0x44_u8; 16];
    session.queue_remote_change(RemoteActorChange::Absent { actor: unseen });
    assert_eq!(session.pending_remote_len(), 1);
    let absent = tick_with_talking_peer(&mut session, now).expect("unseen absent tick");
    assert!(
        absent.is_empty(),
        "a never-shown actor needs no 0xa8 datagram: {absent:?}"
    );
    assert_eq!(session.pending_remote_len(), 0);

    let actors: Vec<[u8; 16]> = (0_u8..39)
        .map(|index| {
            let mut actor = [0_u8; 16];
            actor[0] = index * 2;
            actor[15] = index + 1;
            actor
        })
        .collect();
    for actor in &actors {
        session.queue_remote_change(RemoteActorChange::Present {
            actor: *actor,
            player: player(),
            position: PlanarPoint::new(9342.75, 2787.5),
            height: 87.5,
            pose: standing(clock),
            at_ms: now,
        });
    }
    let mut at = now;
    for _ in 0..8_000 {
        at += everfall_world::ladder::CHUNK_GAP_MS;
        tick_with_talking_peer(&mut session, at).expect("remote pump");
        if session.shown_remote_actors().count() == 38 {
            break;
        }
    }
    let shown: BTreeSet<[u8; 16]> = session.shown_remote_actors().collect();
    assert_eq!(shown.len(), 38, "record ids 90..=127 hold 38 actors");
    assert!(
        session.pending_remote_len() >= 1,
        "the 39th actor waits (plus periodic refreshes of shown actors)"
    );
    let waiting = actors[38];
    assert!(!shown.contains(&waiting));

    let freed = *shown.iter().next().expect("a shown actor");
    session.queue_remote_change(RemoteActorChange::Absent { actor: freed });
    for _ in 0..1_000 {
        at += everfall_world::ladder::CHUNK_GAP_MS;
        tick_with_talking_peer(&mut session, at).expect("freed slot pump");
        let shown: BTreeSet<[u8; 16]> = session.shown_remote_actors().collect();
        if shown.contains(&waiting) && !shown.contains(&freed) {
            break;
        }
    }
    let shown: BTreeSet<[u8; 16]> = session.shown_remote_actors().collect();
    assert_eq!(shown.len(), 38);
    assert!(
        shown.contains(&waiting),
        "freed slot goes to the waiting actor"
    );
    assert!(!shown.contains(&freed));
}

#[test]
fn remote_aim_layer_is_sent_and_invalid_action_falls_back_neutral() {
    let remote =
        RemoteActorTemplate::from_captured(&bundle_body("0x8a_T0x8_R.bin"), &spawn_baseline())
            .expect("remote fixture");
    let look = Look {
        yaw: 0.0,
        pitch: 0.0,
    };
    let mut pose = Pose::standing(look, 100);
    pose.upper_body = Playing {
        state: 35,
        state_since_ms: 100,
        sequence: Some(4248),
        sequence_since_ms: 100,
    };
    pose.aim = Some(Playing {
        state: 45,
        state_since_ms: 100,
        sequence: Some(405),
        sequence_since_ms: 100,
    });
    let update = RemoteActorUpdate {
        actor: [0x5a_u8; 16],
        interest_id: 90,
        player: player(),
        position: PlanarPoint::new(9342.75, 2787.5),
        height: 87.5,
        pose,
        index: 0,
        layers: [LayerProgress {
            state_began_index: 0,
            seconds: 0.0,
        }; 3],
        world_time_us: 0,
    };
    let rendered = remote.render(&update, 1).expect("aim render");
    let alc = rendered
        .components()
        .find_map(RemoteActorState::alc)
        .expect("movement");
    let (aim, _) = alc.aim();
    let state = aim.state;
    let sequence = aim.sequence;
    assert_eq!(state, Some(45));
    assert_eq!(sequence, Some(405));

    let clock = 0x9947_9CB9;
    let mut session = armed_session(clock);
    let last_offset = ladder()
        .records()
        .last()
        .map(everfall_world::PlannedRecord::offset_ms)
        .expect("plan records");
    for elapsed in 0..=last_offset {
        tick_with_talking_peer(&mut session, clock + elapsed).expect("drain plan");
    }
    let actor = [0x5b; 16];
    let now = clock + last_offset + 10;
    let mut bad = standing(clock);
    bad.upper_body.state = 99;
    session.queue_remote_change(RemoteActorChange::Present {
        actor,
        player: player(),
        position: PlanarPoint::new(9342.75, 2787.5),
        height: 87.5,
        pose: bad,
        at_ms: now,
    });
    let _ = tick_with_talking_peer(&mut session, now).expect("add");
    let _ = session.tick(now + CHUNK_GAP_MS).expect("bad pose tick");
    assert_eq!(session.invalid_action_poses(), 1);
    assert_eq!(session.pending_remote_len(), 0);
}

#[test]
fn idle_remote_actor_keeps_the_captured_empty_aim_layer() {
    let body = bundle_body("0x8a_T0x8_R.bin");
    let captured = Bundle::<RemoteActorState>::decode(&body, &RemoteActorState::EXTENTS)
        .expect("captured remote state");
    let captured_aim = captured
        .components()
        .find_map(RemoteActorState::alc)
        .expect("captured movement")
        .aim();
    let remote = RemoteActorTemplate::from_captured(&body, &spawn_baseline()).expect("template");
    let update = RemoteActorUpdate {
        actor: [0x5a_u8; 16],
        interest_id: 90,
        player: player(),
        position: PlanarPoint::new(9342.75, 2787.5),
        height: 87.5,
        pose: standing(0),
        index: 0,
        layers: [LayerProgress {
            state_began_index: 0,
            seconds: 0.0,
        }; 3],
        world_time_us: 0,
    };
    let rendered = remote.render(&update, 1).expect("idle render");
    let aim = rendered
        .components()
        .find_map(RemoteActorState::alc)
        .expect("movement")
        .aim();
    assert_eq!(aim.0.state, captured_aim.0.state);
    assert_eq!(aim.0.started, captured_aim.0.started);
    assert_eq!(aim.0.sequence, captured_aim.0.sequence);
    assert_eq!(
        aim.1.seconds().to_bits(),
        captured_aim.1.seconds().to_bits()
    );
    assert_eq!(aim.0.state, None);
    assert_eq!(aim.1.seconds(), 0.0);
}
