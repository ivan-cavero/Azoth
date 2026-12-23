//! The REP carrier layer: one decrypted datagram in, the datagrams to answer
//! with out.
//!
//! This is the world's half of the REP connection. The DTLS transport hands it
//! plaintext application datagrams; it decodes the Carrier envelope and records
//! with [`everfall_wire`], recognises the two messages that stall the client
//! before registration, and answers them:
//!
//! * a Carrier `SM_CONNECT_REQUEST` is answered with the acceptance flight
//!   (`SM_CLOCK_SYNC` + `SM_CONNECT_ACK` + `SM_CT_ACKS`), echoing the client's
//!   envelope sequence, every time the client asks and the retransmit cooldown
//!   allows it -- not only the first time; and
//! * the client's `RegistrationRequestV3Msg` (`wire 0x13`) is answered with the
//!   Atlas card `flow.world-entry.rung.registration` (`wire 0x3`), whose body the
//!   generated codec produces and which moves the client from
//!   `WaitingForREPConnection` to `WaitingForActorGameConnection`.
//!
//! Once the registration is answered the session also keeps the connection alive:
//! the reference's `maybe_keepalive` sends an `SM_CLOCK_SYNC` datagram every
//! second for the rest of the session, and without it the client's transport
//! times the server out after ten seconds of silence (`transportError 4`). That
//! keepalive takes the envelope slot immediately after the `0x3` answer, which is
//! why the post-registration ladder starts one sequence later.
//!
//! ## Why a second `SM_CONNECT_REQUEST` is answered
//!
//! `WaitingForActorGameConnection` is left when the client's Carrier connection
//! reaches state 2, and `GridMate` reaches state 2 on the `CONNECT_ACK` path
//! (`conn->m_state = CST_CONNECTED`, the sequence the reference's
//! `carrier_state_datagram` quotes from `Carrier.cpp`). Our session used to answer
//! that handshake exactly once, then go silent: every later request on the same
//! transport -- which is the only shape a second, late Carrier connection attempt
//! can take -- was dropped as "no carrier reply". The cooldown below is the
//! client's own retransmit cadence, so re-answering cannot flood it.
//!
//! It mirrors the reference's `handle_app_data` in
//! `services/world/src/azoth_world/rep.py`. Nothing here opens a socket: it takes
//! bytes and returns the bytes to send, so the DTLS loop owns the transport and
//! this owns the protocol.

use crate::{DecisionRecord, DispatchError, FrameError, World};
use core::fmt;
use everfall_sim::{ActorId, Decision, ObjectiveId, ObjectiveRequest};
use everfall_wire::generated::MsgObjectivesUpdateTrackedObjectives;
use everfall_wire::{Reader, read_actor_frame};
use std::collections::BTreeSet;

use everfall_wire::generated::{
    FlowWorldEntryRungRegistration, MsgTimeSyncDayPhase, MsgTimeSyncTimeChange,
};
use everfall_wire::{
    CarrierError, Envelope, InputError, Lz4Error, MessageRecord, Opaque, RECORD_TYPE_MARKER,
    RegistrationRequest, SM_CLOCK_SYNC, SM_CT_ACKS, SYSTEM_CHANNEL, WireError, acceptance_flight,
    acknowledged_envelopes, clock_sync, connect_request_welcome, ct_acks, decode_records,
    decode_typed_request, decompress_block, is_connect_request, parse_action_list_input,
    typed_record,
};

use crate::ladder::{
    CHUNK_GAP_MS, Chunk, HEARTBEAT_PERIOD_MS, HEARTBEAT_TICK_STEP, LadderError, PlannedRecord,
    PostV3Ladder, STATE_STREAM_PERIOD_MS, StateChunk, build_datagram, chunk_state_record,
};
use crate::remote::{RemoteActorChange, client_add_entry_record, client_remove_entry_record};

pub use everfall_wire::REGISTRATION_REQUEST_WIRE_ID;

/// The smallest record payload a registration request can be.
///
/// The reference's own coarse filter was `size > 64`, which alone was too broad;
/// this is only half of the rule, and it is paired with the type marker below.
const REGISTRATION_MIN_PAYLOAD: usize = 64;

/// How far into a record payload the type marker is looked for.
const REGISTRATION_MARKER_WINDOW: usize = 64;

/// The server version the registration response carries.
///
/// The card records that the client does NOT require an exact version match: the
/// captured client reported `1.400.6031.6004151` while the captured server
/// answered `1.365.6031.6006993`, and the client still advanced. This is the
/// reference's own default, kept so a private server identifies itself in the
/// client's own format.
pub const SERVER_VERSION: &str = "[RETAIL].Javelin.1.400.6031.6004151";

/// The card's measured `unresolved_u64` field (f2): `0x0b888d68706c415b`.
const REGISTRATION_UNRESOLVED_U64: u64 = 0x0B88_8D68_706C_415B;

/// How long a session waits before it answers another `SM_CONNECT_REQUEST`.
///
/// The client's Carrier resends its request until one of our datagrams is
/// acknowledged, and it gives up on a lost datagram after 1000 ms
/// (`DefaultTrafficControl`'s lost-packet timeout, quoted by the reference at
/// `PeerSession.on_app_data` and by [`acceptance_flight`]'s own note). One answer
/// per second is therefore one answer per request the client actually makes: it
/// re-answers a late handshake without ever flooding a client that repeats itself.
pub const CONNECT_REPLY_COOLDOWN_MS: u32 = 1000;

/// Whether a `SM_CONNECT_REQUEST` in this datagram may be answered now.
///
/// A bool would be the fourth one on [`RepRequest`], and the distinction is a
/// decision rather than a flag: the caller has already compared the cooldown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectReply {
    /// Answer the request: this is the first one, or the cooldown has elapsed.
    Allowed,
    /// Stay silent: the client asked again inside its own retransmit cooldown.
    Cooldown,
}

impl ConnectReply {
    /// Whether the request may be answered.
    #[must_use]
    pub const fn is_allowed(self) -> bool {
        matches!(self, Self::Allowed)
    }
}

/// One inbound application datagram and the session facts its answer depends on.
#[derive(Debug, Clone, Copy)]
pub struct RepRequest<'a> {
    /// The decrypted application datagram.
    pub app: &'a [u8],
    /// The datagram's Carrier envelope sequence, echoed in the acceptance flight.
    pub client_env_seq: u16,
    /// Whether the acceptance flight has already gone out.
    pub handshake_done: bool,
    /// Whether a `SM_CONNECT_REQUEST` in this datagram may be answered now. The
    /// caller coalesces this with [`CONNECT_REPLY_COOLDOWN_MS`], so a client that
    /// keeps asking is answered once per retransmit rather than once per datagram.
    pub connect_reply: ConnectReply,
    /// Whether the registration response has already gone out.
    pub v3_done: bool,
    /// Whether an ACK may be sent now (coalesced by the caller's clock).
    pub ack_allowed: bool,
    /// The first envelope sequence of the continuous ACK range.
    pub ack_first: u16,
    /// The server clock in milliseconds, for the sync record.
    pub clock_ms: u32,
}

/// A reply datagram that could not be framed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RepError {
    /// A reply's Carrier framing refused a value.
    Carrier(CarrierError),
    /// A reply body's card codec refused a value.
    Codec(WireError),
    /// A planned post-registration datagram could not be assembled.
    Ladder(LadderError),
}

impl From<CarrierError> for RepError {
    fn from(source: CarrierError) -> Self {
        Self::Carrier(source)
    }
}

impl From<WireError> for RepError {
    fn from(source: WireError) -> Self {
        Self::Codec(source)
    }
}

impl From<LadderError> for RepError {
    fn from(source: LadderError) -> Self {
        Self::Ladder(source)
    }
}

impl fmt::Display for RepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Carrier(source) => write!(f, "reply framing: {source}"),
            Self::Codec(source) => write!(f, "reply codec: {source}"),
            Self::Ladder(source) => write!(f, "post-registration ladder: {source}"),
        }
    }
}

impl std::error::Error for RepError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Carrier(source) => Some(source),
            Self::Codec(source) => Some(source),
            Self::Ladder(source) => Some(source),
        }
    }
}

/// Answer one application datagram, statelessly.
///
/// This is the reference's `handle_app_data`: the caller supplies the session
/// facts ([`RepRequest`]) and gets back zero or more reply datagrams. A datagram
/// that is not valid Carrier framing, or whose body does not decompress, yields
/// no replies, exactly as the reference's `ValueError` paths do.
///
/// # Errors
/// Returns a [`RepError`] only when one of the server's own replies cannot be
/// framed, which is a bug in this crate rather than bad client input.
pub fn handle_app_data(request: &RepRequest<'_>) -> Result<Vec<Vec<u8>>, RepError> {
    process(request, None).map(|outcome| outcome.replies)
}

/// Answer one application datagram and report what it contained.
///
/// Same decision as [`handle_app_data`]; the difference is that the answer also
/// carries the records the client sent, each with the verdict it got, so a
/// caller can print what the server RECEIVED and not only what it sent. This is
/// observation: it changes no reply byte.
///
/// # Errors
/// Returns a [`RepError`] only when one of the server's own replies cannot be
/// framed, which is a bug in this crate rather than bad client input.
pub fn handle_app_data_reported(request: &RepRequest<'_>) -> Result<RepAnswer, RepError> {
    process(request, None).map(Outcome::into_answer)
}

/// The first envelope sequence of the continuous ACK range.
///
/// Sliding, not pinned: while the session is younger than `window` this is the
/// session's first sequence, and after that it advances so the range never
/// exceeds `window`. The subtraction is in 16-bit wrap space. Mirrors the
/// reference's `ack_window_first`.
#[must_use]
pub fn ack_window_first(ack_last: u16, datagrams_seen: u32, window: u16) -> u16 {
    let window = u32::from(window.max(1));
    let width = datagrams_seen.max(1).min(window) as u16;
    ack_last.wrapping_sub(width.saturating_sub(1))
}

/// How many payload bytes of a received record the operator log keeps.
///
/// Enough to recognise a typed envelope's `00 01 <type>` marker and the head of
/// a system message, which is what identifies a record the server did not answer.
pub const RECORD_HEAD_BYTES: usize = 16;

/// Why an inbound datagram carried no Carrier record.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum RepParseError {
    /// The 4-byte Carrier envelope did not decode.
    Envelope(CarrierError),
    /// The LZ4 body of a compressed envelope did not decode.
    Lz4(Lz4Error),
    /// The record run after the envelope did not decode.
    Records(CarrierError),
    /// The registration request did not decode, or carried no session uuid, so
    /// there is no token to answer it with.
    Registration(WireError),
}

impl fmt::Display for RepParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Envelope(source) => write!(f, "envelope: {source}"),
            Self::Lz4(source) => write!(f, "lz4 body: {source}"),
            Self::Records(source) => write!(f, "record run: {source}"),
            Self::Registration(source) => write!(f, "registration request: {source}"),
        }
    }
}

impl std::error::Error for RepParseError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Envelope(source) | Self::Records(source) => Some(source),
            Self::Lz4(source) => Some(source),
            Self::Registration(source) => Some(source),
        }
    }
}

/// What the session did with one received record.
///
/// The verdict is produced by the same pass that decides the replies, so the log
/// cannot disagree with what was actually sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceivedVerdict {
    /// Answered with the acceptance flight.
    AnsweredConnectRequest,
    /// Answered with the `0x3` registration response.
    AnsweredRegistration,
    /// Acknowledged at the transport level with `SM_CT_ACKS`.
    Acknowledged,
    /// The client asked for a connection again inside its own retransmit cooldown.
    ConnectRequestCooldown,
    /// A second connect request in the same datagram; only the first is answered.
    ConnectRequestAfterFirst,
    /// The registration response already went out; this retry needs no answer.
    RegistrationAlreadyAnswered,
    /// The registration request did not decode, so it was not answered.
    RegistrationUndecoded,
    /// The record asks the server for no answer of its own (client ACKs, clock sync).
    NoAnswerNeeded,
}

impl ReceivedVerdict {
    /// The verdict as the operator log words it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AnsweredConnectRequest => "answered: acceptance flight",
            Self::AnsweredRegistration => "answered: registration 0x3",
            Self::Acknowledged => "answered: SM_CT_ACKS",
            Self::ConnectRequestCooldown => {
                "ignored: connect request inside the retransmit cooldown"
            }
            Self::ConnectRequestAfterFirst => {
                "ignored: only the first connect request of a datagram is answered"
            }
            Self::RegistrationAlreadyAnswered => "ignored: registration already answered",
            Self::RegistrationUndecoded => "NOT answered: registration request did not decode",
            Self::NoAnswerNeeded => "ignored: no answer of its own",
        }
    }
}

/// The read-only observation of one channel-1 input record.
///
/// Observation only: none of these values feeds a reply, an acknowledgement or
/// the journal. The movement fields are the measured wire contents, in the wire
/// frame (`wire = accessor + (-2.2002, 3.3777)`).
#[derive(Debug, Clone, PartialEq)]
pub enum InputObservation {
    /// A valid `0x635` input record with no `0.05` movement marker (idle/pre-load).
    Idle {
        /// The 16-byte actor target from the container.
        target: [u8; 16],
        /// Opaque input body length in bytes.
        body_len: usize,
    },
    /// A valid `0x635` input record carrying the measured movement block.
    Movement {
        /// The 16-byte actor target from the container.
        target: [u8; 16],
        /// Opaque input body length in bytes.
        body_len: usize,
        /// Body-relative offset of the `0.05` marker.
        marker_offset: usize,
        /// Camera yaw in radians at `marker + 4`, measured from +Y.
        yaw: f32,
        /// Camera pitch in radians at `marker + 8`.
        pitch: f32,
        /// Newest world x in the wire frame.
        x: f32,
        /// Newest world y in the wire frame.
        y: f32,
        /// Number of measured movement buffer samples (1 idle anchor, up to 5 moving).
        samples: usize,
    },
    /// A channel-1 record whose payload did not parse as a `0x635` input.
    Malformed {
        /// Why the fail-closed parser rejected it.
        error: InputError,
    },
}

/// One record the client sent, with the verdict the session reached for it.
#[derive(Debug, Clone, PartialEq)]
pub struct ReceivedRecord {
    /// Position in the datagram's record run, from 0.
    pub index: usize,
    /// The channel the record rode on (0..=3).
    pub channel: u8,
    /// The raw flag byte the record was decoded from.
    pub flags: u8,
    /// The system message id, when this is a system-channel record.
    pub system_message_id: Option<u8>,
    /// Payload byte count.
    pub payload_len: usize,
    /// The first [`RECORD_HEAD_BYTES`] of the payload.
    pub head: Vec<u8>,
    /// What the session did with the record.
    pub verdict: ReceivedVerdict,
    /// Read-only channel-1 input observation, when the record rode on channel 1.
    pub input: Option<InputObservation>,
    /// Raw payload bytes only for channel-1 records, for bounded operator hex capture.
    pub input_payload: Option<Vec<u8>>,
}

/// One inbound datagram as the server saw it: what it parsed into, and why not.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct RepAnswer {
    /// Local journal outcomes, independent of Carrier acknowledgements.
    pub journal: Vec<Result<DecisionRecord, DispatchError>>,
    /// The reply datagrams to send.
    pub replies: Vec<Vec<u8>>,
    /// The records the client sent, in wire order, with their verdicts.
    pub records: Vec<ReceivedRecord>,
    /// The Carrier envelope sequence, when the envelope decoded.
    pub envelope_sequence: Option<u16>,
    /// Whether the body arrived as an LZ4 block.
    pub compressed: bool,
    /// Why the datagram carried no record, when it did not.
    pub parse_error: Option<RepParseError>,
    /// The client's time facet id when this datagram taught it, so a caller can
    /// answer the `0x1098` without asking the session twice.
    pub time_facet: Option<u64>,
    /// The V3 registration request's character UUID (16 RFC/network-order bytes)
    /// when this datagram answered the registration.
    pub character_id: Option<[u8; 16]>,
}

impl RepAnswer {
    /// A datagram whose envelope did not decode.
    fn unparsed(error: RepParseError) -> Self {
        Self {
            replies: Vec::new(),
            journal: Vec::new(),
            records: Vec::new(),
            envelope_sequence: None,
            compressed: false,
            parse_error: Some(error),
            time_facet: None,
            character_id: None,
        }
    }
}

/// The reply datagrams plus the session facts that changed.
struct Outcome {
    journal: Vec<Result<DecisionRecord, DispatchError>>,
    replies: Vec<Vec<u8>>,
    records: Vec<ReceivedRecord>,
    envelope_sequence: Option<u16>,
    compressed: bool,
    parse_error: Option<RepParseError>,
    /// A `SM_CONNECT_REQUEST` was answered with the acceptance flight.
    had_connect_request: bool,
    /// A registration request was answered with the `0x3` response.
    answered_v3: bool,
    /// The `0x3` record payload, kept so it can be resent until acknowledged.
    registration_record: Option<Vec<u8>>,
    /// Server envelopes this datagram's `SM_CT_ACKS` records acknowledge.
    acked: Vec<u16>,
    /// The client's time facet id, when this datagram's `0x1098` named it.
    time_facet: Option<u64>,
    /// The V3 request's character UUID, captured when the registration is answered.
    character_id: Option<[u8; 16]>,
}

impl Outcome {
    const fn empty() -> Self {
        Self {
            replies: Vec::new(),
            journal: Vec::new(),
            records: Vec::new(),
            envelope_sequence: None,
            compressed: false,
            parse_error: None,
            had_connect_request: false,
            answered_v3: false,
            registration_record: None,
            acked: Vec::new(),
            time_facet: None,
            character_id: None,
        }
    }

    fn into_answer(self) -> RepAnswer {
        RepAnswer {
            replies: self.replies,
            journal: self.journal,
            records: self.records,
            envelope_sequence: self.envelope_sequence,
            compressed: self.compressed,
            parse_error: self.parse_error,
            time_facet: self.time_facet,
            character_id: self.character_id,
        }
    }
}

/// Decode one datagram, decide, and build the replies.
fn process(request: &RepRequest<'_>, journal: Option<&mut Journal>) -> Result<Outcome, RepError> {
    let mut outcome = Outcome::empty();
    let (envelope, body) = match Envelope::decode(request.app) {
        Ok((envelope, body)) => {
            outcome.envelope_sequence = Some(envelope.sequence());
            outcome.compressed = envelope.is_compressed();
            (envelope, body)
        }
        Err(error) => {
            outcome.parse_error = Some(RepParseError::Envelope(error));
            return Ok(outcome);
        }
    };
    let body = if envelope.is_compressed() {
        match decompress_block(body) {
            Ok(decoded) => decoded,
            Err(error) => {
                outcome.parse_error = Some(RepParseError::Lz4(error));
                return Ok(outcome);
            }
        }
    } else {
        body.to_vec()
    };
    let records = match decode_records(&body) {
        Ok(records) => records,
        Err(error) => {
            outcome.parse_error = Some(RepParseError::Records(error));
            return Ok(outcome);
        }
    };

    outcome.acked = records
        .iter()
        .filter(|record| record.system_message_id() == Some(SM_CT_ACKS))
        .flat_map(|record| acknowledged_envelopes(record.payload()))
        .collect();
    let connect_requests: Vec<&MessageRecord> = records
        .iter()
        .filter(|record| is_connect_request(record))
        .collect();
    let registrations: Vec<&MessageRecord> = records
        .iter()
        .filter(|record| is_registration_request(record))
        .collect();
    // The client's time sync hands us the facet id its own replies must address.
    // Measured 2026-12-03 (run-20261203-python-raw): the reply that carried the
    // capture session's id instead of this one was refused with
    // "the facet target ID couldn't be found".
    outcome.time_facet = records.iter().find_map(time_sync_facet);

    // A `SM_CONNECT_REQUEST` is answered every time the cooldown allows it, not
    // only the first time.
    //
    // GridMate puts a Carrier connection in state 2 on the CONNECT_ACK path
    // (`conn->m_state = CST_CONNECTED`, quoted by the reference's own
    // `carrier_state_datagram`), and the client's Carrier resends the request until
    // one of our datagrams is acknowledged. A session that answers only the first
    // request goes silent for every later handshake on the same transport, which is
    // what a second, late Carrier connection attempt looks like on the wire. The
    // cooldown in [`CONNECT_REPLY_COOLDOWN_MS`] is the client's own retransmit
    // cadence, so this re-answers a request the client made without ever answering
    // twice for one datagram burst.
    if let Some(first) = connect_requests.first()
        && request.connect_reply.is_allowed()
    {
        let welcome = connect_request_welcome(first).unwrap_or(everfall_wire::DEFAULT_WELCOME);
        outcome.replies.push(acceptance_flight(
            request.client_env_seq,
            request.clock_ms,
            welcome,
            request.ack_first,
            request.client_env_seq,
        )?);
        outcome.had_connect_request = true;
    }
    if let Some(first) = registrations.first()
        && !request.v3_done
    {
        answer_registration(request, first, &mut outcome)?;
    }
    let needs_ack = request.handshake_done
        && connect_requests.is_empty()
        && records.iter().any(needs_acknowledgement);
    let acknowledged = needs_ack && request.ack_allowed;
    if acknowledged {
        outcome.replies.push(ct_acks(
            request.client_env_seq,
            request.ack_first,
            request.client_env_seq,
        )?);
    }
    if connect_requests.is_empty()
        && registrations.is_empty()
        && let Some(journal) = journal
    {
        for record in &records {
            journal.receive(record, &mut outcome.journal);
        }
    }
    outcome.records = report_records(
        &records,
        &Answered {
            connect_request: if outcome.had_connect_request {
                records.iter().position(is_connect_request)
            } else {
                None
            },
            registration: outcome.answered_v3,
            registration_undecoded: matches!(
                outcome.parse_error,
                Some(RepParseError::Registration(_))
            ),
            acked: acknowledged,
            connect_reply: request.connect_reply,
        },
    );
    Ok(outcome)
}

/// The time facet id a `1098` record names, when it is one.
///
/// `TimeComponentServerFacet_SyncToClient` is the shared two-u64 head and nothing
/// after it, so the id is the head's first `u64 BE`. Any other message is `None`.
fn time_sync_facet(record: &MessageRecord) -> Option<u64> {
    let request = decode_typed_request(record.payload()).ok()?;
    (request.wire_id == TIME_SYNC_WIRE_ID).then_some(request.local_facet_id)
}

/// Answer the registration request in `record` with the `0x3`, or report why not.
fn answer_registration(
    request: &RepRequest<'_>,
    record: &MessageRecord,
    outcome: &mut Outcome,
) -> Result<(), RepError> {
    match registration_identity(record) {
        Ok(identity) => {
            let payload = registration_payload(identity.session_token)?;
            outcome.replies.push(build_datagram(
                &payload,
                None,
                request.client_env_seq.wrapping_add(1),
                0,
                0,
            )?);
            outcome.registration_record = Some(payload);
            outcome.character_id = Some(identity.character_id);
            outcome.answered_v3 = true;
        }
        Err(error) => outcome.parse_error = Some(RepParseError::Registration(error)),
    }
    Ok(())
}

/// The decisions one datagram's record report is derived from.
#[derive(Debug, Clone, Copy)]
struct Answered {
    /// Index of the record answered with the acceptance flight, when there is one.
    connect_request: Option<usize>,
    /// The `0x3` response answered the registration request in this datagram.
    registration: bool,
    /// The registration request in this datagram did not decode.
    registration_undecoded: bool,
    /// `SM_CT_ACKS` acknowledged this datagram.
    acked: bool,
    /// Whether a connect request in this datagram was allowed an answer.
    connect_reply: ConnectReply,
}

impl Answered {
    /// The verdict for one received record.
    fn verdict(self, index: usize, record: &MessageRecord) -> ReceivedVerdict {
        if self.connect_request == Some(index) {
            return ReceivedVerdict::AnsweredConnectRequest;
        }
        if is_registration_request(record) {
            return if self.registration {
                ReceivedVerdict::AnsweredRegistration
            } else if self.registration_undecoded {
                ReceivedVerdict::RegistrationUndecoded
            } else {
                ReceivedVerdict::RegistrationAlreadyAnswered
            };
        }
        if self.acked && needs_acknowledgement(record) {
            return ReceivedVerdict::Acknowledged;
        }
        if is_connect_request(record) {
            return if self.connect_reply.is_allowed() {
                ReceivedVerdict::ConnectRequestAfterFirst
            } else {
                ReceivedVerdict::ConnectRequestCooldown
            };
        }
        ReceivedVerdict::NoAnswerNeeded
    }
}

/// Report every record the client sent, with the verdict it got.
fn report_records(records: &[MessageRecord], answered: &Answered) -> Vec<ReceivedRecord> {
    records
        .iter()
        .enumerate()
        .map(|(index, record)| ReceivedRecord {
            index,
            channel: record.channel(),
            flags: record.flags(),
            system_message_id: record.system_message_id(),
            payload_len: record.payload().len(),
            head: record.payload()[..record.payload().len().min(RECORD_HEAD_BYTES)].to_vec(),
            verdict: answered.verdict(index, record),
            input: observe_input(record),
            input_payload: (record.channel() == 1).then(|| record.payload().to_vec()),
        })
        .collect()
}

/// Observe a channel-1 record read-only; never touches a verdict or reply.
fn observe_input(record: &MessageRecord) -> Option<InputObservation> {
    if record.channel() != 1 {
        return None;
    }
    match parse_action_list_input(record.payload()) {
        Ok(input) => {
            let body_len = input.body.len();
            match input.movement {
                Some(movement) => Some(InputObservation::Movement {
                    target: input.target,
                    body_len,
                    marker_offset: movement.marker_offset,
                    yaw: movement.yaw,
                    pitch: movement.pitch,
                    x: movement.newest.x,
                    y: movement.newest.y,
                    samples: movement.buffer.len(),
                }),
                None => Some(InputObservation::Idle {
                    target: input.target,
                    body_len,
                }),
            }
        }
        Err(error) => Some(InputObservation::Malformed { error }),
    }
}

/// True when a record should be acknowledged at the transport level.
///
/// The reference ACKs data envelopes so a reliable registration retry stops, but
/// never ACKs the client's own `CT_ACKS`/`CLOCK_SYNC`, which would loop.
fn needs_acknowledgement(record: &MessageRecord) -> bool {
    record.channel() != SYSTEM_CHANNEL
        || !matches!(record.system_message_id(), Some(SM_CT_ACKS | SM_CLOCK_SYNC))
}

/// True when a record carries the V3 registration request.
///
/// Recognised by the typed-envelope marker for wire `0x13` in the head of the
/// record payload, together with the coarse size floor. Both captured request
/// forms carry it: the official 1.365 corpus record at payload offset 20 and the
/// live retry body at offset 24. Only the retry form, the one 1.400 and 1.460
/// clients send, is decoded ([`RegistrationRequest`]).
fn is_registration_request(record: &MessageRecord) -> bool {
    if record.channel() != 0 {
        return false;
    }
    let payload = record.payload();
    if payload.len() <= REGISTRATION_MIN_PAYLOAD {
        return false;
    }
    let marker = [
        RECORD_TYPE_MARKER[0],
        RECORD_TYPE_MARKER[1],
        REGISTRATION_REQUEST_WIRE_ID,
    ];
    let window = &payload[..payload.len().min(REGISTRATION_MARKER_WINDOW)];
    window.windows(marker.len()).any(|window| window == marker)
}

/// The token the registration response echoes: the session uuid the client signed
/// its request with, as 32 ASCII hex characters.
///
/// The reference does the same (`rep.py`, V3 branch of `handle_app_data`), and
/// against the Python world the client then ingests the ladder; with a fixed stub
/// in this slot it ingests the `0x3` and nothing after it
/// (`docs/archive/logs/carrier-inbound.md` L11). There is no fallback: a request without a
/// session uuid is reported, not answered with an invented token.
struct RegistrationIdentity {
    session_token: [u8; 32],
    character_id: [u8; 16],
}

/// Decode the registration request once for both identities it carries: the
/// session uuid echoed in the `0x3` and the character UUID the spawn seals.
fn registration_identity(record: &MessageRecord) -> Result<RegistrationIdentity, WireError> {
    let request = RegistrationRequest::decode(record.payload())?;
    let session_token = request.session_token().ok_or(WireError::Unexpected {
        field: "client_signature",
    })?;
    let character_id = request.character_uuid().ok_or(WireError::Unexpected {
        field: "character_id",
    })?;
    Ok(RegistrationIdentity {
        session_token,
        character_id,
    })
}

/// The `wire 0x3` registration response as a record payload.
///
/// The body comes from the Atlas card's generated codec; the payload is the typed
/// envelope (`VLQ32 length`, the type marker, the type, the body). It rides a
/// reliable channel-0 record with sequence 0 and reliable sequence 0, the same
/// framing [`build_datagram`] gives every rung.
fn registration_payload(session_token: [u8; 32]) -> Result<Vec<u8>, RepError> {
    let card = FlowWorldEntryRungRegistration {
        unresolved_u32: 0,
        unresolved_u64: REGISTRATION_UNRESOLVED_U64,
        unresolved_block: Opaque::new(
            "flow.world-entry.rung.registration.unresolved_block",
            session_token.to_vec(),
        ),
        server_version: SERVER_VERSION.to_owned(),
        trailing_bool_0: false,
        trailing_bool_1: false,
        trailing_bool_2: false,
        trailing_bool_3: false,
    };
    let mut body = Vec::new();
    card.encode(&mut body)?;
    Ok(typed_record(
        FlowWorldEntryRungRegistration::WIRE_ID,
        &body,
    )?)
}

/// `TimeComponentServerFacet_SyncToClient`, the client's request for world time.
const TIME_SYNC_WIRE_ID: u32 = 0x1098;

/// `TimeComponentClientFacet_SyncTimeChange`, the calendar plus the clock.
const TIME_CHANGE_WIRE_ID: u32 = 0x1096;

/// `TimeComponentClientFacet_SyncDayPhase`, the day phase on its own.
const DAY_PHASE_WIRE_ID: u32 = 0x1097;

/// The calendar half of `0x1096`, from the one captured record.
///
/// Every value here is read from the committed 80-byte body and is self-describing:
/// two second counts that sum to exactly 86400, an hour and half of it, and two
/// doubled phase fractions. They are world CONSTANTS, not per-session state, so a
/// server authors them once and keeps them.
struct Calendar {
    horizon_angle: f32,
    scale_a: f32,
    scale_b: f32,
    day_length_seconds: u32,
    day_phase_index: u32,
    day_switch_seconds: u32,
    hour_seconds: u32,
    seconds_per_hour: u32,
    half_hour_seconds: u32,
    phase_rise_start: f32,
    phase_rise_end: f32,
    phase_set_pos: f32,
    phase_set_end: f32,
}

impl Calendar {
    /// The captured calendar: a day split 21300 + 65100, 3600 and 1800 seconds, and
    /// the 1/6 and 5/6 phase bounds.
    const fn captured() -> Self {
        Self {
            horizon_angle: 6.0,
            scale_a: -1.0,
            scale_b: 0.000_469_131_16,
            day_length_seconds: 21_300,
            day_phase_index: 0,
            day_switch_seconds: 65_100,
            hour_seconds: 0,
            seconds_per_hour: 3_600,
            half_hour_seconds: 1_800,
            phase_rise_start: 1.0 / 6.0,
            phase_rise_end: 1.0 / 6.0,
            phase_set_pos: 5.0 / 6.0,
            phase_set_end: 5.0 / 6.0,
        }
    }
}

/// The night/day split the client is in: the value `0x1097` has ever been seen to
/// carry, and the only one this server can honestly send.
const CAPTURED_DAY_PHASE: u32 = 2;

/// The two time messages the client's `0x1098` is answered with, as record payloads.
///
/// Both are addressed to `facet_id` -- the client's OWN `TimeComponentClientFacet`
/// local id, learned from its request, never the capture's -- and both carry the
/// actor's head word. `time_of_day` comes from the world's clock, so the value is
/// authored rather than replayed even though its axis is still the captured one.
///
/// # Errors
/// Returns a [`RepError`] when a card refuses a value or the record cannot be framed.
fn time_replies(
    facet_id: u64,
    actor_word0: u64,
    time_of_day: u64,
) -> Result<Vec<Vec<u8>>, RepError> {
    let calendar = Calendar::captured();
    let change = MsgTimeSyncTimeChange {
        local_facet_id: facet_id,
        local_actor_id_word0: actor_word0,
        horizon_angle: calendar.horizon_angle,
        scale_a: calendar.scale_a,
        scale_b: calendar.scale_b,
        day_length_seconds: calendar.day_length_seconds,
        day_phase_index: calendar.day_phase_index,
        day_switch_seconds: calendar.day_switch_seconds,
        hour_seconds: calendar.hour_seconds,
        seconds_per_hour: calendar.seconds_per_hour,
        half_hour_seconds: calendar.half_hour_seconds,
        time_of_day,
        phase_rise_start: calendar.phase_rise_start,
        phase_rise_end: calendar.phase_rise_end,
        phase_set_pos: calendar.phase_set_pos,
        phase_set_end: calendar.phase_set_end,
    };
    let mut change_body = Vec::new();
    change.encode(&mut change_body)?;
    let phase = MsgTimeSyncDayPhase {
        local_facet_id: facet_id,
        local_actor_id_word0: actor_word0,
        day_phase: CAPTURED_DAY_PHASE,
    };
    let mut phase_body = Vec::new();
    phase.encode(&mut phase_body)?;
    Ok(vec![
        typed_record(TIME_CHANGE_WIRE_ID, &change_body)?,
        typed_record(DAY_PHASE_WIRE_ID, &phase_body)?,
    ])
}

/// One reliable record the client has not acknowledged yet.
#[derive(Debug, Clone)]
struct InFlight {
    /// The envelope it last left in; an `SM_CT_ACKS` naming it settles it.
    envelope: u16,
    payload: Vec<u8>,
    chunk: Option<Chunk>,
    message_seq: u16,
    reliable_seq: u16,
    sent_at_ms: u32,
    resends: u32,
}

/// How long a reliable record waits for its ACK before the first resend: the
/// reference's `RESEND_INTERVAL_S` (0.3 s).
pub const RESEND_AFTER_MS: u32 = 300;

/// The longest wait between two resends of one record. The wait doubles from
/// [`RESEND_AFTER_MS`] up to this, so a slow client is not flooded and a lost
/// record is never abandoned.
pub const RESEND_CEILING_MS: u32 = 1200;

/// At most this many resends leave per call: the reference's burst cap of 4, so a
/// backlog cannot starve the stream it is repairing.
pub const RESENDS_PER_CALL: usize = 4;

/// The wait before one in-flight record's next resend: 300 ms doubling to 1200 ms.
fn resend_interval_ms(resends: u32) -> u32 {
    RESEND_AFTER_MS
        .checked_shl(resends)
        .unwrap_or(RESEND_CEILING_MS)
        .min(RESEND_CEILING_MS)
}

/// When the state stream's first bundle is due, counted from the V3 answer.
///
/// The plan's last record is the state rung, so the stream waits for it and one
/// message interval before repeating it: sending the same bundle twice in a row
/// would be two copies the client must apply in order for no gain.
fn state_stream_start_ms(ladder: &PostV3Ladder) -> u32 {
    ladder.records().last().map_or(0, |record| {
        record
            .offset_ms()
            .saturating_add(crate::ladder::MESSAGE_INTERVAL_MS)
    })
}

/// Per-connection REP state, so a caller can drive datagrams one at a time.
///
/// It holds the two facts the answers gate on (whether the flight and the
/// registration response have gone out), the sliding ACK window, and -- when a
/// caller arms one -- the post-registration [`PostV3Ladder`], which [`Self::tick`]
/// releases on the connection's own clock together with its repeating heartbeat.
#[derive(Debug)]
pub struct RepSession {
    journal: Option<Journal>,
    handshake_done: bool,
    v3_responded: bool,
    inbound_count: u32,
    ack_window: u16,
    ack_coalesce_ms: u32,
    last_ack_ms: Option<u32>,
    ladder: Option<PostV3Ladder>,
    armed_at_ms: Option<u32>,
    next_release_at_ms: Option<u32>,
    next_post_v3: usize,
    heartbeat_tick: u64,
    next_heartbeat_at_ms: Option<u32>,
    post_v3_envelope_seq: u16,
    post_v3_message_seq: u16,
    post_v3_reliable_seq: u16,
    keepalive_ms: u32,
    next_keepalive_at_ms: Option<u32>,
    next_connect_reply_ms: Option<u32>,
    connect_replies: u32,
    in_flight: Vec<InFlight>,
    /// Time-reply payloads held until the current chunked burst ends.
    pending_time_replies: Vec<Vec<u8>>,
    /// The client's `TimeComponent` client facet local id, once its `0x1098` named it.
    time_facet: Option<u64>,
    /// When the next local-player state send is due, once the plan has drained.
    next_state_at_ms: Option<u32>,
    /// The chunks of one local-player state send that are still waiting for
    /// their 4 ms gap.
    state_burst: Vec<StateChunk>,
    /// The chunks of one remote-actor state send waiting for their gap.
    remote_burst: Vec<StateChunk>,
    /// Remote-actor presence changes not sent yet, coalesced per actor.
    pending_remote: Vec<RemoteActorChange>,
    /// Remote actors already registered with the client via `ClientAddEntryMsg`.
    registered_remote: BTreeSet<[u8; 16]>,
    /// When the next chunk of the active burst leaves.
    state_burst_at_ms: Option<u32>,
    /// Whether starting new periodic local-player state bursts is paused.
    /// A burst already in `state_burst` still finishes so its chunks are never
    /// cut mid-message.
    player_state_paused: bool,
}

impl RepSession {
    /// The reference's continuous-ACK window (`AZOTH_ACK_WINDOW`).
    pub const DEFAULT_ACK_WINDOW: u16 = 16_384;

    /// The reference's ACK coalescing interval (`AZOTH_ACK_COALESCE_S` = 0.05 s).
    pub const DEFAULT_ACK_COALESCE_MS: u32 = 50;

    /// The reference's `SM_CLOCK_SYNC` keepalive period after the V3 answer.
    ///
    /// `maybe_keepalive` sends one datagram and then stays quiet until a second
    /// has passed. The reference's own note on why it exists: "`CLOCK_SYNC` ~1/s
    /// after V3 so `ClientSDK` does not disconnect (4) at 10s of server silence".
    pub const DEFAULT_KEEPALIVE_MS: u32 = 1000;

    /// Assign a single local trial player and the server's objective catalog.
    /// The actor bytes follow `ClientAddEntry` GUID order.
    pub fn with_journal(guid: [u8; 16], known: impl IntoIterator<Item = u64>) -> Self {
        let mut word = [0; 8];
        word.copy_from_slice(&guid[..8]);
        Self {
            journal: Some(Journal {
                guid,
                actor: ActorId::new(u64::from_le_bytes(word)),
                world: World::new(known.into_iter().map(ObjectiveId::new)),
                last_sequence: None,
            }),
            ..Self::new()
        }
    }

    /// Seed the session actor's tracked selection before any client request.
    ///
    /// The trial server owns the initial choice; a later accepted `0x5b2` still
    /// replaces it through the journal. Returns `None` when the session has no
    /// player journal. The decision reports whether the simulation accepted,
    /// corrected (duplicates or unknown ids) or rejected (over the limit) it.
    pub fn seed_tracked_objectives(
        &mut self,
        ids: impl IntoIterator<Item = u64>,
    ) -> Option<Decision> {
        let journal = self.journal.as_mut()?;
        let ids = ids.into_iter().map(ObjectiveId::new).collect();
        Some(
            journal
                .world
                .sim_mut()
                .decide(journal.actor, ObjectiveRequest::SetTrackedObjectives(ids)),
        )
    }

    /// Actor word assigned to this trial, independent of incoming requests.
    pub fn actor_word(&self) -> Option<u64> {
        self.journal.as_ref().map(|journal| journal.actor.word0())
    }

    /// The 16-byte actor GUID assigned to this trial, in wire order.
    #[must_use]
    pub fn actor_guid(&self) -> Option<[u8; 16]> {
        self.journal.as_ref().map(|journal| journal.guid)
    }

    /// The server-selected IDs, in order, after the initial server selection or
    /// the first valid tracking request.
    pub fn tracked_objectives(&self) -> Option<impl Iterator<Item = u64> + '_> {
        let journal = self.journal.as_ref()?;
        let tracked = journal.world.sim().tracked(journal.actor)?;
        Some(tracked.tracked().iter().map(|id| id.value()))
    }

    /// A session that has answered nothing yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            journal: None,
            handshake_done: false,
            v3_responded: false,
            inbound_count: 0,
            ack_window: Self::DEFAULT_ACK_WINDOW,
            ack_coalesce_ms: Self::DEFAULT_ACK_COALESCE_MS,
            last_ack_ms: None,
            ladder: None,
            armed_at_ms: None,
            next_release_at_ms: None,
            next_post_v3: 0,
            heartbeat_tick: 0,
            next_heartbeat_at_ms: None,
            post_v3_envelope_seq: 0,
            post_v3_message_seq: 1,
            post_v3_reliable_seq: 1,
            keepalive_ms: Self::DEFAULT_KEEPALIVE_MS,
            next_keepalive_at_ms: None,
            next_connect_reply_ms: None,
            connect_replies: 0,
            in_flight: Vec::new(),
            pending_time_replies: Vec::new(),
            time_facet: None,
            next_state_at_ms: None,
            state_burst: Vec::new(),
            remote_burst: Vec::new(),
            pending_remote: Vec::new(),
            registered_remote: BTreeSet::new(),
            state_burst_at_ms: None,
            player_state_paused: false,
        }
    }

    /// Frame one reliable record with the next message and reliable sequence, send
    /// it in the next envelope, and keep it until the client acknowledges it.
    fn send_reliable(
        &mut self,
        payload: Vec<u8>,
        chunk: Option<Chunk>,
        clock_ms: u32,
    ) -> Result<Vec<u8>, RepError> {
        let flight = InFlight {
            envelope: self.post_v3_envelope_seq,
            payload,
            chunk,
            message_seq: self.post_v3_message_seq,
            reliable_seq: self.post_v3_reliable_seq,
            sent_at_ms: clock_ms,
            resends: 0,
        };
        let datagram = build_datagram(
            &flight.payload,
            flight.chunk,
            flight.envelope,
            flight.message_seq,
            flight.reliable_seq,
        )?;
        self.post_v3_envelope_seq = self.post_v3_envelope_seq.wrapping_add(1);
        self.post_v3_message_seq = self.post_v3_message_seq.wrapping_add(1);
        self.post_v3_reliable_seq = self.post_v3_reliable_seq.wrapping_add(1);
        self.in_flight.push(flight);
        Ok(datagram)
    }

    /// Resend the reliable records whose ACK is overdue.
    ///
    /// A record is resent unchanged -- same message and reliable sequence, so the
    /// client deduplicates it -- but in a NEW envelope. The envelope is only what
    /// the ACK names; reusing it is what lost the `0x40a` in L16, and a record
    /// resent in an envelope the client has already seen is dropped again. The
    /// wait doubles from [`RESEND_AFTER_MS`] to [`RESEND_CEILING_MS`] and a record
    /// is never given up: one missing reliable sequence stalls every record behind
    /// it. At most [`RESENDS_PER_CALL`] leave per call, oldest first.
    ///
    /// # Errors
    /// Returns a [`RepError`] only when a record cannot be framed.
    ///
    /// While a chunked message is mid-burst nothing is resent and no record's
    /// resend state advances; the overdue records leave on the first call after
    /// the burst, oldest first.
    pub fn resend_due(&mut self, clock_ms: u32) -> Result<Vec<Vec<u8>>, RepError> {
        if self.chunked_message_in_progress() {
            return Ok(Vec::new());
        }
        let mut due: Vec<usize> = (0..self.in_flight.len())
            .filter(|&index| {
                let flight = &self.in_flight[index];
                clock_ms.wrapping_sub(flight.sent_at_ms) >= resend_interval_ms(flight.resends)
            })
            .collect();
        due.sort_by_key(|&index| self.in_flight[index].sent_at_ms);
        due.truncate(RESENDS_PER_CALL);
        let mut out = Vec::with_capacity(due.len());
        for index in due {
            let envelope = self.post_v3_envelope_seq;
            self.post_v3_envelope_seq = self.post_v3_envelope_seq.wrapping_add(1);
            let flight = &mut self.in_flight[index];
            flight.envelope = envelope;
            flight.sent_at_ms = clock_ms;
            flight.resends = flight.resends.saturating_add(1);
            out.push(build_datagram(
                &flight.payload,
                flight.chunk,
                envelope,
                flight.message_seq,
                flight.reliable_seq,
            )?);
        }
        Ok(out)
    }

    /// The `TimeComponent` client facet id the client's `0x1098` named, once it did.
    #[must_use]
    pub const fn time_facet(&self) -> Option<u64> {
        self.time_facet
    }

    /// The two time messages to answer the client's `0x1098` with.
    ///
    /// `None` until the client has told us which facet to address, because a reply to
    /// the capture's id is refused by the client and logged as an unknown target
    /// (measured 2026-10-13, `RMIDispatch: The facet target ID couldn't be found`).
    /// Both records leave through [`Self::send_reliable`], so they are resent until
    /// acknowledged like every other record. While a chunked message is mid-burst
    /// they are queued and [`Self::tick`] sends them once the burst ends.
    ///
    /// # Errors
    /// Returns a [`RepError`] when a card refuses a value or a record cannot be framed.
    pub fn answer_time(
        &mut self,
        actor_word0: u64,
        time_of_day: u64,
        clock_ms: u32,
    ) -> Result<Vec<Vec<u8>>, RepError> {
        let Some(facet) = self.time_facet else {
            return Ok(Vec::new());
        };
        let payloads = time_replies(facet, actor_word0, time_of_day)?;
        if self.chunked_message_in_progress() {
            self.pending_time_replies.extend(payloads);
            return Ok(Vec::new());
        }
        let mut out = Vec::with_capacity(payloads.len());
        for payload in payloads {
            out.push(self.send_reliable(payload, None, clock_ms)?);
        }
        Ok(out)
    }

    /// Send the time replies held back while a chunked message was mid-burst.
    fn flush_pending_time_replies(&mut self, clock_ms: u32) -> Result<Vec<Vec<u8>>, RepError> {
        let payloads = std::mem::take(&mut self.pending_time_replies);
        let mut out = Vec::with_capacity(payloads.len());
        for payload in payloads {
            out.push(self.send_reliable(payload, None, clock_ms)?);
        }
        Ok(out)
    }

    /// The earliest moment an in-flight record is due for its next resend.
    fn next_resend_at_ms(&self) -> Option<u32> {
        self.in_flight
            .iter()
            .map(|flight| {
                flight
                    .sent_at_ms
                    .wrapping_add(resend_interval_ms(flight.resends))
            })
            .min()
    }

    /// Reliable records still waiting for the client's acknowledgement.
    #[must_use]
    pub fn in_flight(&self) -> usize {
        self.in_flight.len()
    }

    /// Keep the next outbound envelope above the client's latest one.
    ///
    /// An `SM_CT_ACKS` reply carries the CLIENT's envelope sequence, so a data
    /// datagram numbered at or below the latest inbound envelope shares its number
    /// with an ACK the client may already have taken. Measured 2026-12-03
    /// (`docs/archive/logs/carrier-inbound.md` L16): the ACK for the client's envelope 8
    /// left 35 ms before the `0x40a`, also envelope 8, and nothing from the `0x40a`
    /// on reached a handler. The reference applies the same rule on every inbound
    /// datagram (`next_out_seq = max(next_out_seq, inbound + 1)` in `rep.py`).
    fn keep_envelope_ahead_of(&mut self, inbound: u16) {
        let next = inbound.wrapping_add(1);
        if next.wrapping_sub(self.post_v3_envelope_seq).cast_signed() > 0 {
            self.post_v3_envelope_seq = next;
        }
    }

    /// Give the session the post-registration rungs to send after the V3 answer.
    pub fn set_ladder(&mut self, ladder: PostV3Ladder) {
        self.ladder = Some(ladder);
    }

    /// Queue a remote-actor presence change for this observer.
    ///
    /// Multiple moves of the same actor coalesce to the newest position; a
    /// removal cancels any unsent present for the same actor. Order is kept
    /// between different actors and across a remove followed by a reconnect.
    pub fn queue_remote_change(&mut self, change: RemoteActorChange) {
        match change {
            RemoteActorChange::Present { actor, .. } => {
                if let Some(slot) = self.pending_remote.iter_mut().find(|queued| {
                    matches!(queued, RemoteActorChange::Present { actor: queued_actor, .. } if *queued_actor == actor)
                }) {
                    *slot = change;
                } else {
                    self.pending_remote.push(change);
                }
            }
            RemoteActorChange::Absent { actor } => {
                let Some(position) = self.pending_remote.iter().position(|queued| {
                    matches!(
                        queued,
                        RemoteActorChange::Present { actor: queued_actor, .. }
                            | RemoteActorChange::Absent { actor: queued_actor }
                            if *queued_actor == actor
                    )
                }) else {
                    self.pending_remote.push(change);
                    return;
                };
                self.pending_remote[position] = change;
                let mut seen = false;
                self.pending_remote.retain(|queued| {
                    let same = matches!(
                        queued,
                        RemoteActorChange::Present { actor: queued_actor, .. }
                            | RemoteActorChange::Absent { actor: queued_actor }
                            if *queued_actor == actor
                    );
                    if !same {
                        return true;
                    }
                    let keep = !seen;
                    seen = true;
                    keep
                });
            }
        }
    }

    /// Number of unsent remote-actor presence changes for this observer.
    #[must_use]
    pub fn pending_remote_len(&self) -> usize {
        self.pending_remote.len()
    }

    /// Pause or resume the periodic local-player state stream (record 1).
    ///
    /// Pausing prevents a NEW burst from starting in [`Self::pump_state_stream`]
    /// (no `state_stream_chunks`, no `set_tracked_objectives`, no replication
    /// sequence or variant consumed), while a burst already placed in
    /// `state_burst` finishes chunk by chunk at `CHUNK_GAP_MS` spacing so the
    /// client's chunk reassembler is never cut mid-message. Resuming when paused
    /// makes the next burst due immediately (`next_state_at_ms = Some(clock_ms)`);
    /// since the previous burst advanced the variant and counter at its start,
    /// the resumed burst uses the next variant and a fresh counter. The one-shot
    /// plan rungs, heartbeat, keepalive, resends, ACKs, time replies and journal
    /// are unaffected.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the single pause/resume setter is part of the F3c API; callers pass true/false once per peer"
    )]
    pub fn set_player_state_flowing(&mut self, flowing: bool, clock_ms: u32) {
        if flowing {
            if self.player_state_paused {
                self.player_state_paused = false;
                if self.ladder.is_some() {
                    self.next_state_at_ms = Some(clock_ms);
                } else {
                    self.next_state_at_ms = None;
                }
            }
        } else {
            self.player_state_paused = true;
        }
    }

    /// Whether the periodic local-player state stream is paused.
    #[must_use]
    pub const fn is_player_state_paused(&self) -> bool {
        self.player_state_paused
    }

    /// Whether the post-registration ladder has been armed by a V3 answer.
    #[must_use]
    pub const fn post_v3_armed(&self) -> bool {
        self.armed_at_ms.is_some()
    }

    /// Emit the one datagram that is now due, if any.
    ///
    /// Three emitters can own a tick, in the reference's order
    /// (`PeerSession.tick`: `maybe_keepalive`, then `maybe_heartbeat`, then
    /// `maybe_pump_replay`): the transport keepalive, the repeating `0x15d`
    /// heartbeat, and the ladder's own plan. The first one that is due fires and
    /// the others wait for the next call, so a coarse poll can never dump a
    /// backlog -- [`Self::ladder_wait_ms`] is what lets a driver sleep exactly
    /// until the next one.
    ///
    /// The keepalive is armed by the registration answer alone, so a session with
    /// no ladder still keeps the client's transport alive; the heartbeat and the
    /// plan are armed with the ladder, and a plan that has drained does not stop
    /// the heartbeat either. The heartbeat and deferred time replies wait while a
    /// chunked message is mid-burst, so no reliable channel-0 record can land
    /// between its chunks and be swallowed by the client's reassembler.
    ///
    /// # Errors
    /// Returns a [`RepError`] only when one of the server's own planned
    /// datagrams cannot be framed.
    pub fn tick(&mut self, clock_ms: u32) -> Result<Vec<Vec<u8>>, RepError> {
        if !self.pending_time_replies.is_empty() && !self.chunked_message_in_progress() {
            return self.flush_pending_time_replies(clock_ms);
        }
        if let Some(due) = self.next_keepalive_at_ms
            && clock_ms.wrapping_sub(due).cast_signed() >= 0
        {
            self.next_keepalive_at_ms = Some(clock_ms.wrapping_add(self.keepalive_ms));
            let datagram = clock_sync(self.post_v3_envelope_seq, clock_ms)?;
            self.post_v3_envelope_seq = self.post_v3_envelope_seq.wrapping_add(1);
            return Ok(vec![datagram]);
        }
        if let Some(due) = self.next_heartbeat_at_ms
            && clock_ms.wrapping_sub(due).cast_signed() >= 0
            && !self.chunked_message_in_progress()
        {
            let Some(ladder) = self.ladder.as_ref() else {
                return Ok(Vec::new());
            };
            let payload = ladder.heartbeat_payload(self.heartbeat_tick)?;
            self.next_heartbeat_at_ms = Some(clock_ms.wrapping_add(HEARTBEAT_PERIOD_MS));
            self.heartbeat_tick = self.heartbeat_tick.wrapping_add(HEARTBEAT_TICK_STEP);
            let datagram = self.send_reliable(payload, None, clock_ms)?;
            return Ok(vec![datagram]);
        }
        if self.ladder.is_none() {
            return Ok(Vec::new());
        }
        if let Some(due) = self.next_release_at_ms {
            // Signed wrap-space compare: a negative difference means "not yet".
            if clock_ms.wrapping_sub(due).cast_signed() < 0 {
                return Ok(Vec::new());
            }
        } else {
            // The plan is drained: the world must keep streaming state, because
            // the client only simulates the local player while it receives the
            // player's own 0x08 bundle.
            return self.pump_state_stream(clock_ms);
        }
        let Some(record) = self
            .ladder
            .as_ref()
            .and_then(|ladder| ladder.records().get(self.next_post_v3))
        else {
            self.next_release_at_ms = None;
            return self.pump_state_stream(clock_ms);
        };

        if record.rung() == crate::ladder::Rung::Spawn
            && !self.ladder.as_ref().is_some_and(PostV3Ladder::spawn_sealed)
        {
            return Err(LadderError::UnsealedSpawn.into());
        }
        let (payload, chunk, offset) = (
            record.payload().to_vec(),
            record.chunk(),
            record.offset_ms(),
        );
        self.next_post_v3 += 1;
        let next_gap = self
            .ladder
            .as_ref()
            .and_then(|ladder| ladder.records().get(self.next_post_v3))
            .map(|next| {
                // The plan's own offset difference is the reference's gap: 4 ms
                // between chunks of one message, 30 ms between messages.
                next.offset_ms().saturating_sub(offset)
            });
        self.next_release_at_ms = next_gap.map(|gap| clock_ms.wrapping_add(gap));
        let datagram = self.send_reliable(payload, chunk, clock_ms)?;
        Ok(vec![datagram])
    }

    /// Whether a chunked message has sent some chunks and still has more to send.
    ///
    /// The periodic stream's remaining chunks live in `state_burst`; the plan's
    /// next record is a continuation chunk exactly when its chunk index is above
    /// zero. A reliable single-record datagram between those chunks is what made
    /// the client's `MF_CHUNKS` reassembler concatenate the heartbeat into the
    /// message and read a fragment header 13 bytes off.
    fn chunked_message_in_progress(&self) -> bool {
        if !self.state_burst.is_empty() || !self.remote_burst.is_empty() {
            return true;
        }
        self.ladder
            .as_ref()
            .and_then(|ladder| ladder.records().get(self.next_post_v3))
            .and_then(PlannedRecord::chunk)
            .is_some_and(|chunk| chunk.index() > 0)
    }

    /// Send the next datagram of the periodic local-player state stream.
    ///
    /// After the plan drains the server must not go quiet: the client simulates
    /// the local player only while it receives the player's own replicated state
    /// (record 1), and the stream is what keeps the connection's own liveness
    /// counters busy. One chunk leaves per call, `CHUNK_GAP_MS` apart, and a
    /// whole bundle every `STATE_STREAM_PERIOD_MS`; the chunks go through
    /// `send_reliable` because the stream must pass the client's replication gate
    /// (its counters are fresh, but the Carrier path is the reliable one the
    /// reference uses for every state send).
    fn pump_state_stream(&mut self, clock_ms: u32) -> Result<Vec<Vec<u8>>, RepError> {
        if let Some(due) = self.state_burst_at_ms
            && clock_ms.wrapping_sub(due).cast_signed() < 0
        {
            return Ok(Vec::new());
        }
        if self.state_burst.is_empty() && self.remote_burst.is_empty() {
            let local_due = !self.player_state_paused
                && self
                    .next_state_at_ms
                    .is_some_and(|due| clock_ms.wrapping_sub(due).cast_signed() >= 0);
            if local_due {
                let Some(ladder) = self.ladder.as_mut() else {
                    return Ok(Vec::new());
                };
                if let Some(journal) = &self.journal
                    && let Some(selection) = journal.world.sim().tracked(journal.actor)
                {
                    ladder.set_tracked_objectives(
                        selection.tracked().iter().map(|id| id.value()).collect(),
                    )?;
                }
                self.state_burst = ladder.state_stream_chunks()?;
                self.next_state_at_ms = Some(clock_ms.wrapping_add(STATE_STREAM_PERIOD_MS));
            } else if !self.pending_remote.is_empty() {
                if self.ladder.is_none() {
                    return Ok(Vec::new());
                }
                let change = self.pending_remote.remove(0);
                match change {
                    RemoteActorChange::Present { actor, position } => {
                        let register = !self.registered_remote.contains(&actor);
                        let state_chunks = {
                            let Some(ladder) = self.ladder.as_mut() else {
                                return Ok(Vec::new());
                            };
                            ladder.remote_actor_chunks(actor, position)?
                        };
                        let mut chunks = Vec::new();
                        if register {
                            chunks.extend(chunk_state_record(client_add_entry_record(actor)?));
                        }
                        chunks.extend(state_chunks);
                        if register {
                            self.registered_remote.insert(actor);
                        }
                        self.remote_burst = chunks;
                    }
                    RemoteActorChange::Absent { actor } => {
                        self.registered_remote.remove(&actor);
                        let payload = client_remove_entry_record(actor)?;
                        self.remote_burst = chunk_state_record(payload);
                    }
                }
            } else {
                return Ok(Vec::new());
            }
        }
        let (payload, chunk) = if self.state_burst.is_empty() {
            let Some(chunk) = self.remote_burst.first().cloned() else {
                self.state_burst_at_ms = None;
                return Ok(Vec::new());
            };
            self.remote_burst.remove(0);
            chunk
        } else {
            let Some(chunk) = self.state_burst.first().cloned() else {
                self.state_burst_at_ms = None;
                return Ok(Vec::new());
            };
            self.state_burst.remove(0);
            chunk
        };
        self.state_burst_at_ms = if self.state_burst.is_empty() && self.remote_burst.is_empty() {
            None
        } else {
            Some(clock_ms.wrapping_add(CHUNK_GAP_MS))
        };
        let datagram = self.send_reliable(payload, chunk, clock_ms)?;
        Ok(vec![datagram])
    }

    /// Milliseconds until the next datagram is due, once armed.
    ///
    /// The heartbeat, the plan, the stream and the resend clock are deadlines,
    /// so this is the smallest of them. `None` when none is armed. `Some(0)`
    /// when a datagram or deferred reply is already due. A caller that sleeps for
    /// this long (capped by its own tick) honours the reference's 4 ms chunk gap
    /// without polling. The heartbeat, deferred time replies and resend deadline
    /// are ignored while a chunked message is mid-burst, because [`Self::tick`]
    /// and [`Self::resend_due`] withhold them until the burst finishes.
    #[must_use]
    pub fn ladder_wait_ms(&self, clock_ms: u32) -> Option<u32> {
        let chunked = self.chunked_message_in_progress();
        let pending_time_due =
            (!self.pending_time_replies.is_empty() && !chunked).then_some(clock_ms);
        let plan_due = self.next_release_at_ms.filter(|_| {
            self.ladder
                .as_ref()
                .and_then(|ladder| ladder.records().get(self.next_post_v3))
                .is_some()
        });
        let heartbeat_due = self.next_heartbeat_at_ms.filter(|_| !chunked);
        let resend_due = if chunked {
            None
        } else {
            self.next_resend_at_ms()
        };
        // The stream starts once the plan drains, so its deadline is stale while
        // plan records are still pending. A paused stream contributes no
        // deadline (otherwise a stale due instant would return Some(0) in a
        // loop); an in-flight burst still contributes `state_burst_at_ms`.
        let stream_due = if self.player_state_paused || self.ladder.is_none() {
            None
        } else {
            self.next_state_at_ms
                .filter(|_| self.next_release_at_ms.is_none())
        };
        let remote_due = (!self.pending_remote.is_empty()
            && !chunked
            && self.next_release_at_ms.is_none()
            && self.state_burst.is_empty()
            && self.remote_burst.is_empty()
            && self.ladder.is_some())
        .then_some(clock_ms);
        [
            heartbeat_due,
            plan_due,
            stream_due,
            remote_due,
            self.state_burst_at_ms,
            pending_time_due,
            resend_due,
        ]
        .into_iter()
        .flatten()
        .map(|due| {
            let ahead = due.wrapping_sub(clock_ms);
            // Signed wrap-space: a "negative" remaining time is already due.
            if ahead.cast_signed() <= 0 { 0 } else { ahead }
        })
        .min()
    }

    /// Whether the acceptance flight has gone out.
    #[must_use]
    pub const fn handshake_done(&self) -> bool {
        self.handshake_done
    }

    /// Whether the registration response has gone out.
    #[must_use]
    pub const fn v3_responded(&self) -> bool {
        self.v3_responded
    }

    /// How many `SM_CONNECT_REQUEST` datagrams this session has answered.
    ///
    /// One is the handshake the client needs to open the REP connection; more than
    /// one means the client asked again after that connection was already
    /// accepted, which is the only wire shape a late Carrier connection handshake
    /// can take. The caller logs it, because it is the measurement that decides
    /// whether the client's actor game connection is a transport handshake it
    /// expects us to answer or a condition it owns.
    #[must_use]
    pub const fn connect_replies(&self) -> u32 {
        self.connect_replies
    }

    /// Answer one decrypted application datagram.
    ///
    /// # Errors
    /// Returns a [`RepError`] only when one of the server's own replies cannot be
    /// framed; bad client input yields an empty reply list.
    pub fn on_app_data(
        &mut self,
        datagram: &[u8],
        clock_ms: u32,
    ) -> Result<Vec<Vec<u8>>, RepError> {
        self.on_app_data_reported(datagram, clock_ms)
            .map(|answer| answer.replies)
    }

    /// Answer one decrypted application datagram and report what it contained.
    ///
    /// Same decision as [`Self::on_app_data`], plus the records the client sent
    /// with the verdict each one got, so the caller can print the inbound side of
    /// the connection and not only the outbound one.
    ///
    /// # Errors
    /// Returns a [`RepError`] only when one of the server's own replies cannot be
    /// framed; bad client input yields a report with the parse reason.
    pub fn on_app_data_reported(
        &mut self,
        datagram: &[u8],
        clock_ms: u32,
    ) -> Result<RepAnswer, RepError> {
        let sequence = match Envelope::decode(datagram) {
            Ok((envelope, _)) => envelope.sequence(),
            Err(error) => return Ok(RepAnswer::unparsed(RepParseError::Envelope(error))),
        };
        self.inbound_count = self.inbound_count.saturating_add(1);

        // The reference's rule: an ACK may leave once `ack_coalesce_ms` have passed
        // since the last one (`now - last_ack_at >= ACK_COALESCE_S`). The old
        // compare against a future deadline wrapped, so it ACKed every datagram for
        // 50 ms and then none for the next 50.
        let ack_allowed = self
            .last_ack_ms
            .is_none_or(|last| clock_ms.wrapping_sub(last) >= self.ack_coalesce_ms);
        if ack_allowed {
            self.last_ack_ms = Some(clock_ms);
        }
        let ack_first = ack_window_first(sequence, self.inbound_count, self.ack_window);
        let connect_reply = if self
            .next_connect_reply_ms
            .is_none_or(|due| clock_ms.wrapping_sub(due).cast_signed() >= 0)
        {
            ConnectReply::Allowed
        } else {
            ConnectReply::Cooldown
        };

        let request = RepRequest {
            app: datagram,
            client_env_seq: sequence,
            handshake_done: self.handshake_done,
            connect_reply,
            v3_done: self.v3_responded,
            ack_allowed,
            ack_first,
            clock_ms,
        };
        let journal = self
            .journal
            .as_mut()
            .filter(|_| self.handshake_done && self.v3_responded);
        let outcome = process(&request, journal)?;
        if outcome.answered_v3 {
            let character_id = outcome.character_id.ok_or(LadderError::SpawnIdentity {
                field: "character_id",
            })?;
            if let Some(ladder) = self.ladder.as_mut() {
                let journal_actor = self.journal.as_ref().map(|journal| journal.guid);
                let actor_guid = journal_actor.unwrap_or_else(|| ladder.actor_guid());
                ladder.seal_spawn_identity(character_id, actor_guid)?;
            }
        }
        self.in_flight
            .retain(|flight| !outcome.acked.contains(&flight.envelope));
        if let Some(payload) = outcome.registration_record.clone() {
            self.in_flight.push(InFlight {
                envelope: sequence.wrapping_add(1),
                payload,
                chunk: None,
                message_seq: 0,
                reliable_seq: 0,
                sent_at_ms: clock_ms,
                resends: 0,
            });
        }
        if let Some(facet) = outcome.time_facet {
            self.time_facet = Some(facet);
        }
        if outcome.had_connect_request {
            self.handshake_done = true;
            self.connect_replies = self.connect_replies.saturating_add(1);
            self.next_connect_reply_ms = Some(clock_ms.wrapping_add(CONNECT_REPLY_COOLDOWN_MS));
        }
        if outcome.answered_v3 {
            self.v3_responded = true;
            // The post-V3 stream goes out on the SERVER's clock, starting on the
            // first tick after the registration answer.
            //
            // The outbound envelope counter is the reference's `next_out_seq`:
            // `max(1, inbound + 1)`, and the V3 answer is built from
            // `inbound + 1` WITHOUT consuming it. So the keepalive takes
            // `inbound + 1` and the ladder's first record takes `inbound + 2`,
            // exactly as `PeerSession.on_app_data` -> `maybe_keepalive` ->
            // `maybe_pump_replay` order them.
            self.post_v3_envelope_seq = sequence.wrapping_add(1);
            self.post_v3_message_seq = 1;
            self.post_v3_reliable_seq = 1;
            self.next_keepalive_at_ms = Some(clock_ms);
            if self.armed_at_ms.is_none()
                && let Some(ladder) = self.ladder.as_ref()
            {
                self.armed_at_ms = Some(clock_ms);
                self.next_post_v3 = 0;
                self.next_release_at_ms = ladder
                    .records()
                    .first()
                    .map(|first| clock_ms.wrapping_add(first.offset_ms()));
                // The heartbeat owns the first post-V3 slot: it is due before the
                // plan's first record, and its tick continues the captured series
                // from the ping the corpus carries.
                self.heartbeat_tick = ladder.heartbeat().tick();
                self.next_heartbeat_at_ms =
                    Some(clock_ms.wrapping_add(ladder.heartbeat().first_offset_ms()));
                // The local-player stream starts once the plan has drained, so it
                // never re-applies a bundle the plan is still delivering.
                self.next_state_at_ms = Some(clock_ms.wrapping_add(state_stream_start_ms(ladder)));
            }
        } else if self.v3_responded {
            self.keep_envelope_ahead_of(sequence);
        }
        Ok(outcome.into_answer())
    }
}

#[derive(Debug)]
struct Journal {
    guid: [u8; 16],
    actor: ActorId,
    world: World,
    last_sequence: Option<u16>,
}

/// Bytes of the client channel-0 container: `[u32 BE crc32][u32 BE len]`.
const CLIENT_CONTAINER_HEADER: usize = 8;

/// Offset of the typed marker inside an actor frame: 16-byte GUID + marker.
const ACTOR_FRAME_MARKER_AT: usize = 16;

/// CRC-32 of the client's record container: IEEE 802.3 reflected, zlib `crc32`.
fn crc32_ieee(bytes: &[u8]) -> u32 {
    const POLYNOMIAL: u32 = 0xEDB8_8320;
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let lsb = crc & 1;
            crc = (crc >> 1) ^ (POLYNOMIAL & lsb.wrapping_neg());
        }
    }
    !crc
}

/// Decode one actor frame without a length prefix: GUID, marker, wire id, body.
fn read_actor_frame_body(frame: &[u8]) -> Result<([u8; 16], u32, &[u8]), WireError> {
    let mut reader = Reader::new(frame);
    let mut guid = [0; 16];
    guid.copy_from_slice(reader.take("actor_id", 16)?);
    if reader.take("marker", RECORD_TYPE_MARKER.len())? != RECORD_TYPE_MARKER {
        return Err(WireError::Unexpected { field: "marker" });
    }
    let wire_id = u32::try_from(reader.prefix_varint("wire_id")?)
        .map_err(|_| WireError::Unexpected { field: "wire_id" })?;
    let remaining = reader.remaining();
    let body = reader.take("body", remaining)?;
    Ok((guid, wire_id, body))
}

/// Whether a channel-0 payload uses the client container or the legacy
/// `prefix_varint length` frame list.
fn is_client_container(payload: &[u8]) -> bool {
    if payload.len() < CLIENT_CONTAINER_HEADER {
        return false;
    }
    let declared = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]) as usize;
    let remaining = payload.len() - CLIENT_CONTAINER_HEADER;
    let marker_at = CLIENT_CONTAINER_HEADER + ACTOR_FRAME_MARKER_AT;
    declared == remaining
        || payload
            .get(marker_at..marker_at + RECORD_TYPE_MARKER.len())
            .is_some_and(|marker| marker == RECORD_TYPE_MARKER)
}

/// Parse one frame from the client container: CRC, length, then the frame.
fn parse_client_container(payload: &[u8]) -> Result<([u8; 16], u32, &[u8]), FrameError> {
    let declared_crc = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
    let declared_len = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]);
    let frame = &payload[CLIENT_CONTAINER_HEADER..];
    if declared_len as usize != frame.len() {
        return Err(FrameError::LengthMismatch {
            declared: declared_len,
            actual: frame.len(),
        });
    }
    let computed = crc32_ieee(frame);
    if computed != declared_crc {
        return Err(FrameError::CrcMismatch {
            declared: declared_crc,
            computed,
        });
    }
    if frame.is_empty() {
        return Err(FrameError::Empty);
    }
    read_actor_frame_body(frame).map_err(FrameError::Frame)
}

impl Journal {
    fn receive(
        &mut self,
        record: &MessageRecord,
        decisions: &mut Vec<Result<DecisionRecord, DispatchError>>,
    ) {
        if record.channel() != 0 || record.num_chunks() != 1 || !record.is_reliable() {
            return;
        }
        // Tracking requests replace the whole list. A retry in a fresh
        // envelope must not restore an older selection.
        let sequence = record.reliable_sequence();
        if self
            .last_sequence
            .is_some_and(|last| sequence.wrapping_sub(last).cast_signed() <= 0)
        {
            return;
        }
        let payload = record.payload();
        if payload.is_empty() {
            decisions.push(Err(DispatchError::InvalidFrame {
                source: FrameError::Empty,
            }));
            return;
        }
        if is_client_container(payload) {
            match parse_client_container(payload) {
                Ok((guid, wire_id, body)) => {
                    self.dispatch_frame(guid, wire_id, body, sequence, decisions);
                }
                Err(error) => {
                    decisions.push(Err(DispatchError::InvalidFrame { source: error }));
                }
            }
            return;
        }
        let mut frames = Reader::new(payload);
        while !frames.is_empty() {
            match read_actor_frame(&mut frames) {
                Ok((guid, wire_id, body)) => {
                    self.dispatch_frame(guid, wire_id, body, sequence, decisions);
                }
                Err(error) => {
                    decisions.push(Err(DispatchError::InvalidFrame {
                        source: FrameError::Frame(error),
                    }));
                    break;
                }
            }
        }
    }

    fn dispatch_frame(
        &mut self,
        guid: [u8; 16],
        wire_id: u32,
        body: &[u8],
        sequence: u16,
        decisions: &mut Vec<Result<DecisionRecord, DispatchError>>,
    ) {
        if wire_id != MsgObjectivesUpdateTrackedObjectives::WIRE_ID {
            return;
        }
        if guid != self.guid {
            decisions.push(Err(DispatchError::ActorMismatch));
            return;
        }
        let result = self.world.dispatch(self.actor, wire_id, body);
        if result.is_ok() {
            self.last_sequence = Some(sequence);
        }
        decisions.push(result);
    }
}

impl Default for RepSession {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use everfall_wire::SM_CONNECT_REQUEST;
    use everfall_wire::{Compression, Datagram};

    fn tracking_frame(guid: [u8; 16], actor: u64, ids: &[u64]) -> Vec<u8> {
        let request = MsgObjectivesUpdateTrackedObjectives {
            local_facet_id: 7,
            local_actor_id_word0: actor,
            tracked_objective_ids: ids.to_vec(),
        };
        let mut frame = guid.to_vec();
        frame.extend(RECORD_TYPE_MARKER);
        everfall_wire::Writer::new(&mut frame)
            .prefix_varint(u64::from(MsgObjectivesUpdateTrackedObjectives::WIRE_ID))
            .expect("wire ID");
        request.encode(&mut frame).expect("tracking body");
        let mut payload = Vec::new();
        everfall_wire::Writer::new(&mut payload)
            .vlq32(frame.len() as u64)
            .expect("length");
        payload.extend(frame);
        payload
    }

    /// The actor GUID from the live journal run (`ClientAddEntry` wire order).
    const OBSERVED_ACTOR_GUID: [u8; 16] = [
        0x1a, 0x95, 0x4a, 0xbc, 0x4b, 0x31, 0x85, 0xbf, 0xbe, 0x37, 0xc3, 0xd8, 0x59, 0x26, 0x18,
        0xe0,
    ];

    /// The Objectives facet local id measured in live 0x5b2 bodies.
    const OBSERVED_FACET_ID: u64 = 0x180f_8d4e_5736_97c6;

    /// The first eight GUID bytes read little-endian, as the body carries it BE.
    const OBSERVED_ACTOR_WORD: u64 = 0xbf85_314b_bc4a_951a;

    /// The 45-byte live channel-0 payload shape: 8-byte container plus a 37-byte
    /// frame whose count is 0. The head matches the record at 15:52:18.939 in
    /// `.azoth/logs/runs/run-20261219-journal-D/netd.log`.
    const OBSERVED_45_BYTE_PAYLOAD: &str = "f9b3ea55000000251a954abc4b3185bfbe37c3d8592618e00001b216180f8d4e573697c6bf85314bbc4a951a00";

    fn client_tracking_payload(guid: [u8; 16], facet: u64, actor: u64, ids: &[u64]) -> Vec<u8> {
        let request = MsgObjectivesUpdateTrackedObjectives {
            local_facet_id: facet,
            local_actor_id_word0: actor,
            tracked_objective_ids: ids.to_vec(),
        };
        let mut frame = guid.to_vec();
        frame.extend(RECORD_TYPE_MARKER);
        everfall_wire::Writer::new(&mut frame)
            .prefix_varint(u64::from(MsgObjectivesUpdateTrackedObjectives::WIRE_ID))
            .expect("wire ID");
        request.encode(&mut frame).expect("tracking body");
        let mut payload = Vec::with_capacity(CLIENT_CONTAINER_HEADER + frame.len());
        payload.extend_from_slice(&crc32_ieee(&frame).to_be_bytes());
        payload.extend_from_slice(&(frame.len() as u32).to_be_bytes());
        payload.extend_from_slice(&frame);
        payload
    }

    fn deliver(session: &mut RepSession, payload: Vec<u8>, sequence: u16) -> RepAnswer {
        let record = MessageRecord::new(0, payload)
            .with_reliable()
            .with_reliable_sequence(sequence);
        let app = Datagram::new(Envelope::new(7, Compression::Plaintext), vec![record])
            .encode()
            .expect("datagram");
        session.on_app_data_reported(&app, 100).expect("REP")
    }

    #[test]
    fn the_client_container_crc_is_the_zlib_ieee_crc32() {
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
        let payload = hex_bytes(OBSERVED_45_BYTE_PAYLOAD);
        assert_eq!(crc32_ieee(&payload[CLIENT_CONTAINER_HEADER..]), 0xF9B3_EA55);
    }

    #[test]
    fn the_real_45_byte_container_payload_dispatches_and_clears_the_selection() {
        let payload = client_tracking_payload(
            OBSERVED_ACTOR_GUID,
            OBSERVED_FACET_ID,
            OBSERVED_ACTOR_WORD,
            &[],
        );
        assert_eq!(payload.len(), 45);
        assert_eq!(payload, hex_bytes(OBSERVED_45_BYTE_PAYLOAD));
        assert_eq!(
            &payload[..16],
            &hex_bytes("f9b3ea55000000251a954abc4b3185bf")[..]
        );

        let mut session = RepSession::with_journal(OBSERVED_ACTOR_GUID, [11, 12]);
        assert_eq!(
            session.seed_tracked_objectives([11, 12]),
            Some(Decision::Accepted)
        );
        session.handshake_done = true;
        session.v3_responded = true;
        let answer = deliver(&mut session, payload, 1);
        let record = answer.journal[0].as_ref().expect("decision");
        assert_eq!(record.card, MsgObjectivesUpdateTrackedObjectives::UID);
        assert_eq!(record.facet_id, OBSERVED_FACET_ID);
        assert_eq!(record.actor.word0(), OBSERVED_ACTOR_WORD);
        assert_eq!(record.decision, Decision::Accepted);
        assert_eq!(session.tracked_objectives().expect("state").count(), 0);
    }

    #[test]
    fn thirteen_consecutive_container_records_all_reach_the_journal_once() {
        let mut session = RepSession::with_journal(OBSERVED_ACTOR_GUID, [11]);
        session.handshake_done = true;
        session.v3_responded = true;
        for sequence in 1..=13u16 {
            let ids: &[u64] = if sequence % 2 == 0 { &[11] } else { &[] };
            let payload = client_tracking_payload(
                OBSERVED_ACTOR_GUID,
                OBSERVED_FACET_ID,
                OBSERVED_ACTOR_WORD,
                ids,
            );
            let answer = deliver(&mut session, payload, sequence);
            assert_eq!(answer.journal.len(), 1, "sequence {sequence}");
            assert_eq!(
                answer.journal[0].as_ref().expect("decision").decision,
                Decision::Accepted
            );
        }
        assert_eq!(session.tracked_objectives().expect("state").count(), 0);

        let duplicate = client_tracking_payload(
            OBSERVED_ACTOR_GUID,
            OBSERVED_FACET_ID,
            OBSERVED_ACTOR_WORD,
            &[11],
        );
        assert!(
            deliver(&mut session, duplicate.clone(), 13)
                .journal
                .is_empty()
        );
        assert!(deliver(&mut session, duplicate, 12).journal.is_empty());
        let next = client_tracking_payload(
            OBSERVED_ACTOR_GUID,
            OBSERVED_FACET_ID,
            OBSERVED_ACTOR_WORD,
            &[11],
        );
        let answer = deliver(&mut session, next, 14);
        assert_eq!(answer.journal.len(), 1);
        assert_eq!(
            session
                .tracked_objectives()
                .expect("state")
                .collect::<Vec<_>>(),
            [11]
        );
    }

    #[test]
    fn a_malformed_container_frame_is_reported_and_preserves_the_selection() {
        let mut session = RepSession::with_journal(OBSERVED_ACTOR_GUID, [11, 12]);
        session.handshake_done = true;
        session.v3_responded = true;
        assert_eq!(
            session.seed_tracked_objectives([11, 12]),
            Some(Decision::Accepted)
        );
        let payload = hex_bytes(OBSERVED_45_BYTE_PAYLOAD);

        let mut bad_len = payload.clone();
        bad_len[7] = 0x24;
        assert!(matches!(
            deliver(&mut session, bad_len, 1).journal.as_slice(),
            [Err(DispatchError::InvalidFrame {
                source: FrameError::LengthMismatch {
                    declared: 36,
                    actual: 37
                }
            })]
        ));

        let mut bad_crc = payload.clone();
        bad_crc[0] ^= 0x01;
        assert!(matches!(
            deliver(&mut session, bad_crc, 2).journal.as_slice(),
            [Err(DispatchError::InvalidFrame {
                source: FrameError::CrcMismatch { .. }
            })]
        ));

        let mut no_marker = payload.clone();
        no_marker[CLIENT_CONTAINER_HEADER + ACTOR_FRAME_MARKER_AT] ^= 0xFF;
        let crc = crc32_ieee(&no_marker[CLIENT_CONTAINER_HEADER..]);
        no_marker[..4].copy_from_slice(&crc.to_be_bytes());
        assert!(matches!(
            deliver(&mut session, no_marker, 3).journal.as_slice(),
            [Err(DispatchError::InvalidFrame {
                source: FrameError::Frame(WireError::Unexpected { field: "marker" })
            })]
        ));

        let truncated = payload[..payload.len() - 1].to_vec();
        assert!(matches!(
            deliver(&mut session, truncated, 4).journal.as_slice(),
            [Err(DispatchError::InvalidFrame {
                source: FrameError::LengthMismatch {
                    declared: 37,
                    actual: 36
                }
            })]
        ));
        assert_eq!(
            session
                .tracked_objectives()
                .expect("state")
                .collect::<Vec<_>>(),
            [11, 12]
        );
    }

    #[test]
    fn the_registered_session_resolves_the_same_frame_against_its_own_catalog() {
        let guid = 42u128.to_le_bytes();
        let frame = tracking_frame(guid, 42, &[11, 12]);
        for known in [11, 12] {
            let mut session = RepSession::with_journal(guid, [known]);
            session.handshake_done = true;
            assert!(deliver(&mut session, frame.clone(), 1).journal.is_empty());
            assert!(session.tracked_objectives().is_none());
            session.v3_responded = true;
            let answer = deliver(&mut session, frame.clone(), 1);
            let record = answer.journal[0].as_ref().expect("decision");
            assert!(matches!(
                record.decision,
                everfall_sim::Decision::Corrected(_)
            ));
            assert_eq!(
                session
                    .tracked_objectives()
                    .expect("state")
                    .collect::<Vec<_>>(),
                [known]
            );
        }
    }

    #[test]
    fn stale_malformed_and_foreign_updates_cannot_replace_the_selection() {
        let guid = 42u128.to_le_bytes();
        let mut session = RepSession::with_journal(guid, [11, 12]);
        session.handshake_done = true;
        session.v3_responded = true;
        let old = tracking_frame(guid, 42, &[11]);
        deliver(&mut session, old.clone(), u16::MAX);
        deliver(&mut session, tracking_frame(guid, 42, &[12]), 0);
        for sequence in [u16::MAX, 0] {
            assert!(
                deliver(&mut session, old.clone(), sequence)
                    .journal
                    .is_empty()
            );
        }
        let mut foreign = guid;
        foreign[15] = 1;
        for frame in [
            tracking_frame(foreign, 42, &[]),
            tracking_frame(guid, 43, &[]),
        ] {
            assert_eq!(
                deliver(&mut session, frame, 1).journal,
                [Err(DispatchError::ActorMismatch)]
            );
        }
        let mut short = old.clone();
        short[0] -= 1;
        assert!(matches!(
            deliver(&mut session, short, 1).journal.as_slice(),
            [
                Err(DispatchError::Malformed { .. }),
                Err(DispatchError::InvalidFrame { .. })
            ]
        ));
        assert_eq!(
            session
                .tracked_objectives()
                .expect("state")
                .collect::<Vec<_>>(),
            [12]
        );
        assert!(deliver(&mut session, tracking_frame(guid, 42, &[]), 1).journal[0].is_ok());
        assert_eq!(session.tracked_objectives().expect("cleared").count(), 0);
    }

    #[test]
    fn the_server_seeds_the_initial_selection_before_any_client_request() {
        let guid = 42u128.to_le_bytes();
        let mut session = RepSession::with_journal(guid, [11, 12]);
        assert_eq!(
            session.seed_tracked_objectives([11, 12]),
            Some(Decision::Accepted)
        );
        assert_eq!(
            session
                .tracked_objectives()
                .expect("seeded")
                .collect::<Vec<_>>(),
            [11, 12]
        );
        session.handshake_done = true;
        session.v3_responded = true;
        let answer = deliver(&mut session, tracking_frame(guid, 42, &[12]), 1);
        assert!(answer.journal[0].is_ok());
        assert_eq!(
            session
                .tracked_objectives()
                .expect("replaced")
                .collect::<Vec<_>>(),
            [12]
        );
    }

    #[test]
    fn seeding_reports_missing_journal_and_corrects_or_rejects_bad_lists() {
        let mut session = RepSession::new();
        assert_eq!(session.seed_tracked_objectives([11, 12]), None);

        let guid = 42u128.to_le_bytes();
        let mut session = RepSession::with_journal(guid, [11]);
        assert!(matches!(
            session.seed_tracked_objectives([11, 11, 99]),
            Some(Decision::Corrected(_))
        ));
        assert_eq!(
            session
                .tracked_objectives()
                .expect("corrected")
                .collect::<Vec<_>>(),
            [11]
        );

        let mut session = RepSession::with_journal(guid, [11, 12]);
        assert!(matches!(
            session.seed_tracked_objectives(1..=9),
            Some(Decision::Rejected(_))
        ));
        assert!(session.tracked_objectives().is_none());
    }

    #[test]
    fn the_ack_window_slides_after_the_window_width() {
        assert_eq!(ack_window_first(2, 1, 16_384), 2);
        assert_eq!(ack_window_first(10, 3, 16_384), 8);
        assert_eq!(ack_window_first(100, 10, 4), 97);
        // Wrap-safe: a range that crosses the 16-bit boundary stays one short range.
        assert_eq!(ack_window_first(1, 2, 16_384), 0);
    }

    /// The real captured `SM_CONNECT_REQUEST`, envelope sequence 2
    /// (`.azoth/logs/world.log`, client build `1.400.6031.6004151`).
    const CONNECT_REQUEST: &str =
        "80010002a00005030000ffff0000000501880006ffff000000050101880002ffff2006";

    fn hex_bytes(hex: &str) -> Vec<u8> {
        (0..hex.len() / 2)
            .map(|index| {
                u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16).expect("hex digit pair")
            })
            .collect()
    }

    fn request(app: &[u8], connect_reply: ConnectReply) -> RepRequest<'_> {
        RepRequest {
            app,
            client_env_seq: 2,
            handshake_done: false,
            connect_reply,
            v3_done: false,
            ack_allowed: true,
            ack_first: 2,
            clock_ms: 0x9947_9CB9,
        }
    }

    #[test]
    fn every_received_record_is_reported_with_the_verdict_it_got() {
        let app = hex_bytes(CONNECT_REQUEST);
        let answer = handle_app_data_reported(&request(&app, ConnectReply::Allowed))
            .expect("the captured connect request is answered");

        assert_eq!(answer.envelope_sequence, Some(2));
        assert!(!answer.compressed);
        assert_eq!(answer.parse_error, None);
        assert_eq!(answer.records.len(), 3);
        let record = &answer.records[0];
        assert_eq!(record.index, 0);
        assert_eq!(record.channel, SYSTEM_CHANNEL);
        assert_eq!(record.flags, 0xA0);
        assert_eq!(record.system_message_id, Some(SM_CONNECT_REQUEST));
        assert_eq!(record.payload_len, 5);
        assert_eq!(record.head, vec![0x00, 0x00, 0x00, 0x05, 0x01]);
        assert_eq!(record.verdict, ReceivedVerdict::AnsweredConnectRequest);
        // The capture repeats the request once and piggybacks the client's ACK in
        // the SAME datagram; only the first request is answered.
        assert_eq!(
            answer.records[1].verdict,
            ReceivedVerdict::ConnectRequestAfterFirst
        );
        assert_eq!(answer.records[2].system_message_id, Some(SM_CT_ACKS));
        assert_eq!(answer.records[2].verdict, ReceivedVerdict::NoAnswerNeeded);
    }

    #[test]
    fn a_connect_request_inside_the_cooldown_is_reported_as_ignored() {
        let app = hex_bytes(CONNECT_REQUEST);
        let answer = handle_app_data_reported(&request(&app, ConnectReply::Cooldown))
            .expect("an unanswered request is not an error");

        assert!(answer.replies.is_empty());
        assert_eq!(
            answer.records[0].verdict,
            ReceivedVerdict::ConnectRequestCooldown
        );
    }

    #[test]
    fn a_registration_request_without_a_session_uuid_is_reported_not_answered() {
        let mut payload = vec![0u8; 68];
        payload[20] = RECORD_TYPE_MARKER[0];
        payload[21] = RECORD_TYPE_MARKER[1];
        payload[22] = REGISTRATION_REQUEST_WIRE_ID;
        let app = Datagram::new(
            Envelope::new(7, Compression::Plaintext),
            vec![MessageRecord::new(0, payload).with_reliable()],
        )
        .encode()
        .expect("the registration datagram encodes");

        let answer = handle_app_data_reported(&request(&app, ConnectReply::Allowed))
            .expect("an undecodable registration is not a server error");

        // The marker is there but the measured identity layout is not, so there is
        // no session uuid to echo and no invented token is sent in its place.
        assert!(answer.replies.is_empty());
        assert!(matches!(
            answer.parse_error,
            Some(RepParseError::Registration(_))
        ));
        assert_eq!(answer.records.len(), 1);
        assert_eq!(
            answer.records[0].verdict,
            ReceivedVerdict::RegistrationUndecoded
        );
        assert_eq!(answer.records[0].system_message_id, None);
    }

    #[test]
    fn a_datagram_that_does_not_parse_is_reported_with_its_reason() {
        let app = [0xFF; 4];
        let answer = handle_app_data_reported(&request(&app, ConnectReply::Allowed))
            .expect("a bad datagram is not a server error");

        assert!(answer.replies.is_empty());
        assert!(answer.records.is_empty());
        assert_eq!(answer.envelope_sequence, None);
        assert_eq!(
            answer.parse_error,
            Some(RepParseError::Envelope(CarrierError::BadEnvelopeType {
                found: 0xFF
            }))
        );
    }

    #[test]
    fn a_registration_request_is_recognised_by_its_marker() {
        let mut payload = vec![0u8; 68];
        payload[20] = RECORD_TYPE_MARKER[0];
        payload[21] = RECORD_TYPE_MARKER[1];
        payload[22] = REGISTRATION_REQUEST_WIRE_ID;
        assert!(is_registration_request(&MessageRecord::new(0, payload)));

        // Same bytes on a different channel, or below the size floor, are not it.
        assert!(!is_registration_request(&MessageRecord::new(
            1,
            vec![0u8; 68]
        )));
        assert!(!is_registration_request(&MessageRecord::new(
            0,
            vec![0u8; 8]
        )));
    }

    /// Real 119-byte channel-1 `0x635` input record from
    /// `services/world/tests/test_rep.py::TestClientRecordContainer`.
    const CAPTURED_CHANNEL1_INPUT: &str = "3f331f2d0000006f1a954abc4b3185bfbe37c3d8592618e00001b518fbde4b9a600d428fbf85314bbc4a951a00000000003c00000135000000000007ffff01200c3d3e000000000f01f7080000d7e04f40200f01013300808080803d4ccccdc02c107e800000004611f5c4452e61c42c09030000000101";

    fn live_journal_session() -> RepSession {
        let mut session = RepSession::with_journal(OBSERVED_ACTOR_GUID, [11, 12]);
        session.handshake_done = true;
        session.v3_responded = true;
        session
    }

    fn deliver_channel_record(
        session: &mut RepSession,
        channel: u8,
        payload: Vec<u8>,
        sequence: u16,
    ) -> RepAnswer {
        let record = MessageRecord::new(channel, payload).with_sequence(sequence);
        let app = Datagram::new(Envelope::new(7, Compression::Plaintext), vec![record])
            .encode()
            .expect("datagram");
        session.on_app_data_reported(&app, 100).expect("REP")
    }

    #[test]
    fn a_channel_one_input_record_is_observed_without_touching_journal_or_reply() {
        let input_payload = hex_bytes(CAPTURED_CHANNEL1_INPUT);
        let mut session = live_journal_session();
        assert_eq!(
            session.seed_tracked_objectives([11, 12]),
            Some(Decision::Accepted)
        );
        let answer = deliver_channel_record(&mut session, 1, input_payload, 1);
        assert!(
            answer.journal.is_empty(),
            "channel 1 never enters the journal"
        );
        assert_eq!(
            session
                .tracked_objectives()
                .expect("state")
                .collect::<Vec<_>>(),
            vec![11, 12],
            "the journal selection is unchanged"
        );
        let record = &answer.records[0];
        assert_eq!(record.channel, 1);
        assert!(
            matches!(record.input, Some(InputObservation::Movement { .. })),
            "expected parsed movement observation, got {:?}",
            record.input
        );
        let observation = record.input.as_ref().expect("movement observation");
        let InputObservation::Movement {
            target,
            body_len,
            marker_offset,
            yaw,
            pitch,
            x,
            y,
            samples,
        } = observation
        else {
            return;
        };
        assert_eq!(*target, OBSERVED_ACTOR_GUID);
        assert_eq!(*body_len, 91);
        assert_eq!(*marker_offset, 63);
        assert!((*yaw - -2.6885).abs() < 0.0001, "yaw {yaw}");
        assert!((*pitch - 0.0).abs() < 0.0001, "pitch {pitch}");
        assert!((*x - 9_341.441).abs() < 0.001, "x {x}");
        assert!((*y - 2_790.11).abs() < 0.001, "y {y}");
        assert_eq!(*samples, 1, "one anchor sample, not the moving buffer");
    }

    #[test]
    fn a_malformed_channel_one_record_is_counted_quietly_and_gets_no_new_reply() {
        let input_payload = hex_bytes(CAPTURED_CHANNEL1_INPUT);
        let mut valid_session = live_journal_session();
        let valid = deliver_channel_record(&mut valid_session, 1, input_payload.clone(), 1);

        let mut malformed_payload = input_payload;
        malformed_payload[0] ^= 0xff;
        let mut bad_session = live_journal_session();
        let malformed = deliver_channel_record(&mut bad_session, 1, malformed_payload, 1);

        assert_eq!(
            malformed.replies, valid.replies,
            "a corrupt channel-1 payload does not change ACK/ignore behaviour"
        );
        assert_eq!(malformed.parse_error, None);
        assert!(malformed.journal.is_empty());
        assert_eq!(malformed.records.len(), 1);
        assert!(
            matches!(
                malformed.records[0].input,
                Some(InputObservation::Malformed {
                    error: InputError::CrcMismatch { .. }
                })
            ),
            "malformed input: {:?}",
            malformed.records[0].input
        );
        // The session survives and still accepts the next valid record.
        let next =
            deliver_channel_record(&mut bad_session, 1, hex_bytes(CAPTURED_CHANNEL1_INPUT), 2);
        assert!(matches!(
            next.records[0].input,
            Some(InputObservation::Movement { .. })
        ));
    }

    #[test]
    fn a_datagram_mixing_channel_zero_journal_and_channel_one_input_keeps_journal_behaviour() {
        let tracking = client_tracking_payload(
            OBSERVED_ACTOR_GUID,
            OBSERVED_FACET_ID,
            OBSERVED_ACTOR_WORD,
            &[11],
        );
        let input_payload = hex_bytes(CAPTURED_CHANNEL1_INPUT);
        let records = vec![
            MessageRecord::new(0, tracking)
                .with_reliable()
                .with_reliable_sequence(5),
            MessageRecord::new(1, input_payload).with_sequence(1),
        ];
        let app = Datagram::new(Envelope::new(7, Compression::Plaintext), records)
            .encode()
            .expect("datagram");

        let mut session = live_journal_session();
        assert_eq!(
            session.seed_tracked_objectives([11, 12]),
            Some(Decision::Accepted)
        );
        let answer = session.on_app_data_reported(&app, 100).expect("REP");

        assert_eq!(answer.journal.len(), 1, "the 0x5b2 is still dispatched");
        let decision = answer.journal[0].as_ref().expect("accepted decision");
        assert_eq!(decision.card, MsgObjectivesUpdateTrackedObjectives::UID);
        assert_eq!(decision.decision, Decision::Accepted);
        assert_eq!(
            session
                .tracked_objectives()
                .expect("state")
                .collect::<Vec<_>>(),
            vec![11],
            "only the channel-0 request changed the selection"
        );
        assert_eq!(answer.records.len(), 2);
        assert!(answer.records[0].input.is_none());
        assert!(matches!(
            answer.records[1].input,
            Some(InputObservation::Movement { .. })
        ));
    }

    #[test]
    fn remote_queue_coalesces_moves_removes_and_reconnect_order() {
        let mut session = RepSession::new();
        let a = [0xAA; 16];
        let b = [0xBB; 16];
        let p1 = everfall_sim::PlanarPoint::new(1.0, 2.0);
        let p2 = everfall_sim::PlanarPoint::new(3.0, 4.0);
        let p3 = everfall_sim::PlanarPoint::new(5.0, 6.0);

        session.queue_remote_change(RemoteActorChange::Present {
            actor: a,
            position: p1,
        });
        session.queue_remote_change(RemoteActorChange::Present {
            actor: a,
            position: p2,
        });
        assert_eq!(
            session.pending_remote_len(),
            1,
            "moves of one actor coalesce"
        );
        assert_eq!(
            session.pending_remote,
            vec![RemoteActorChange::Present {
                actor: a,
                position: p2
            }]
        );

        // Another actor keeps its own slot after the first one.
        session.queue_remote_change(RemoteActorChange::Present {
            actor: b,
            position: p1,
        });
        assert_eq!(session.pending_remote_len(), 2);

        // Present then absent before sending: the unsent present is dropped and
        // one removal takes its slot, keeping B after A.
        session.queue_remote_change(RemoteActorChange::Absent { actor: a });
        assert_eq!(session.pending_remote_len(), 2);
        assert_eq!(
            session.pending_remote,
            vec![
                RemoteActorChange::Absent { actor: a },
                RemoteActorChange::Present {
                    actor: b,
                    position: p1
                },
            ]
        );
        // A repeated removal does not duplicate.
        session.queue_remote_change(RemoteActorChange::Absent { actor: a });
        assert_eq!(session.pending_remote_len(), 2);

        // Reconnect after a removal keeps the removal before the new presence.
        session.queue_remote_change(RemoteActorChange::Present {
            actor: a,
            position: p3,
        });
        assert_eq!(session.pending_remote_len(), 3);
        assert_eq!(
            session.pending_remote,
            vec![
                RemoteActorChange::Absent { actor: a },
                RemoteActorChange::Present {
                    actor: b,
                    position: p1
                },
                RemoteActorChange::Present {
                    actor: a,
                    position: p3
                },
            ]
        );

        // A move after the reconnect updates the queued presence in place.
        session.queue_remote_change(RemoteActorChange::Present {
            actor: a,
            position: p2,
        });
        assert_eq!(session.pending_remote_len(), 3);
        assert_eq!(
            session.pending_remote[2],
            RemoteActorChange::Present {
                actor: a,
                position: p2
            }
        );

        // Leaving again cancels the queued reconnect presence, collapsing back
        // to the single removal still owed to the observer in its first slot.
        session.queue_remote_change(RemoteActorChange::Absent { actor: a });
        assert_eq!(session.pending_remote_len(), 2);
        assert_eq!(
            session.pending_remote,
            vec![
                RemoteActorChange::Absent { actor: a },
                RemoteActorChange::Present {
                    actor: b,
                    position: p1
                },
            ]
        );
    }
}
