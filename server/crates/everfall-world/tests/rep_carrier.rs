//! The REP carrier layer, replayed against REAL captured datagrams.
//!
//! Source of the bytes below:
//!
//! * the `SM_CONNECT_REQUEST` is the `app-data handshake seq 2` datagram in
//!   `server/crates/everfall-wire/tests/fixtures/carrier_datagrams.rs`, lifted
//!   verbatim from `.azoth/logs/world.log` (session 2026-10-19T20:52:39Z, client
//!   build `1.400.6031.6004151`); and
//! * the V3 registration request is the compressed (`0x81`) datagram at envelope
//!   sequence 5 in `.azoth/logs/world.log.fix2` (2026-10-13), the client's
//!   `RegistrationRequestV3Msg` retry body carrying session
//!   `17148200-ab8f-4020-9942-6fcc87cbf9f4`.
//!
//! The expected replies are the reference's own bytes
//! (`services/world/src/azoth_world/rep.py::handle_app_data`), so the Rust path is
//! checked against the implementation it was ported from, including the
//! registration body's 32-byte token: the client's session uuid without dashes
//! (`17148200ab8f402099426fcc87cbf9f4`), read from the request's `client_signature`.

use everfall_wire::{
    Compression, DEFAULT_WELCOME, Datagram, Envelope, MessageRecord, SM_CONNECT_REQUEST,
    SYSTEM_CHANNEL,
};
use everfall_world::{
    CONNECT_REPLY_COOLDOWN_MS, ConnectReply, MAX_CONNECT_REPLIES_BEFORE_V3,
    REGISTRATION_REQUEST_WIRE_ID, RepRequest, RepSession, SERVER_VERSION, handle_app_data,
};

/// The real `SM_CONNECT_REQUEST` datagram, envelope sequence 2.
const CONNECT_REQUEST: &str =
    "80010002a00005030000ffff0000000501880006ffff000000050101880002ffff2006";

/// The real V3 registration request datagram, envelope sequence 5 (LZ4 `0x81`).
const V3_REGISTRATION: &str = "81010005f00205045b000300000000890bd9290000099d0c00090200f00e0113970c0a5d06000000040436303331000000030334303000000002010e00f00501074a6176656c696e00000005073630303431351800f23700085b52455441494c5d00287369673a31373134383230302d616238662d343032302d393934322d3666636338376362663966340e3132372e302e302e313a393030302430300200102d0700702d343030302d380500000f00030200333124310100102d08000b0500040200ff473d616d7a6e312e646576656c6f706572506572736f6e6149642e66633930366330372d343261322d326464312d663539662d39633536636634663231326300103b321137363536313139373936303238373933300024d300116000006ace96fe0400045701520a000001010d002f01015b0003af8620737465616d7c61350200ffffad506135613561";

/// A real stand-alone `SM_CT_ACKS` datagram, envelope sequence 6.
const CT_ACKS_ONLY: &str = "80010006200006030000ffff400006000206";

/// The reference's acceptance flight for [`CONNECT_REQUEST`] (clock `0x99479cb9`).
const EXPECTED_FLIGHT: &str =
    "80010002200005030000ffff99479cb90421000503000100000000000502180006400002000206";

/// The expected registration response built from the `flow.world-entry.rung.registration` card.
const EXPECTED_REGISTRATION: &str = "80010006210059000000000058000103000000000b888d68706c415b203137313438323030616238663430323039393432366663633837636266396634235b52455441494c5d2e4a6176656c696e2e312e3430302e363033312e3630303431353100000000";

/// The expected stand-alone `SM_CT_ACKS` for the V3 datagram.
const EXPECTED_CT_ACKS: &str = "80010005200006030000ffff400005000506";

/// The server clock the flight is built with, so the sync bytes are fixed.
const CLOCK_MS: u32 = 0x9947_9CB9;

fn hex_bytes(hex: &str) -> Vec<u8> {
    assert!(hex.len().is_multiple_of(2), "odd hex length: {}", hex.len());
    (0..hex.len() / 2)
        .map(|index| {
            u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).expect("hex digit pair")
        })
        .collect()
}

fn connect_request_datagram(envelope_sequence: u16, payload_len: usize) -> Vec<u8> {
    assert!(payload_len >= 5, "welcome plus id");
    let mut payload = DEFAULT_WELCOME.to_vec();
    payload.resize(payload_len - 1, 1);
    payload.push(SM_CONNECT_REQUEST);
    let record = MessageRecord::new(SYSTEM_CHANNEL, payload)
        .with_connecting()
        .with_sequence(0)
        .with_reliable_sequence(0xFFFF);
    Datagram::new(
        Envelope::new(envelope_sequence, Compression::Plaintext),
        vec![record],
    )
    .encode()
    .expect("connect datagram encodes")
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, byte| {
        write!(out, "{byte:02x}").expect("formatting into a String cannot fail");
        out
    })
}

#[test]
fn a_real_connect_request_is_answered_with_the_acceptance_flight() {
    let app = hex_bytes(CONNECT_REQUEST);
    let request = RepRequest {
        app: &app,
        client_env_seq: 2,
        handshake_done: false,
        connect_reply: ConnectReply::Allowed,
        v3_done: false,
        ack_allowed: true,
        ack_first: 2,
        clock_ms: CLOCK_MS,
    };
    let replies = handle_app_data(&request).expect("flight builds");
    assert_eq!(replies.len(), 1, "the request gets exactly one reply");
    assert_eq!(hex(&replies[0]), EXPECTED_FLIGHT);
}

#[test]
fn a_real_v3_registration_is_answered_with_the_card_response() {
    let app = hex_bytes(V3_REGISTRATION);
    let request = RepRequest {
        app: &app,
        client_env_seq: 5,
        handshake_done: true,
        connect_reply: ConnectReply::Allowed,
        v3_done: false,
        ack_allowed: true,
        ack_first: 5,
        clock_ms: CLOCK_MS,
    };
    let replies = handle_app_data(&request).expect("registration builds");
    assert_eq!(replies.len(), 2, "the registration answer and its ACK");
    assert_eq!(hex(&replies[0]), EXPECTED_REGISTRATION);
    assert_eq!(hex(&replies[1]), EXPECTED_CT_ACKS);
}

#[test]
fn the_registration_reply_is_the_card_the_atlas_names() {
    // Decode the reply's card body back through the generated codec and check that
    // every value is the one the world chose, rather than a replayed capture.
    let app = hex_bytes(V3_REGISTRATION);
    let request = RepRequest {
        app: &app,
        client_env_seq: 5,
        handshake_done: true,
        connect_reply: ConnectReply::Allowed,
        v3_done: false,
        ack_allowed: true,
        ack_first: 5,
        clock_ms: CLOCK_MS,
    };
    let reply = handle_app_data(&request)
        .expect("registration builds")
        .remove(0);

    // envelope(4) + record header(8) + VLQ32 length(1) + marker(2) + type(1)
    let body = &reply[16..];
    let card = everfall_wire::generated::FlowWorldEntryRungRegistration::decode(body)
        .expect("the reply body is the registration card");
    assert_eq!(card.server_version, SERVER_VERSION);
    assert_eq!(
        card.unresolved_block.len(),
        32,
        "the session uuid as 32 hex characters"
    );
    assert_eq!(
        card.unresolved_block.id(),
        "flow.world-entry.rung.registration.unresolved_block"
    );
    assert!(!card.trailing_bool_0 && !card.trailing_bool_3);
}

#[test]
fn a_datagram_without_the_handshake_messages_is_not_answered() {
    let app = hex_bytes(CT_ACKS_ONLY);
    let request = RepRequest {
        app: &app,
        client_env_seq: 6,
        handshake_done: false,
        connect_reply: ConnectReply::Allowed,
        v3_done: false,
        ack_allowed: true,
        ack_first: 6,
        clock_ms: CLOCK_MS,
    };
    assert!(handle_app_data(&request).expect("no replies").is_empty());
}

#[test]
fn a_repeated_connect_request_is_answered_again_with_the_same_flight() {
    // The client's Carrier resends its CONNECT_REQUEST until one of our datagrams
    // is acknowledged, and the answer is what puts a Carrier connection in state 2
    // (`conn->m_state = CST_CONNECTED`, the reference's note on
    // `carrier_state_datagram`). A late request therefore gets the same flight, not
    // silence: the acceptance flight is idempotent, so re-sending it cannot wedge
    // the session.
    let app = hex_bytes(CONNECT_REQUEST);
    let request = RepRequest {
        app: &app,
        client_env_seq: 2,
        handshake_done: true,
        connect_reply: ConnectReply::Allowed,
        v3_done: false,
        ack_allowed: true,
        ack_first: 2,
        clock_ms: CLOCK_MS,
    };
    let replies = handle_app_data(&request).expect("flight builds");
    assert_eq!(replies.len(), 1, "a late request still gets one answer");
    assert_eq!(
        hex(&replies[0]),
        EXPECTED_FLIGHT,
        "the flight is the reference's bytes, byte for byte"
    );
}

#[test]
fn a_connect_request_inside_the_cooldown_gets_no_second_flight() {
    let app = hex_bytes(CONNECT_REQUEST);
    let request = RepRequest {
        app: &app,
        client_env_seq: 2,
        handshake_done: true,
        connect_reply: ConnectReply::Cooldown,
        v3_done: false,
        ack_allowed: true,
        ack_first: 2,
        clock_ms: CLOCK_MS,
    };
    assert!(handle_app_data(&request).expect("no replies").is_empty());
}

#[test]
fn a_live_session_answers_a_repeated_connect_request_once_per_cooldown() {
    // The retransmit cadence is the client's own: `DefaultTrafficControl` gives up
    // on a lost datagram after 1000 ms, so at most one answer per second reaches a
    // client that keeps asking. This is the shape a second, late Carrier connection
    // handshake takes, and the reason it must not be answered on every datagram.
    let app = hex_bytes(CONNECT_REQUEST);
    let mut session = RepSession::new();

    let first = session.on_app_data(&app, CLOCK_MS).expect("flight builds");
    assert_eq!(first.len(), 1);
    assert_eq!(session.connect_replies(), 1);
    let registration = session
        .on_app_data(&hex_bytes(V3_REGISTRATION), CLOCK_MS + 100)
        .expect("registration builds");
    assert!(
        registration
            .iter()
            .any(|reply| hex(reply) == EXPECTED_REGISTRATION)
    );

    let inside = session
        .on_app_data(&app, CLOCK_MS + CONNECT_REPLY_COOLDOWN_MS - 1)
        .expect("no replies inside the cooldown");
    assert!(inside.is_empty(), "the cooldown suppresses the repeat");
    assert_eq!(session.connect_replies(), 1);

    let after = session
        .on_app_data(&app, CLOCK_MS + CONNECT_REPLY_COOLDOWN_MS)
        .expect("flight rebuilds");
    assert_eq!(
        after.len(),
        1,
        "the next request past the cooldown is answered"
    );
    assert_eq!(session.connect_replies(), 2);
    // The flight is idempotent in SHAPE, not byte for byte: two of its fields are
    // facts about the moment of the answer, and both are meant to move. The sync
    // record carries the server clock of that instant, and the piggybacked
    // `SM_CT_ACKS` carries the sliding inbound range. Everything the client acts on
    // - the envelope's echoed sequence, the channel, the flag bytes, the record
    // order and the welcome payload - is identical.
    let first_flight = Datagram::decode(&first[0]).expect("the flight is Carrier framing");
    let repeat_flight = Datagram::decode(&after[0]).expect("the repeat is Carrier framing");
    assert_eq!(
        repeat_flight.envelope().sequence(),
        first_flight.envelope().sequence(),
        "both answers echo the client's envelope sequence"
    );
    let shape = |datagram: &Datagram| {
        datagram
            .records()
            .iter()
            .map(|record| (record.channel(), record.flags(), record.payload().len()))
            .collect::<Vec<_>>()
    };
    assert_eq!(shape(&repeat_flight), shape(&first_flight));
}

#[test]
fn delayed_handshake_batch_is_fully_answered_and_registers_once() {
    // Shape of the captured 1 s delayed-handshake batch: 10 connect requests
    // with growing payloads, each in its own envelope, flushed together.
    let mut session = RepSession::new();
    for (offset, payload_len) in (5..=14).enumerate() {
        let envelope = 2 + u16::try_from(offset).expect("envelope offset");
        let datagram = connect_request_datagram(envelope, payload_len);
        let replies = session
            .on_app_data(&datagram, CLOCK_MS)
            .expect("acceptance flight builds");
        assert_eq!(replies.len(), 1, "connect request in envelope {envelope}");
        let flight = Datagram::decode(&replies[0]).expect("acceptance is Carrier framing");
        assert_eq!(
            flight.envelope().sequence(),
            envelope,
            "reply matches the request envelope"
        );
    }

    let v3 = hex_bytes(V3_REGISTRATION);
    let first = session
        .on_app_data(&v3, CLOCK_MS + 100)
        .expect("registration builds");
    assert_eq!(first.len(), 2, "registration answer and its ACK");
    assert_eq!(hex(&first[0]), EXPECTED_REGISTRATION);
    let second = session
        .on_app_data(&v3, CLOCK_MS + 200)
        .expect("repeat registration is harmless");
    let registrations = first
        .iter()
        .chain(second.iter())
        .filter(|reply| hex(reply) == EXPECTED_REGISTRATION)
        .count();
    assert_eq!(registrations, 1, "V3 registers exactly once");
    assert!(session.v3_responded());
    assert_eq!(session.character_id(), Some([0x11; 16]));
    assert!(session.session_uuid().is_some());
    assert_eq!(session.connect_replies(), 10);
}

#[test]
fn normal_entry_replies_are_byte_identical() {
    let mut session = RepSession::new();
    let flight = session
        .on_app_data(&hex_bytes(CONNECT_REQUEST), CLOCK_MS)
        .expect("flight builds");
    assert_eq!(flight.len(), 1);
    assert_eq!(hex(&flight[0]), EXPECTED_FLIGHT);

    let registration = session
        .on_app_data(&hex_bytes(V3_REGISTRATION), CLOCK_MS + 100)
        .expect("registration builds");
    assert_eq!(registration.len(), 2);
    assert_eq!(hex(&registration[0]), EXPECTED_REGISTRATION);
    assert_eq!(
        hex(&registration[1]),
        "80010005200006030000ffff400005000406",
        "session ACK covers the two inbound envelopes (2 and 5)"
    );
}

#[test]
fn pre_registration_connect_replies_fall_back_to_one_per_second() {
    let mut session = RepSession::new();
    let burst = usize::try_from(MAX_CONNECT_REPLIES_BEFORE_V3).expect("bound");
    let mut answered = 0;
    for index in 0..burst + 8 {
        let envelope = 1000 + u16::try_from(index).expect("offset");
        let datagram = connect_request_datagram(envelope, 5 + index % 10);
        answered += session
            .on_app_data(&datagram, CLOCK_MS)
            .expect("connect request")
            .len();
    }
    assert_eq!(answered, burst, "pre-registration burst is bounded");
    assert_eq!(session.connect_replies(), MAX_CONNECT_REPLIES_BEFORE_V3);

    // After the burst it falls back to one reply per second, not permanent silence.
    let extra = session
        .on_app_data(&connect_request_datagram(2000, 5), CLOCK_MS)
        .expect("request at the burst bound");
    assert!(extra.is_empty(), "fallback cooldown starts after the burst");
    let next = session
        .on_app_data(
            &connect_request_datagram(2001, 5),
            CLOCK_MS + CONNECT_REPLY_COOLDOWN_MS,
        )
        .expect("fallback reply after one second");
    assert_eq!(next.len(), 1, "one fallback reply after one second");
    assert_eq!(session.connect_replies(), MAX_CONNECT_REPLIES_BEFORE_V3 + 1);
    let inside = session
        .on_app_data(
            &connect_request_datagram(2002, 5),
            CLOCK_MS + CONNECT_REPLY_COOLDOWN_MS * 2 - 1,
        )
        .expect("inside fallback cooldown");
    assert!(inside.is_empty(), "fallback stays one reply per second");
    let next_second = session
        .on_app_data(
            &connect_request_datagram(2003, 5),
            CLOCK_MS + CONNECT_REPLY_COOLDOWN_MS * 2,
        )
        .expect("second fallback reply");
    assert_eq!(next_second.len(), 1);
    assert_eq!(session.connect_replies(), MAX_CONNECT_REPLIES_BEFORE_V3 + 2);

    let registration = session
        .on_app_data(
            &hex_bytes(V3_REGISTRATION),
            CLOCK_MS + CONNECT_REPLY_COOLDOWN_MS * 2 + 100,
        )
        .expect("registration still builds");
    assert!(
        registration
            .iter()
            .any(|reply| hex(reply) == EXPECTED_REGISTRATION)
    );
    assert!(session.v3_responded());
}

#[test]
fn repeated_connect_request_after_registration_changes_nothing() {
    let mut session = RepSession::new();
    let first = session
        .on_app_data(&hex_bytes(CONNECT_REQUEST), CLOCK_MS)
        .expect("flight builds");
    assert_eq!(first.len(), 1);
    let registration = session
        .on_app_data(&hex_bytes(V3_REGISTRATION), CLOCK_MS + 100)
        .expect("registration builds");
    assert!(
        registration
            .iter()
            .any(|reply| hex(reply) == EXPECTED_REGISTRATION)
    );
    let before = (
        session.handshake_done(),
        session.v3_responded(),
        session.connect_replies(),
        session.character_id(),
        session.session_uuid(),
        session.world_id(),
    );

    let inside = session
        .on_app_data(
            &hex_bytes(CONNECT_REQUEST),
            CLOCK_MS + CONNECT_REPLY_COOLDOWN_MS - 1,
        )
        .expect("cooldown request");
    assert!(inside.is_empty(), "inside the cooldown stays silent");
    let after = session
        .on_app_data(
            &hex_bytes(CONNECT_REQUEST),
            CLOCK_MS + CONNECT_REPLY_COOLDOWN_MS,
        )
        .expect("repeat after cooldown");
    assert_eq!(after.len(), 1, "today's answer after the cooldown");
    assert_eq!(
        (
            session.handshake_done(),
            session.v3_responded(),
            session.character_id(),
            session.session_uuid(),
            session.world_id(),
        ),
        (before.0, before.1, before.3, before.4, before.5),
        "repeated request changes no connection or registration state"
    );
    assert_eq!(session.connect_replies(), before.2 + 1);
}

#[test]
fn retransmitted_pre_registration_request_keeps_one_connection_state() {
    let mut session = RepSession::new();
    let app = hex_bytes(CONNECT_REQUEST);
    let first = session.on_app_data(&app, CLOCK_MS).expect("first flight");
    let second = session
        .on_app_data(&app, CLOCK_MS + 1)
        .expect("retransmitted flight");
    assert_eq!(first.len(), 1);
    assert_eq!(second.len(), 1);
    assert_eq!(
        session.connect_replies(),
        2,
        "one counted reply per datagram"
    );
    assert!(session.handshake_done());
    assert!(!session.v3_responded());
    assert_eq!(session.character_id(), None);
    assert_eq!(session.session_uuid(), None);
    assert_eq!(session.world_id(), None);

    let registration = session
        .on_app_data(&hex_bytes(V3_REGISTRATION), CLOCK_MS + 100)
        .expect("registration builds");
    assert!(
        registration
            .iter()
            .any(|reply| hex(reply) == EXPECTED_REGISTRATION)
    );
    assert_eq!(session.character_id(), Some([0x11; 16]));
}

#[test]
fn the_registration_type_is_the_uncarded_request_the_card_aliases() {
    assert_eq!(REGISTRATION_REQUEST_WIRE_ID, 0x13);
}

#[test]
fn a_session_answers_the_flight_then_the_registration() {
    let mut session = RepSession::new();
    assert!(!session.handshake_done() && !session.v3_responded());

    let flight = session
        .on_app_data(&hex_bytes(CONNECT_REQUEST), CLOCK_MS)
        .expect("flight builds");
    assert_eq!(flight.len(), 1);
    assert!(session.handshake_done());

    let registration = session
        .on_app_data(&hex_bytes(V3_REGISTRATION), CLOCK_MS + 100)
        .expect("registration builds");
    assert_eq!(registration.len(), 2);
    assert!(session.v3_responded());
}

#[test]
fn two_connect_requests_in_one_datagram_count_as_one_reply() {
    let mut session = RepSession::new();
    let replies = session
        .on_app_data(&hex_bytes(CONNECT_REQUEST), CLOCK_MS)
        .expect("two requests in one datagram");
    assert_eq!(
        replies.len(),
        1,
        "only the first request of a datagram is answered"
    );
    assert_eq!(
        session.connect_replies(),
        1,
        "one reply counted for the datagram"
    );
    let registration = session
        .on_app_data(&hex_bytes(V3_REGISTRATION), CLOCK_MS + 100)
        .expect("registration builds");
    assert!(
        registration
            .iter()
            .any(|reply| hex(reply) == EXPECTED_REGISTRATION)
    );
}

#[test]
fn one_connect_request_per_second_before_v3_is_never_locked_out() {
    let mut session = RepSession::new();
    for step in 0..20_u32 {
        let at = CLOCK_MS + step * CONNECT_REPLY_COOLDOWN_MS;
        let replies = session
            .on_app_data(&connect_request_datagram(100 + step as u16, 5), at)
            .expect("slow pre-registration request");
        assert_eq!(replies.len(), 1, "answer at second {step}");
    }
    assert_eq!(session.connect_replies(), 20);
    let registration = session
        .on_app_data(
            &hex_bytes(V3_REGISTRATION),
            CLOCK_MS + 20 * CONNECT_REPLY_COOLDOWN_MS + 100,
        )
        .expect("registration builds");
    assert!(
        registration
            .iter()
            .any(|reply| hex(reply) == EXPECTED_REGISTRATION)
    );
}
