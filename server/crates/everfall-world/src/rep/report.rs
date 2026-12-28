//! What one datagram contained, as the operator log reports it.

use core::fmt;

use everfall_wire::{
    CarrierError, InputError, InputFrame, Lz4Error, MessageRecord, WireError, is_connect_request,
    parse_action_list_input,
};

use crate::inventory::InventoryRecord;
use crate::{DecisionRecord, DispatchError};

use super::exchange::{ConnectReply, needs_acknowledgement};
use super::registration::is_registration_request;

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
    /// The client asked for a connection again inside its own post-registration cooldown.
    ConnectRequestCooldown,
    /// The pre-registration burst was used and the fallback cooldown is active.
    ConnectRequestBound,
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
            Self::ConnectRequestBound => {
                "ignored: pre-registration connect reply fallback cooldown"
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
        /// Newest height, on the same point as `x` and `y`: the camera.
        height: f32,
        /// Number of measured movement buffer samples (1 idle anchor, up to 5 moving).
        samples: usize,
        /// What the client did in its last steps, newest first, or why it cannot be read.
        frames: Result<Vec<InputFrame>, WireError>,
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
    /// Local equip/unequip outcomes, independent of Carrier acknowledgements.
    pub inventory: Vec<Result<InventoryRecord, DispatchError>>,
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
    pub(super) fn unparsed(error: RepParseError) -> Self {
        Self {
            replies: Vec::new(),
            journal: Vec::new(),
            inventory: Vec::new(),
            records: Vec::new(),
            envelope_sequence: None,
            compressed: false,
            parse_error: Some(error),
            time_facet: None,
            character_id: None,
        }
    }
}

/// The decisions one datagram's record report is derived from.
#[derive(Debug, Clone, Copy)]
pub(super) struct Answered {
    /// Index of the record answered with the acceptance flight, when there is one.
    pub(super) connect_request: Option<usize>,
    /// The `0x3` response answered the registration request in this datagram.
    pub(super) registration: bool,
    /// The registration request in this datagram did not decode.
    pub(super) registration_undecoded: bool,
    /// `SM_CT_ACKS` acknowledged this datagram.
    pub(super) acked: bool,
    /// Whether a connect request in this datagram was allowed an answer.
    pub(super) connect_reply: ConnectReply,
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
            return match self.connect_reply {
                ConnectReply::Allowed => ReceivedVerdict::ConnectRequestAfterFirst,
                ConnectReply::Cooldown => ReceivedVerdict::ConnectRequestCooldown,
                ConnectReply::Bound => ReceivedVerdict::ConnectRequestBound,
            };
        }
        ReceivedVerdict::NoAnswerNeeded
    }
}

/// Report every record the client sent, with the verdict it got.
pub(super) fn report_records(
    records: &[MessageRecord],
    answered: &Answered,
) -> Vec<ReceivedRecord> {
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
                    height: movement.height,
                    samples: movement.buffer.len(),
                    frames: input.frames,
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
