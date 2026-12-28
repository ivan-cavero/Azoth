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

mod exchange;
mod journal;
mod pacing;
mod registration;
mod reliable;
mod report;
mod stream;
#[cfg(test)]
mod test_support;
mod time;

use std::collections::BTreeMap;
use std::fmt;

use everfall_wire::Envelope;

use everfall_wire::generated::FlowWorldEntryRungRegistration;

use crate::ladder::{Chunk, LadderError, PostV3Ladder, StateChunk};
use crate::remote::RemoteActorChange;

use self::exchange::process;
use self::journal::Journal;
use self::reliable::{InFlight, RecordTag};
use self::stream::{SentRemote, state_stream_start_ms};

pub use everfall_wire::REGISTRATION_REQUEST_WIRE_ID;

pub use self::exchange::{
    CONNECT_REPLY_COOLDOWN_MS, ConnectReply, MAX_CONNECT_REPLIES_BEFORE_V3, RepError, RepRequest,
    ack_window_first, handle_app_data, handle_app_data_reported,
};
pub use self::registration::SERVER_VERSION;
pub use self::reliable::{
    RESEND_AFTER_MS, RESEND_CEILING_MS, RESENDS_PER_CALL, ReliableStall, SILENCE_AFTER_MS,
    STALL_RESEND_THRESHOLD,
};
pub use self::report::{
    InputObservation, RECORD_HEAD_BYTES, ReceivedRecord, ReceivedVerdict, RepAnswer, RepParseError,
};
pub use self::stream::REMOTE_ACTOR_LIMIT;

/// One queued stream chunk with the wire record it belongs to, for stall diagnostics.
#[derive(Debug, Clone)]
struct QueuedChunk {
    payload: Vec<u8>,
    chunk: Option<Chunk>,
    tag: RecordTag,
}

impl QueuedChunk {
    fn from_state_chunk((payload, chunk): StateChunk, tag: RecordTag) -> Self {
        Self {
            payload,
            chunk,
            tag,
        }
    }
}

/// Per-connection REP state, so a caller can drive datagrams one at a time.
///
/// It holds the two facts the answers gate on (whether the flight and the
/// registration response have gone out), the sliding ACK window, and -- when a
/// caller arms one -- the post-registration [`PostV3Ladder`], which [`Self::tick`]
/// releases on the connection's own clock together with its repeating heartbeat.
pub struct RepSession {
    journal: Option<Journal>,
    handshake_done: bool,
    v3_responded: bool,
    /// The character the client registered with, once the registration was answered.
    character_id: Option<[u8; 16]>,
    /// The session UUID from the V3 `client_signature`, once answered.
    session_uuid: Option<[u8; 16]>,
    /// The world UUID from the V3 `world_id`, when it is a UUID.
    world_id: Option<[u8; 16]>,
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
    /// Connect replies sent before the V3 answer, against the pre-registration bound.
    pre_v3_connect_replies: u32,
    in_flight: Vec<InFlight>,
    /// Time of the last inbound decrypted datagram from this peer.
    last_inbound_at_ms: Option<u32>,
    /// The next silent probe is due at this instant, once a probe has run.
    silent_probe_at_ms: Option<u32>,
    /// The silent probe's backoff step, so probes slow down while silent.
    silent_probe_step: u32,
    /// One-shot reports of reliable records that crossed the stall threshold.
    stall_reports: Vec<ReliableStall>,
    /// Time-reply payloads held until the current chunked burst ends.
    pending_time_replies: Vec<(u32, Vec<u8>)>,
    /// The client's `TimeComponent` client facet local id, once its `0x1098` named it.
    time_facet: Option<u64>,
    /// When the next local-player state send is due, once the plan has drained.
    next_state_at_ms: Option<u32>,
    /// The chunks of one local-player state send that are still waiting for
    /// their 4 ms gap.
    state_burst: Vec<QueuedChunk>,
    /// The chunks of one remote-actor state send waiting for their gap.
    remote_burst: Vec<QueuedChunk>,
    /// Remote-actor presence changes not sent yet, coalesced per actor.
    pending_remote: Vec<RemoteActorChange>,
    /// Remote actors registered with the client via `ClientAddEntryMsg`, and the
    /// last state each one was sent.
    registered_remote: BTreeMap<[u8; 16], SentRemote>,
    /// When `TimeSynchMsg` left, which started the client's world clock.
    time_synch_at_ms: Option<u32>,
    /// When the next chunk of the active burst leaves.
    state_burst_at_ms: Option<u32>,
    /// Whether starting new periodic local-player state bursts is paused.
    /// A burst already in `state_burst` still finishes so its chunks are never
    /// cut mid-message.
    player_state_paused: bool,
    /// How many more periodic state bursts must also carry the owner's
    /// paperdoll and backpack, after an equip or unequip request this session
    /// decided. The resend is unreliable like the rest of the state stream, so
    /// it repeats a few times rather than once.
    pending_inventory_resends: u8,
    /// Remote actor poses whose action ids were unknown/invalid and fell back
    /// to neutral.
    invalid_action_poses: u64,
}

impl fmt::Debug for RepSession {
    /// Summary; the session UUID is redacted so debug output never carries it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RepSession")
            .field("handshake_done", &self.handshake_done)
            .field("v3_responded", &self.v3_responded)
            .field("character_id", &self.character_id)
            .field("session_uuid", &self.session_uuid.map(|_| "<redacted>"))
            .field("world_id", &self.world_id)
            .field("inbound_count", &self.inbound_count)
            .finish_non_exhaustive()
    }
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

    /// A session that has answered nothing yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            journal: None,
            handshake_done: false,
            v3_responded: false,
            character_id: None,
            session_uuid: None,
            world_id: None,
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
            pre_v3_connect_replies: 0,
            in_flight: Vec::new(),
            last_inbound_at_ms: None,
            silent_probe_at_ms: None,
            silent_probe_step: 0,
            stall_reports: Vec::new(),
            pending_time_replies: Vec::new(),
            time_facet: None,
            next_state_at_ms: None,
            state_burst: Vec::new(),
            remote_burst: Vec::new(),
            pending_remote: Vec::new(),
            registered_remote: BTreeMap::new(),
            time_synch_at_ms: None,
            state_burst_at_ms: None,
            player_state_paused: false,
            pending_inventory_resends: 0,
            invalid_action_poses: 0,
        }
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

    /// The character UUID the client registered with, in RFC byte order.
    #[must_use]
    pub const fn character_id(&self) -> Option<[u8; 16]> {
        self.character_id
    }

    /// The session UUID from the V3 `client_signature`, in RFC byte order.
    #[must_use]
    pub const fn session_uuid(&self) -> Option<[u8; 16]> {
        self.session_uuid
    }

    /// The world UUID from the V3 `world_id`, when it is a UUID.
    #[must_use]
    pub const fn world_id(&self) -> Option<[u8; 16]> {
        self.world_id
    }

    /// Time of the last inbound decrypted datagram from this peer, on the
    /// session clock (`clock_ms`).
    #[must_use]
    pub const fn last_inbound_at_ms(&self) -> Option<u32> {
        self.last_inbound_at_ms
    }

    /// How many remote actor poses fell back to neutral on an invalid action id.
    #[must_use]
    pub const fn invalid_action_poses(&self) -> u64 {
        self.invalid_action_poses
    }

    /// The `level_context_key` this session's `0x663` ladder carries, once armed.
    #[must_use]
    pub fn level_context_key(&self) -> Option<u64> {
        self.ladder.as_ref().map(PostV3Ladder::level_context_key)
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
    #[expect(
        clippy::too_many_lines,
        reason = "one place keeps the V3 identity fields and the registration answer together"
    )]
    pub fn on_app_data_reported(
        &mut self,
        datagram: &[u8],
        clock_ms: u32,
    ) -> Result<RepAnswer, RepError> {
        self.last_inbound_at_ms = Some(clock_ms);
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
        let connect_due = self
            .next_connect_reply_ms
            .is_none_or(|due| clock_ms.wrapping_sub(due).cast_signed() >= 0);
        let connect_reply = if !self.v3_responded {
            if self.pre_v3_connect_replies < MAX_CONNECT_REPLIES_BEFORE_V3 || connect_due {
                ConnectReply::Allowed
            } else {
                ConnectReply::Bound
            }
        } else if connect_due {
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
            self.character_id = Some(character_id);
            self.session_uuid = outcome.session_uuid;
            self.world_id = outcome.world_id;
            if let Some(ladder) = self.ladder.as_mut() {
                let journal_actor = self.journal.as_ref().map(|journal| journal.guid);
                let actor_guid = journal_actor.unwrap_or_else(|| ladder.actor_guid());
                ladder.seal_spawn_identity(character_id, actor_guid)?;
                if let Some(journal) = self.journal.as_mut() {
                    journal.inventory = ladder.live_inventory(character_id)?;
                }
            }
        }
        self.in_flight
            .retain(|flight| !flight.acknowledged_by(&outcome.acked));
        if outcome.answered_v3 {
            self.set_post_v3_envelope(sequence.wrapping_add(1));
        }
        if let Some(payload) = outcome.registration_record.clone() {
            self.in_flight.push(InFlight::new(
                sequence.wrapping_add(1),
                payload,
                None,
                0,
                0,
                clock_ms,
                RecordTag::wire(FlowWorldEntryRungRegistration::WIRE_ID),
            ));
        }
        if let Some(facet) = outcome.time_facet {
            self.time_facet = Some(facet);
        }
        if outcome.had_connect_request {
            self.handshake_done = true;
            self.connect_replies = self.connect_replies.saturating_add(1);
            if !self.v3_responded {
                self.pre_v3_connect_replies = self.pre_v3_connect_replies.saturating_add(1);
            }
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
        // A decoded equip/unequip request -- accepted or refused -- gets the
        // owner's authoritative paperdoll and backpack resent with the next few
        // state bursts: an acceptance shows the change, and a refusal confirms
        // nothing moved.
        if outcome.inventory.iter().any(Result::is_ok) {
            self.pending_inventory_resends = 3;
        }
        Ok(outcome.into_answer())
    }
}

impl Default for RepSession {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod debug_tests {
    use super::RepSession;

    #[test]
    fn session_debug_redacts_session_uuid() {
        let mut session = RepSession::new();
        session.session_uuid = Some([0x14; 16]);
        let shown = format!("{session:?}");
        assert!(shown.contains("RepSession"));
        assert!(shown.contains("<redacted>"));
        assert!(!shown.contains("14141414"));
    }
}
