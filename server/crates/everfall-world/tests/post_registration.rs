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
//!   bundle, so its `0x08` bytes come from typed components, not a replay;
//! * the rungs are ordered and paced with the reference's constants, and a rung
//!   over the measured 256-byte single-record limit is split into the
//!   `MF_CHUNKS` chunks the client reassembles.
//!
//! Nothing here opens a socket: it checks the session's datagrams at the DTLS
//! boundary.

use std::fs;
use std::path::PathBuf;

use everfall_wire::generated::{FlowWorldEntryRungLevelInfo, FlowWorldEntryRungSelfIdentification};
use everfall_wire::{Compression, Datagram, Envelope, MessageRecord};
use everfall_world::Decision;
use everfall_world::ladder::{
    CHUNK_GAP_MS, CapturedRungs, HEARTBEAT_OFFSET_MS, MESSAGE_INTERVAL_MS, PostV3Ladder, Rung,
};
use everfall_world::rep::RepSession;

const PING_WIRE_ID: u32 = 0x15d;
const CALENDAR_WIRE_ID: u32 = 0x40a;
const COATLICUE_WIRE_ID: u32 = 0x1be;
const SELF_IDENT_WIRE_ID: u32 = 0x65c;
const LEVEL_INFO_WIRE_ID: u32 = 0x663;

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

/// The captured `0x9e` state bundle body, marker included.
fn state_bundle_body() -> Vec<u8> {
    let text = read("research/fixtures/wire/wire-fixtures.json");
    let needle = "\"source\": \"0x9e_T0x8_R.bin\"";
    let at = text.find(needle).expect("bundle source present");
    let body_key = "\"body\": \"";
    let body_at = text[..at].rfind(body_key).expect("body before source") + body_key.len();
    let rest = &text[body_at..];
    let end = rest.find('"').expect("closing quote after body");
    hex_bytes(&rest[..end])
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

fn ladder() -> PostV3Ladder {
    PostV3Ladder::from_captured(
        &CapturedRungs {
            ping: &wire_body(PING_WIRE_ID),
            calendar_connected: &wire_body(CALENDAR_WIRE_ID),
            coatlicue_timing: &wire_body(COATLICUE_WIRE_ID),
            self_identification: &wire_body(SELF_IDENT_WIRE_ID),
            level_info: &wire_body(LEVEL_INFO_WIRE_ID),
            state_bundle: &state_bundle_body(),
        },
        &state_extents(),
        &Decision::Accepted,
    )
    .expect("the captured corpus builds the ladder")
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
    assert_eq!(
        records
            .iter()
            .filter(|record| record.rung() == Rung::LevelInfo)
            .count(),
        1,
        "level info is a single record"
    );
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
    let keepalive = session.tick(clock).expect("tick");
    let ping = session.tick(clock + 1).expect("tick").remove(0);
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
        for datagram in session.tick(clock + elapsed).expect("tick") {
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
        plan_records_seen, 23,
        "the plan's 23 records still leave, unchanged"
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
