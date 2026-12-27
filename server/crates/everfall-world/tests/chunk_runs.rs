//! A channel-0 chunk run must stay contiguous on its channel. The December 4
//! bundle 157 incident mixed a reliable ping and a system clock sync with
//! chunks. Only the unreliable channel-3 clock has independent sequencing.

use std::fs;
use std::path::PathBuf;

use everfall_wire::{
    Compression, Datagram, Envelope, MF_CHUNKS, MessageRecord, SM_CLOCK_SYNC, SYSTEM_CHANNEL,
};
use everfall_world::Decision;
use everfall_world::ladder::{
    CapturedRungs, HEARTBEAT_PERIOD_MS, MESSAGE_INTERVAL_MS, PostV3Ladder, STATE_STREAM_PERIOD_MS,
};
use everfall_world::rep::RepSession;

const CONNECT_REQUEST: &str =
    "80010002a00005030000ffff0000000501880006ffff000000050101880002ffff2006";
const V3_REGISTRATION: &str = "81010005f00205045b000300000000890bd9290000099d0c00090200f00e0113970c0a5d06000000040436303331000000030334303000000002010e00f00501074a6176656c696e00000005073630303431351800f23700085b52455441494c5d00287369673a31373134383230302d616238662d343032302d393934322d3666636338376362663966340e3132372e302e302e313a393030302430300200102d0700702d343030302d380500000f00030200333124310100102d08000b0500040200ff473d616d7a6e312e646576656c6f706572506572736f6e6149642e66633930366330372d343261322d326464312d663539662d39633536636634663231326300103b321137363536313139373936303238373933300024d300116000006ace96fe0400045701520a000001010d002f01015b0003af8620737465616d7c61350200ffffad506135613561";

/// Simulated coarse poll at the server's 20 ms tick.
const POLL_MS: u32 = 20;

/// The `0x08` state bundle's own type, the record the stream runs.
const STATE_WIRE_ID: u32 = 0x08;

/// `PlayerManagerSelfIdentificationMsg`, the plan's 12-chunk rung.
const SELF_IDENT_WIRE_ID: u32 = 0x65c;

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

fn wire_body(wire_id: u32) -> Vec<u8> {
    let text = read("research/fixtures/wire/wire-bodies.json");
    let needle = format!("\"wire_id\": {wire_id},");
    let at = text.find(&needle).expect("wire id present");
    let key = "\"body\": \"";
    let body_at = text[at..].find(key).expect("body after the id") + key.len() + at;
    let rest = &text[body_at..];
    hex_bytes(&rest[..rest.find('"').expect("closing quote after body")])
}

fn bundle_body(source: &str) -> Vec<u8> {
    let text = read("research/fixtures/wire/wire-fixtures.json");
    let needle = format!("\"source\": \"{source}\"");
    let at = text.find(&needle).expect("bundle source present");
    let key = "\"body\": \"";
    let body_at = text[..at].rfind(key).expect("body before source") + key.len();
    let rest = &text[body_at..];
    let end = rest.find('"').expect("closing quote after body");
    hex_bytes(&rest[..end])
}

fn state_bundle_bodies() -> [Vec<u8>; 4] {
    [
        bundle_body("0x98_T0x8_R.bin"),
        bundle_body("0x9a_T0x8_R.bin"),
        bundle_body("0x9c_T0x8_R.bin"),
        bundle_body("0x9e_T0x8_R.bin"),
    ]
}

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
    out
}

fn number(field: &str) -> u64 {
    field
        .trim_end_matches(',')
        .parse()
        .expect("a number in the measured layout")
}

fn spawn_baseline() -> Vec<u8> {
    let body = wire_body(8);
    assert_eq!(body.len(), 46_404);
    let mut full = vec![0x00, 0x01, 0x08];
    full.extend_from_slice(&body);
    full
}

fn captured_actor_guid() -> [u8; 16] {
    wire_body(0xa4)
        .try_into()
        .expect("the 0xa4 body is the 16-byte actor GUID")
}

fn ladder() -> PostV3Ladder {
    let states = state_bundle_bodies();
    PostV3Ladder::from_captured(
        &CapturedRungs {
            ping: &wire_body(0x15d),
            calendar_connected: &wire_body(0x40a),
            coatlicue_timing: &wire_body(0x1be),
            self_identification: &wire_body(0x65c),
            client_add_entry: &wire_body(0xa4),
            time_synch: &wire_body(0x14f),
            grid_tracking: &wire_body(0x18a6),
            level_info: &wire_body(0x663),
            spawn_baseline: &spawn_baseline(),
            state_bundles: [&states[0], &states[1], &states[2], &states[3]],
            actor_guid: captured_actor_guid(),
        },
        &state_extents(),
        &Decision::Accepted,
    )
    .expect("the captured corpus builds the ladder")
}

/// What one datagram contributes to a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wire {
    /// One chunk of a record that declares `count` chunks in total.
    Chunk {
        /// The declared total.
        count: u16,
    },
    ClockSync,
    Foreign,
}

/// Classify one datagram from the transport's own arithmetic.
///
/// A chunked record declares `MF_CHUNKS` (0x04) and the constant total in
/// `numChunks`. The wire carries no chunk index -- every chunk is its own record with
/// its own sequence -- so a run is tracked by the declared total, which is the field
/// the client's reassembly reads.
fn classify(datagram: &[u8]) -> Wire {
    let Ok(decoded) = Datagram::decode(datagram) else {
        return Wire::Foreign;
    };
    let [record] = decoded.records() else {
        return Wire::Foreign;
    };
    if record.channel() == SYSTEM_CHANNEL
        && !record.is_reliable()
        && record.system_message_id() == Some(SM_CLOCK_SYNC)
        && record.payload().len() == 5
        && record.flags() & MF_CHUNKS == 0
    {
        return Wire::ClockSync;
    }
    if record.channel() != 0 || !record.is_reliable() || record.flags() & MF_CHUNKS == 0 {
        return Wire::Foreign;
    }
    Wire::Chunk {
        count: record.num_chunks(),
    }
}

/// The wire id a chunk announces, when its payload starts a typed envelope.
///
/// A record's first chunk starts the envelope, so its wire id can be read; every later
/// chunk starts mid-payload, which is why this is only asked of the first.
fn opened_wire_id(datagram: &[u8]) -> Option<u32> {
    let decoded = Datagram::decode(datagram).ok()?;
    let payload = decoded.records().first()?.payload();
    let first = *payload.first()?;
    let vlq_len = 1 + first.leading_ones() as usize;
    if payload.len() <= vlq_len + 2 || payload[vlq_len..vlq_len + 2] != [0x00, 0x01] {
        return None;
    }
    let wire_id = everfall_wire::Reader::new(&payload[vlq_len + 2..])
        .prefix_varint("wire_id")
        .ok()?;
    u32::try_from(wire_id).ok()
}

/// One run in progress: the declared total, how many chunks have left, and the wire
/// id of the record the first chunk announced.
#[derive(Debug, Clone, Copy)]
struct Run {
    count: u16,
    seen: u16,
    wire_id: Option<u32>,
}

impl Run {
    /// Whether this run has sent every chunk it declared.
    const fn is_complete(self) -> bool {
        self.seen == self.count
    }
}

/// The flag byte of a datagram's first record, for a failure message.
fn first_record_flags(datagram: &[u8]) -> Option<u8> {
    Datagram::decode(datagram).ok().and_then(|decoded| {
        decoded
            .records()
            .first()
            .map(everfall_wire::MessageRecord::flags)
    })
}

/// Walk one session past `window` milliseconds and assert that every chunked record
/// leaves as one uninterrupted run.
///
/// The rule: once a chunked record's first chunk is on the wire, the next
/// `count - 1` channel-0 datagrams must be the rest of it, with the same declared total, and
/// only a system clock sync may intervene. The walk keeps going until the window has
/// passed AND no run is open, so a run that starts just before the window ends is
/// still observed whole instead of being reported as half sent.
///
/// Every completed run is returned, so a caller can assert the window held some.
/// Empty `SM_CT_ACKS` so the silent-probe test driver has an active peer.
fn talking_peer_ack() -> Vec<u8> {
    let record = MessageRecord::new(3, vec![0x20, 0x06]);
    Datagram::new(Envelope::new(0, Compression::Plaintext), vec![record])
        .encode()
        .expect("quiet peer")
}

fn walk(session: &mut RepSession, clock: u32, window: u32) -> Vec<Run> {
    let mut open: Option<Run> = None;
    let mut runs: Vec<Run> = Vec::new();
    let mut elapsed = 0;
    loop {
        let _ = session
            .on_app_data(&talking_peer_ack(), clock + elapsed)
            .expect("quiet peer");
        for datagram in session.tick(clock + elapsed).expect("tick") {
            let wire = classify(&datagram);
            if let Some(run) = open.as_mut() {
                match wire {
                    Wire::Chunk { count } if count == run.count => {
                        run.seen += 1;
                        assert!(
                            run.seen <= run.count,
                            "the run declared {} chunks and sent more at {elapsed} ms",
                            run.count
                        );
                        if run.is_complete() {
                            runs.push(*run);
                            open = None;
                        }
                    }
                    Wire::Chunk { count } => {
                        unreachable!(
                            "a run declaring {count} chunks started at {elapsed} ms while chunk {} \
                             of {} was owed: a record that is not this run's next chunk reached \
                             the wire",
                            run.seen, run.count
                        );
                    }
                    Wire::ClockSync => continue,
                    Wire::Foreign => {
                        unreachable!(
                            "a {} byte record that is not a chunk split the run at {elapsed} ms: \
                             chunk {} of {} was owed ({})",
                            datagram.len(),
                            run.seen,
                            run.count,
                            first_record_flags(&datagram)
                                .map_or_else(String::new, |flags| format!("flags {flags:#04x}"))
                        );
                    }
                }
                continue;
            }
            if let Wire::Chunk { count } = wire {
                open = Some(Run {
                    count,
                    seen: 1,
                    wire_id: opened_wire_id(&datagram),
                });
            }
        }
        if elapsed >= window && open.is_none() {
            break;
        }
        assert!(
            elapsed <= window.saturating_add(HEARTBEAT_PERIOD_MS),
            "a run never closed: the session keeps opening chunks: {:?}",
            open.map(|run| (run.count, run.seen))
        );
        elapsed += POLL_MS;
    }
    runs
}

/// A session that has answered the connect request and the V3 registration.
fn armed(clock: u32) -> RepSession {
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
fn no_other_game_record_splits_a_channel_zero_chunk_run() {
    let clock = 0x9947_9CB9;
    let mut session = armed(clock);
    // Several seconds: the plan drains, then the bundle streams for four periods.
    let window = HEARTBEAT_PERIOD_MS * 2 + STATE_STREAM_PERIOD_MS * 4 + MESSAGE_INTERVAL_MS * 8;
    let runs = walk(&mut session, clock, window);

    assert!(
        runs.len() > 4,
        "the window holds several runs, so the invariant is not vacuous: {}",
        runs.len()
    );
    // The state bundle is the run that opens with a typed `0x08` envelope. The plan's
    // own state rung is the same record, so counting both is the point: a bundle ran
    // whole, which is exactly what live bundle 157 did not.
    let state_runs: Vec<&Run> = runs
        .iter()
        .filter(|run| run.wire_id == Some(STATE_WIRE_ID))
        .collect();
    assert!(
        state_runs.len() >= 2,
        "the state bundle ran whole at least twice inside the window: {}",
        state_runs.len()
    );
    assert!(
        state_runs.iter().all(|run| run.count > 1),
        "the state bundle is a chunked record, not a single datagram"
    );
}

#[test]
fn the_run_rule_also_holds_for_the_plans_own_chunked_rung() {
    // The property is not only the stream's: the plan's chunked rungs are the reason
    // the scheduler exists, and they must obey the same rule.
    let clock = 0x9947_9CB9;
    let mut session = armed(clock);
    let runs = walk(&mut session, clock, MESSAGE_INTERVAL_MS * 40);

    let self_identification = runs
        .iter()
        .filter(|run| run.wire_id == Some(SELF_IDENT_WIRE_ID))
        .count();
    assert_eq!(
        self_identification, 1,
        "the 12-chunk self-identification rung ran whole, once"
    );
    assert!(
        runs.len() >= 2,
        "the plan's 0x65c and the state rung both ran whole inside the window: {}",
        runs.len()
    );
}
