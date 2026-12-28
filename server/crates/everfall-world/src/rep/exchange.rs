//! The stateless answer to one datagram: decode, decide, frame the replies.

use core::fmt;

use everfall_wire::{
    CarrierError, Envelope, MessageRecord, SM_CLOCK_SYNC, SM_CT_ACKS, SYSTEM_CHANNEL, WireError,
    acceptance_flight, acknowledged_envelopes, connect_request_welcome, ct_acks, decode_records,
    decompress_block, is_connect_request,
};

use crate::inventory::InventoryRecord;
use crate::ladder::LadderError;
use crate::{DecisionRecord, DispatchError};

use super::journal::Journal;
use super::registration::{answer_registration, is_registration_request};
use super::report::{Answered, ReceivedRecord, RepAnswer, RepParseError, report_records};
use super::time::time_sync_facet;

/// How long a session waits before it answers another `SM_CONNECT_REQUEST`
/// after V3, and between answers once the pre-V3 burst is used.
///
/// The cooldown exists so a late Carrier connection request after registration is
/// answered without every repeated request producing another flight: one answer
/// per second is the client's own lost-packet retransmit cadence
/// (`DefaultTrafficControl`'s 1000 ms timeout, quoted by the reference at
/// `PeerSession.on_app_data` and by [`acceptance_flight`]'s own note). Before
/// V3 the first [`MAX_CONNECT_REPLIES_BEFORE_V3`] answers are not coalesced: the
/// client queues several requests while a delayed DTLS handshake finishes and
/// needs each new request answered. After that burst the cooldown bounds the
/// remaining pre-V3 replies too.
pub const CONNECT_REPLY_COOLDOWN_MS: u32 = 1000;

/// Maximum pre-registration connect requests answered without the cooldown.
///
/// A delayed DTLS handshake makes the client queue 8-12 connect requests
/// (measured 10 at 1 s and 12 at 4 s). 16 covers the measured maximum with
/// headroom for longer waits while bounding a pre-registration burst to 16
/// acceptance flights; after that, a slow or retransmitting client falls back
/// to one answer per [`CONNECT_REPLY_COOLDOWN_MS`] until V3.
pub const MAX_CONNECT_REPLIES_BEFORE_V3: u32 = 16;

/// Whether a `SM_CONNECT_REQUEST` in this datagram may be answered now.
///
/// A bool would be the fourth one on [`RepRequest`], and the distinction is a
/// decision rather than a flag: the caller has already compared the cooldown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectReply {
    /// Answer the request: in the pre-V3 burst, after the pre-V3 fallback
    /// cooldown, or after the post-registration cooldown.
    Allowed,
    /// Stay silent: the client asked again inside its post-registration cooldown.
    Cooldown,
    /// Stay silent: the pre-registration burst was used and its one-second
    /// fallback cooldown has not elapsed yet.
    Bound,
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
    /// Whether a `SM_CONNECT_REQUEST` in this datagram may be answered now.
    /// Before registration the caller allows each request up to
    /// [`MAX_CONNECT_REPLIES_BEFORE_V3`]; after registration it coalesces repeats
    /// with [`CONNECT_REPLY_COOLDOWN_MS`].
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

/// The reply datagrams plus the session facts that changed.
pub(super) struct Outcome {
    pub(super) journal: Vec<Result<DecisionRecord, DispatchError>>,
    pub(super) inventory: Vec<Result<InventoryRecord, DispatchError>>,
    pub(super) replies: Vec<Vec<u8>>,
    pub(super) records: Vec<ReceivedRecord>,
    pub(super) envelope_sequence: Option<u16>,
    pub(super) compressed: bool,
    pub(super) parse_error: Option<RepParseError>,
    /// A `SM_CONNECT_REQUEST` was answered with the acceptance flight.
    pub(super) had_connect_request: bool,
    /// A registration request was answered with the `0x3` response.
    pub(super) answered_v3: bool,
    /// The `0x3` record payload, kept so it can be resent until acknowledged.
    pub(super) registration_record: Option<Vec<u8>>,
    /// Server envelopes this datagram's `SM_CT_ACKS` records acknowledge.
    pub(super) acked: Vec<u16>,
    /// The client's time facet id, when this datagram's `0x1098` named it.
    pub(super) time_facet: Option<u64>,
    /// The V3 request's character UUID, captured when the registration is answered.
    pub(super) character_id: Option<[u8; 16]>,
    /// The V3 request's session UUID (the `sig:<uuid>` field), kept for identity checks.
    pub(super) session_uuid: Option<[u8; 16]>,
    /// The V3 request's world UUID, when its `world_id` string is a UUID.
    pub(super) world_id: Option<[u8; 16]>,
}

impl Outcome {
    const fn empty() -> Self {
        Self {
            replies: Vec::new(),
            journal: Vec::new(),
            inventory: Vec::new(),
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
            session_uuid: None,
            world_id: None,
        }
    }

    pub(super) fn into_answer(self) -> RepAnswer {
        RepAnswer {
            replies: self.replies,
            journal: self.journal,
            inventory: self.inventory,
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
pub(super) fn process(
    request: &RepRequest<'_>,
    journal: Option<&mut Journal>,
) -> Result<Outcome, RepError> {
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

    // A `SM_CONNECT_REQUEST` is answered when the caller allows it: every new
    // request before registration, and one per post-registration cooldown. The
    // caller bounds the pre-registration answers with
    // [`MAX_CONNECT_REPLIES_BEFORE_V3`].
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
            journal.receive(record, &mut outcome.journal, &mut outcome.inventory);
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

/// True when a record should be acknowledged at the transport level.
///
/// The reference ACKs data envelopes so a reliable registration retry stops, but
/// never ACKs the client's own `CT_ACKS`/`CLOCK_SYNC`, which would loop.
pub(super) fn needs_acknowledgement(record: &MessageRecord) -> bool {
    record.channel() != SYSTEM_CHANNEL
        || !matches!(record.system_message_id(), Some(SM_CT_ACKS | SM_CLOCK_SYNC))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rep::ReceivedVerdict;
    use crate::rep::test_support::{CONNECT_REQUEST, hex_bytes};
    use everfall_wire::SM_CONNECT_REQUEST;
    use everfall_wire::{Compression, Datagram};
    use everfall_wire::{RECORD_TYPE_MARKER, REGISTRATION_REQUEST_WIRE_ID};

    #[test]
    fn the_ack_window_slides_after_the_window_width() {
        assert_eq!(ack_window_first(2, 1, 16_384), 2);
        assert_eq!(ack_window_first(10, 3, 16_384), 8);
        assert_eq!(ack_window_first(100, 10, 4), 97);
        // Wrap-safe: a range that crosses the 16-bit boundary stays one short range.
        assert_eq!(ack_window_first(1, 2, 16_384), 0);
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
}
