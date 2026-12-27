//! Reliable delivery: framing, ACK bookkeeping and resends.

use everfall_wire::generated::FlowWorldEntryRungRegistration;

use crate::ladder::{Chunk, Rung, build_datagram};

use super::RepSession;
use super::exchange::RepError;
use super::time::time_replies;

/// Which wire record a reliable flight carries, for stall diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RecordTag {
    pub(super) wire_id: u32,
    pub(super) rung: Option<Rung>,
}

impl RecordTag {
    pub(super) const fn rung(rung: Rung) -> Self {
        Self {
            wire_id: rung.wire_id(),
            rung: Some(rung),
        }
    }

    pub(super) const fn wire(wire_id: u32) -> Self {
        Self {
            wire_id,
            rung: None,
        }
    }
}

/// How many recent envelopes one reliable record remembers.
///
/// A resend uses a new envelope and the backoff caps at 1200 ms, so 16 covers
/// an ACK delayed through about 18 s of resends; the bound keeps memory fixed.
pub(super) const REMEMBERED_ENVELOPES: usize = 16;

/// How far behind the counter a non-latest remembered envelope may be.
///
/// 4096 is 1/16 of the 16-bit space: an old non-latest value is dropped before
/// it can wrap round and be reused. A record's latest envelope is always kept.
pub(super) const ENVELOPE_WINDOW: u16 = 4096;

/// One reliable record the client has not acknowledged yet.
#[derive(Debug, Clone)]
pub(super) struct InFlight {
    /// The envelopes it left in, oldest first, capped at [`REMEMBERED_ENVELOPES`].
    envelopes: [u16; REMEMBERED_ENVELOPES],
    envelope_count: u8,
    pub(super) payload: Vec<u8>,
    pub(super) chunk: Option<Chunk>,
    pub(super) message_seq: u16,
    pub(super) reliable_seq: u16,
    pub(super) sent_at_ms: u32,
    pub(super) resends: u32,
    pub(super) tag: RecordTag,
    /// Set once the threshold report for this flight has been emitted.
    pub(super) stall_reported: bool,
}

impl InFlight {
    pub(super) fn new(
        envelope: u16,
        payload: Vec<u8>,
        chunk: Option<Chunk>,
        message_seq: u16,
        reliable_seq: u16,
        sent_at_ms: u32,
        tag: RecordTag,
    ) -> Self {
        Self {
            envelopes: [envelope; REMEMBERED_ENVELOPES],
            envelope_count: 1,
            payload,
            chunk,
            message_seq,
            reliable_seq,
            sent_at_ms,
            resends: 0,
            tag,
            stall_reported: false,
        }
    }

    /// The envelope this record last left in.
    fn latest(&self) -> u16 {
        self.envelopes[usize::from(self.envelope_count) - 1]
    }

    /// Forget every occurrence of `envelope` in this record's history.
    fn forget(&mut self, envelope: u16) {
        let count = usize::from(self.envelope_count);
        let mut keep = 0_usize;
        for index in 0..count {
            let current = self.envelopes[index];
            if current != envelope {
                self.envelopes[keep] = current;
                keep += 1;
            }
        }
        self.envelope_count = keep as u8;
    }

    /// Remember an envelope as the latest, keeping only the most recent bound.
    fn record_envelope(&mut self, envelope: u16) {
        self.forget(envelope);
        let count = usize::from(self.envelope_count);
        if count < REMEMBERED_ENVELOPES {
            self.envelopes[count] = envelope;
            self.envelope_count = self.envelope_count.saturating_add(1);
        } else {
            self.envelopes.copy_within(1.., 0);
            self.envelopes[REMEMBERED_ENVELOPES - 1] = envelope;
        }
    }

    /// Drop non-latest envelopes older than the safe window; keep the latest.
    fn prune_to(&mut self, current: u16) {
        let count = usize::from(self.envelope_count);
        if count <= 1 {
            return;
        }
        let latest_index = count - 1;
        let mut keep = 0_usize;
        for index in 0..count {
            let envelope = self.envelopes[index];
            if index == latest_index || current.wrapping_sub(envelope) <= ENVELOPE_WINDOW {
                self.envelopes[keep] = envelope;
                keep += 1;
            }
        }
        self.envelope_count = keep as u8;
    }

    /// True when an `SM_CT_ACKS` names any remembered envelope of this record.
    pub(super) fn acknowledged_by(&self, acked: &[u16]) -> bool {
        let count = usize::from(self.envelope_count);
        self.envelopes[..count]
            .iter()
            .any(|envelope| acked.contains(envelope))
    }
}

/// A one-shot report when a reliable record has been resent this many times.
///
/// Eight resends take about 8.1 s with the 300, 600, 1200 ms backoff, so this is
/// a stuck record rather than a slow client, while staying silent during normal
/// entries (measured max latency 108 ms, zero resends).
pub const STALL_RESEND_THRESHOLD: u32 = 8;

/// One reliable record that crossed [`STALL_RESEND_THRESHOLD`], reported once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReliableStall {
    /// The wire type id of the stalled record.
    pub wire_id: u32,
    /// The ladder rung when the record is a planned rung, otherwise `None`.
    pub rung: Option<Rung>,
    /// The envelope the stalled resend left in.
    pub envelope: u16,
    /// The Carrier message sequence, unchanged across resends.
    pub message_seq: u16,
    /// The Carrier reliable sequence, unchanged across resends.
    pub reliable_seq: u16,
    /// The chunk position `(index, count)` when the record is chunked.
    pub chunk: Option<(usize, usize)>,
    /// Payload length of this record or chunk.
    pub payload_len: usize,
    /// How many times this record has been resent, threshold included.
    pub resends: u32,
    /// Reliable records still in flight on the session when it crossed.
    pub in_flight: usize,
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

/// How long without any inbound peer datagram before resends slow to one probe.
///
/// The measured frozen clients were silent for 2.46-2.99 s and received 132-264
/// resends with the normal 4-per-call burst. After 500 ms of silence only one
/// reliable record is probed per backoff step; an inbound datagram ends silence
/// at once.
pub const SILENCE_AFTER_MS: u32 = 500;

/// The wait before one in-flight record's next resend: 300 ms doubling to 1200 ms.
fn resend_interval_ms(resends: u32) -> u32 {
    RESEND_AFTER_MS
        .checked_shl(resends)
        .unwrap_or(RESEND_CEILING_MS)
        .min(RESEND_CEILING_MS)
}

impl RepSession {
    /// Frame one reliable record with the next message and reliable sequence, send
    /// it in the next envelope, and keep it until the client acknowledges it.
    pub(super) fn send_reliable(
        &mut self,
        payload: Vec<u8>,
        chunk: Option<Chunk>,
        tag: RecordTag,
        clock_ms: u32,
    ) -> Result<Vec<u8>, RepError> {
        let envelope = self.allocate_envelope(None);
        let flight = InFlight::new(
            envelope,
            payload,
            chunk,
            self.post_v3_message_seq,
            self.post_v3_reliable_seq,
            clock_ms,
            tag,
        );
        let datagram = build_datagram(
            &flight.payload,
            flight.chunk,
            envelope,
            flight.message_seq,
            flight.reliable_seq,
        )?;
        self.post_v3_message_seq = self.post_v3_message_seq.wrapping_add(1);
        self.post_v3_reliable_seq = self.post_v3_reliable_seq.wrapping_add(1);
        self.in_flight.push(flight);
        Ok(datagram)
    }

    /// Pick the next envelope not held as another flight's latest one.
    ///
    /// The counter advances past it, that value is removed from every other
    /// history, and histories are pruned to [`ENVELOPE_WINDOW`] from the new
    /// counter. A conflict can only appear after the 16-bit counter wraps or a
    /// jump, so the loop normally runs once.
    fn allocate_envelope(&mut self, owner: Option<usize>) -> u16 {
        let mut envelope = self.post_v3_envelope_seq;
        let limit = self
            .in_flight
            .len()
            .min(usize::from(u16::MAX))
            .saturating_add(1);
        for _ in 0..limit {
            let taken = self
                .in_flight
                .iter()
                .enumerate()
                .any(|(index, flight)| Some(index) != owner && flight.latest() == envelope);
            if !taken {
                break;
            }
            envelope = envelope.wrapping_add(1);
        }
        self.post_v3_envelope_seq = envelope.wrapping_add(1);
        for (index, flight) in self.in_flight.iter_mut().enumerate() {
            if Some(index) != owner {
                flight.forget(envelope);
            }
        }
        self.prune_envelopes();
        envelope
    }

    /// Drop histories older than the safe window from the current counter.
    fn prune_envelopes(&mut self) {
        let current = self.post_v3_envelope_seq;
        for flight in &mut self.in_flight {
            flight.prune_to(current);
        }
    }

    /// Advance the counter for an unreliable datagram and keep histories exclusive.
    ///
    /// The first keepalive after V3 repeats the V3 answer's envelope by the
    /// reference arithmetic; that registration flight keeps it as its latest.
    pub(super) fn take_unreliable_envelope(&mut self) -> u16 {
        let mut envelope = self.post_v3_envelope_seq;
        let limit = self
            .in_flight
            .len()
            .min(usize::from(u16::MAX))
            .saturating_add(1);
        for _ in 0..limit {
            let taken = self.in_flight.iter().any(|flight| {
                flight.latest() == envelope
                    && flight.tag.wire_id != FlowWorldEntryRungRegistration::WIRE_ID
            });
            if !taken {
                break;
            }
            envelope = envelope.wrapping_add(1);
        }
        self.post_v3_envelope_seq = envelope.wrapping_add(1);
        for flight in &mut self.in_flight {
            let shared_registration = flight.latest() == envelope
                && flight.tag.wire_id == FlowWorldEntryRungRegistration::WIRE_ID;
            if !shared_registration {
                flight.forget(envelope);
            }
        }
        self.prune_envelopes();
        envelope
    }

    /// Set the post-V3 counter on the registration answer and prune old histories.
    pub(super) fn set_post_v3_envelope(&mut self, envelope: u16) {
        self.post_v3_envelope_seq = envelope;
        for flight in &mut self.in_flight {
            flight.forget(envelope);
            if flight.envelope_count == 0 {
                flight.envelope_count = 1;
            }
        }
        self.prune_envelopes();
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
        if self.peer_silent(clock_ms) {
            return self.resend_due_silent(clock_ms);
        }
        if self.silent_probe_at_ms.take().is_some() {
            self.silent_probe_step = 0;
            for flight in &mut self.in_flight {
                // The peer spoke again: every waiting record is due at once.
                flight.sent_at_ms = clock_ms.wrapping_sub(resend_interval_ms(flight.resends));
            }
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
            out.push(self.resend_flight(index, clock_ms)?);
        }
        Ok(out)
    }

    /// True when no inbound datagram has arrived from the peer for the silence limit.
    pub(super) fn peer_silent(&self, clock_ms: u32) -> bool {
        self.last_inbound_at_ms.is_some_and(|at| {
            clock_ms.wrapping_sub(at).cast_signed() >= SILENCE_AFTER_MS.cast_signed()
        })
    }

    /// One probe per backoff step while the peer is silent; nothing is dropped.
    fn resend_due_silent(&mut self, clock_ms: u32) -> Result<Vec<Vec<u8>>, RepError> {
        if self.in_flight.is_empty() {
            return Ok(Vec::new());
        }
        if let Some(at) = self.silent_probe_at_ms
            && clock_ms.wrapping_sub(at).cast_signed() < 0
        {
            return Ok(Vec::new());
        }
        let mut chosen: Option<(usize, u32)> = None;
        for (index, flight) in self.in_flight.iter().enumerate() {
            let age = clock_ms.wrapping_sub(flight.sent_at_ms);
            if age < resend_interval_ms(flight.resends) {
                continue;
            }
            if chosen.is_none_or(|(best_index, best_age)| {
                age > best_age || (age == best_age && index < best_index)
            }) {
                chosen = Some((index, age));
            }
        }
        let Some((index, _)) = chosen else {
            return Ok(Vec::new());
        };
        let datagram = self.resend_flight(index, clock_ms)?;
        let interval = resend_interval_ms(self.silent_probe_step);
        self.silent_probe_step = self.silent_probe_step.saturating_add(1);
        self.silent_probe_at_ms = Some(clock_ms.wrapping_add(interval));
        Ok(vec![datagram])
    }

    /// When the next silent probe can actually leave, or `None` with no flights.
    pub(super) fn next_silent_probe_due_ms(&self) -> Option<u32> {
        if self.in_flight.is_empty() {
            return None;
        }
        let mut next: Option<u32> = None;
        for flight in &self.in_flight {
            let due = flight
                .sent_at_ms
                .wrapping_add(resend_interval_ms(flight.resends));
            let due = match self.silent_probe_at_ms {
                Some(gate) if gate.wrapping_sub(due).cast_signed() > 0 => gate,
                _ => due,
            };
            next = Some(match next {
                None => due,
                Some(current) => {
                    if due.wrapping_sub(current).cast_signed() < 0 {
                        due
                    } else {
                        current
                    }
                }
            });
        }
        next
    }

    /// Resend one in-flight record in a new envelope and update its backoff.
    fn resend_flight(&mut self, index: usize, clock_ms: u32) -> Result<Vec<u8>, RepError> {
        let envelope = self.allocate_envelope(Some(index));
        let current = self.post_v3_envelope_seq;
        let in_flight = self.in_flight.len();
        let (datagram, stall) = {
            let flight = &mut self.in_flight[index];
            flight.record_envelope(envelope);
            flight.prune_to(current);
            flight.sent_at_ms = clock_ms;
            flight.resends = flight.resends.saturating_add(1);
            let crossed = flight.resends >= STALL_RESEND_THRESHOLD && !flight.stall_reported;
            if crossed {
                flight.stall_reported = true;
            }
            let datagram = build_datagram(
                &flight.payload,
                flight.chunk,
                envelope,
                flight.message_seq,
                flight.reliable_seq,
            )?;
            let stall = crossed.then(|| ReliableStall {
                wire_id: flight.tag.wire_id,
                rung: flight.tag.rung,
                envelope,
                message_seq: flight.message_seq,
                reliable_seq: flight.reliable_seq,
                chunk: flight.chunk.map(|chunk| (chunk.index(), chunk.count())),
                payload_len: flight.payload.len(),
                resends: flight.resends,
                in_flight,
            });
            (datagram, stall)
        };
        if let Some(stall) = stall {
            self.stall_reports.push(stall);
        }
        Ok(datagram)
    }

    /// Take the one-shot stall reports produced by resends since the last call.
    pub fn take_stall_reports(&mut self) -> Vec<ReliableStall> {
        std::mem::take(&mut self.stall_reports)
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
    /// Both records leave through `send_reliable`, so they are resent until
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
        for (wire_id, payload) in payloads {
            out.push(self.send_reliable(payload, None, RecordTag::wire(wire_id), clock_ms)?);
        }
        Ok(out)
    }

    /// Send the time replies held back while a chunked message was mid-burst.
    pub(super) fn flush_pending_time_replies(
        &mut self,
        clock_ms: u32,
    ) -> Result<Vec<Vec<u8>>, RepError> {
        let payloads = std::mem::take(&mut self.pending_time_replies);
        let mut out = Vec::with_capacity(payloads.len());
        for (wire_id, payload) in payloads {
            out.push(self.send_reliable(payload, None, RecordTag::wire(wire_id), clock_ms)?);
        }
        Ok(out)
    }

    /// The earliest moment an in-flight record is due for its next resend.
    pub(super) fn next_resend_at_ms(&self) -> Option<u32> {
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
    pub(super) fn keep_envelope_ahead_of(&mut self, inbound: u16) {
        let next = inbound.wrapping_add(1);
        if next.wrapping_sub(self.post_v3_envelope_seq).cast_signed() > 0 {
            self.post_v3_envelope_seq = next;
            self.prune_envelopes();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ladder::Rung;

    #[test]
    fn a_stalled_reliable_record_is_reported_once_at_the_resend_threshold() {
        // A client that never ACKs one wire record must surface its identity and
        // envelope once after about 8 s, not on every resend; normal entries have
        // zero resends, so this stays silent there.
        let mut session = RepSession::new();
        session
            .send_reliable(
                vec![0xAA, 0xBB, 0xCC],
                None,
                RecordTag::rung(Rung::LevelInfo),
                0,
            )
            .expect("the record frames");
        let mut now = 0_u32;
        for _ in 1..STALL_RESEND_THRESHOLD {
            now = now.wrapping_add(1200);
            assert_eq!(session.resend_due(now).expect("resend").len(), 1);
            assert!(
                session.take_stall_reports().is_empty(),
                "no report before the threshold"
            );
        }

        now = now.wrapping_add(1200);
        assert_eq!(session.resend_due(now).expect("threshold resend").len(), 1);
        let reports = session.take_stall_reports();
        assert_eq!(reports.len(), 1, "one report when the threshold is crossed");
        let report = &reports[0];
        assert_eq!(
            report.wire_id, 0x663,
            "the stalled record is LevelInfoChanged"
        );
        assert_eq!(report.rung, Some(Rung::LevelInfo));
        assert_eq!(report.envelope, 8, "the envelope of the threshold resend");
        assert_eq!(report.message_seq, 1);
        assert_eq!(report.reliable_seq, 1);
        assert_eq!(report.chunk, None);
        assert_eq!(report.payload_len, 3);
        assert_eq!(report.resends, STALL_RESEND_THRESHOLD);
        assert_eq!(report.in_flight, 1);

        now = now.wrapping_add(1200);
        assert_eq!(session.resend_due(now).expect("later resend").len(), 1);
        assert!(
            session.take_stall_reports().is_empty(),
            "the report is emitted once, never on every later resend"
        );
    }

    #[test]
    fn every_stuck_record_gets_its_own_one_shot_report() {
        let mut session = RepSession::new();
        session
            .send_reliable(vec![0x01], None, RecordTag::wire(0x15d), 0)
            .expect("first record frames");
        session
            .send_reliable(vec![0x02], None, RecordTag::rung(Rung::LevelInfo), 0)
            .expect("second record frames");
        let mut now = 0_u32;
        let mut total = 0_usize;
        for _ in 0..STALL_RESEND_THRESHOLD {
            now = now.wrapping_add(1200);
            assert_eq!(session.resend_due(now).expect("resend").len(), 2);
            total += session.take_stall_reports().len();
        }
        assert_eq!(total, 2, "each stuck record reports once");
        assert_eq!(session.in_flight(), 2, "nothing is dropped while stuck");
        now = now.wrapping_add(1200);
        assert_eq!(session.resend_due(now).expect("resend").len(), 2);
        assert!(session.take_stall_reports().is_empty());
    }

    use everfall_wire::{Compression, Datagram, Envelope, MessageRecord};

    const TEST_WINDOW: u32 = 4_096;

    fn envelope_of(datagram: &[u8]) -> u16 {
        let (envelope, _) = Envelope::decode(datagram).expect("datagram envelope decodes");
        envelope.sequence()
    }

    /// A client datagram whose `SM_CT_ACKS` acknowledges `first..=last`.
    fn client_acks(client_seq: u16, first: u16, last: u16) -> Vec<u8> {
        let mut payload = vec![0x40];
        payload.extend_from_slice(&last.to_be_bytes());
        payload.extend_from_slice(&first.to_be_bytes());
        payload.push(0x06);
        Datagram::new(
            Envelope::new(client_seq, Compression::Plaintext),
            vec![MessageRecord::new(3, payload)],
        )
        .encode()
        .expect("the client ACK encodes")
    }

    fn deliver_ack(session: &mut RepSession, clock_ms: u32, first: u16, last: u16) {
        session
            .on_app_data_reported(&client_acks(1, first, last), clock_ms)
            .expect("the client ACK is read");
    }

    /// A client datagram that only says the peer is alive (empty `SM_CT_ACKS`).
    fn touch_peer(session: &mut RepSession, clock_ms: u32) {
        let record = MessageRecord::new(3, vec![0x20, 0x06]);
        let datagram = Datagram::new(Envelope::new(0, Compression::Plaintext), vec![record])
            .encode()
            .expect("quiet peer encodes");
        session
            .on_app_data_reported(&datagram, clock_ms)
            .expect("quiet peer is read");
    }

    fn send(session: &mut RepSession, payload: u8, clock_ms: u32) -> u16 {
        let datagram = session
            .send_reliable(vec![payload], None, RecordTag::wire(0x15d), clock_ms)
            .expect("the record frames");
        envelope_of(&datagram)
    }

    fn advance_acked_fills(session: &mut RepSession, count: u32, clock_ms: u32) {
        for _ in 0..count {
            let envelope = send(session, 0x01, clock_ms);
            deliver_ack(session, clock_ms, envelope, envelope);
        }
    }

    #[test]
    fn an_ack_for_the_first_envelope_releases_the_record_after_a_resend() {
        let mut session = RepSession::new();
        let first = send(&mut session, 0xAA, 0);
        let resent = session.resend_due(300).expect("resend");
        assert_eq!(resent.len(), 1, "one record is overdue");
        let resent_envelope = envelope_of(&resent[0]);
        assert_ne!(first, resent_envelope, "the resend uses a new envelope");

        deliver_ack(&mut session, 310, first, first);
        assert_eq!(
            session.in_flight(),
            0,
            "an ACK for the first envelope releases the record after the resend"
        );
    }

    #[test]
    fn an_ack_for_the_first_envelope_releases_after_several_resends() {
        let mut session = RepSession::new();
        let first = send(&mut session, 0xAB, 0);
        for at in [300_u32, 900, 2_100, 3_300, 4_500] {
            let resent = session.resend_due(at).expect("resend");
            assert_eq!(resent.len(), 1, "one record is overdue at {at} ms");
        }
        assert_eq!(session.in_flight(), 1);
        deliver_ack(&mut session, 4_600, first, first);
        assert_eq!(
            session.in_flight(),
            0,
            "the earliest remembered envelope still releases after five resends"
        );
    }

    /// Drive one record with the client acknowledging every datagram after `rtt_ms`.
    fn release_time_with_rtt(rtt_ms: u32, horizon_ms: u32) -> Option<u32> {
        let mut session = RepSession::new();
        let mut client_seq = 1_u16;
        let first = send(&mut session, 0xAA, 0);
        let mut pending_acks = vec![(rtt_ms, first)];
        for now in 0..=horizon_ms {
            let due: Vec<u16> = pending_acks
                .iter()
                .filter(|(at, _)| *at == now)
                .map(|(_, envelope)| *envelope)
                .collect();
            pending_acks.retain(|(at, _)| *at != now);
            for envelope in due {
                session
                    .on_app_data_reported(&client_acks(client_seq, envelope, envelope), now)
                    .expect("the client ACK is read");
                client_seq = client_seq.wrapping_add(1);
            }
            if session.in_flight() == 0 {
                return Some(now);
            }
            for datagram in session.resend_due(now).expect("resend") {
                pending_acks.push((now.wrapping_add(rtt_ms), envelope_of(&datagram)));
            }
        }
        None
    }

    #[test]
    fn every_acknowledged_envelope_releases_a_record_at_high_round_trip_times() {
        for rtt_ms in [400_u32, 700, 1_000, 1_300, 2_000] {
            assert_eq!(
                release_time_with_rtt(rtt_ms, 12_000),
                Some(rtt_ms),
                "RTT {rtt_ms} ms: the first ACK releases the record"
            );
        }
    }

    #[test]
    fn a_reused_envelope_releases_only_the_new_record_and_a_is_still_resent() {
        let mut session = RepSession::new();
        advance_acked_fills(&mut session, 42, 0);
        let a = send(&mut session, 0x0A, 0);
        assert_eq!(a, 42, "A starts at 42");
        let resent = session.resend_due(300).expect("A resend");
        assert_eq!(resent.len(), 1);
        assert_eq!(envelope_of(&resent[0]), 43, "A remembers 42 and 43");

        advance_acked_fills(&mut session, 65_534, 100);
        assert_eq!(session.in_flight(), 1, "A is still waiting");
        let b = send(&mut session, 0x0B, 200);
        assert_eq!(b, 42, "B reuses 42 after the 16-bit wrap");
        assert_eq!(session.in_flight(), 2, "A and B overlap on envelope 42");

        deliver_ack(&mut session, 210, 42, 42);
        assert_eq!(session.in_flight(), 1, "ACK 42 releases only B");

        let resent_a = session.resend_due(900).expect("A is still resent");
        assert_eq!(resent_a.len(), 1, "the surviving record is A");
        assert_eq!(session.in_flight(), 1, "A still waits after its resend");
        deliver_ack(&mut session, 910, 43, 43);
        assert_eq!(session.in_flight(), 0, "A's latest envelope releases it");
    }

    #[test]
    fn remembered_envelopes_release_across_the_16_bit_wrap() {
        let mut session = RepSession::new();
        advance_acked_fills(&mut session, 65_534, 0);
        let a = send(&mut session, 0x0A, 0);
        assert_eq!(a, 0xFFFE);
        let resent = session.resend_due(300).expect("A resend");
        assert_eq!(resent.len(), 1);
        assert_eq!(envelope_of(&resent[0]), 0xFFFF);
        let b = send(&mut session, 0x0B, 400);
        assert_eq!(b, 0x0000, "B wraps to zero");

        deliver_ack(&mut session, 410, 0xFFFE, 0xFFFE);
        assert_eq!(session.in_flight(), 1, "A is released, B remains");
        deliver_ack(&mut session, 411, 0x0000, 0x0000);
        assert_eq!(session.in_flight(), 0);
    }

    #[test]
    fn keep_envelope_ahead_of_jump_prunes_old_history_and_keeps_latest() {
        let mut session = RepSession::new();
        let first = send(&mut session, 0x0A, 0);
        let resent = session.resend_due(300).expect("A resend");
        assert_eq!(resent.len(), 1);
        let latest = envelope_of(&resent[0]);
        session.keep_envelope_ahead_of(0x1000);
        assert_eq!(session.post_v3_envelope_seq, 0x1001);
        let b = send(&mut session, 0x0B, 400);
        assert_eq!(b, 0x1001, "the next send starts after the jump");

        deliver_ack(&mut session, 410, first, first);
        assert_eq!(
            session.in_flight(),
            2,
            "the jump is past the 4096 window, so 0 was pruned from A"
        );
        deliver_ack(&mut session, 411, latest, latest);
        assert_eq!(session.in_flight(), 1, "A's latest is still remembered");
        deliver_ack(&mut session, 412, b, b);
        assert_eq!(session.in_flight(), 0);
    }

    #[test]
    fn resend_due_caps_at_four_and_original_acks_release_all() {
        let mut session = RepSession::new();
        let originals: Vec<u16> = (0..10_u8)
            .map(|value| send(&mut session, value, 0))
            .collect();
        assert_eq!(session.resend_due(300).expect("first pump").len(), 4);
        assert_eq!(session.resend_due(300).expect("second pump").len(), 4);
        assert_eq!(session.resend_due(300).expect("third pump").len(), 2);
        assert_eq!(session.in_flight(), 10);
        deliver_ack(
            &mut session,
            310,
            originals[0],
            *originals.last().expect("ten"),
        );
        assert_eq!(
            session.in_flight(),
            0,
            "every original envelope still releases its record"
        );
    }

    #[test]
    fn latest_envelope_is_kept_past_the_window() {
        let mut session = RepSession::new();
        let a = send(&mut session, 0x0A, 0);
        advance_acked_fills(&mut session, TEST_WINDOW + 10, 100);
        assert_eq!(session.in_flight(), 1, "A keeps its latest envelope");
        deliver_ack(&mut session, 110, a, a);
        assert_eq!(session.in_flight(), 0, "the latest envelope is always kept");
    }

    #[test]
    fn latest_older_than_window_is_resent_before_reuse() {
        let mut session = RepSession::new();
        let a = send(&mut session, 0x0A, 0);
        advance_acked_fills(&mut session, 65_535, 100);
        assert_eq!(session.post_v3_envelope_seq, 0, "the counter is back at 0");
        let resent = session.resend_due(300).expect("A resend before reuse");
        assert_eq!(resent.len(), 1, "A is forced out before reuse");
        assert_eq!(envelope_of(&resent[0]), a, "A's latest envelope is used");
        let b = send(&mut session, 0x0B, 301);
        assert_eq!(b, 1, "B takes the next envelope, not A's latest 0");
        assert_eq!(session.in_flight(), 2);
        deliver_ack(&mut session, 310, a, a);
        assert_eq!(session.in_flight(), 1, "ACK 0 releases A only");
        deliver_ack(&mut session, 311, b, b);
        assert_eq!(session.in_flight(), 0);
    }

    #[test]
    fn keepalive_advances_the_counter_and_keeps_late_ack_history() {
        let mut session = RepSession::new();
        let first = send(&mut session, 0x0A, 0);
        let resent = session.resend_due(300).expect("A resend");
        assert_eq!(resent.len(), 1);
        session.v3_responded = true;
        session.next_keepalive_at_ms = Some(400);
        let ticked = session.tick(400).expect("keepalive tick");
        assert_eq!(ticked.len(), 1);
        let keepalive_envelope = envelope_of(&ticked[0]);
        assert_eq!(
            keepalive_envelope, 2,
            "the unreliable send takes the counter"
        );
        let b = send(&mut session, 0x0B, 401);
        assert_eq!(b, 3, "the next reliable send follows the keepalive");
        deliver_ack(&mut session, 410, first, first);
        assert_eq!(session.in_flight(), 1, "A's late ACK still releases A");
        deliver_ack(&mut session, 411, b, b);
        assert_eq!(session.in_flight(), 0);
    }

    #[test]
    fn lost_acks_converge_when_the_next_envelope_is_acknowledged() {
        let mut session = RepSession::new();
        send(&mut session, 0xAA, 0);
        let resent = session.resend_due(300).expect("resend");
        assert_eq!(resent.len(), 1);
        let envelope = envelope_of(&resent[0]);
        deliver_ack(&mut session, 310, envelope, envelope);
        assert_eq!(
            session.in_flight(),
            0,
            "an ACK for the resent envelope releases the record"
        );
    }

    #[test]
    fn reordered_and_duplicate_acks_release_only_their_own_record() {
        let mut session = RepSession::new();
        let a_envelope = send(&mut session, 0x0A, 0);
        let b_envelope = send(&mut session, 0x0B, 0);
        deliver_ack(&mut session, 10, b_envelope, b_envelope);
        assert_eq!(session.in_flight(), 1, "only B is released");
        deliver_ack(&mut session, 11, b_envelope, b_envelope);
        assert_eq!(session.in_flight(), 1, "A is still in flight");
        deliver_ack(&mut session, 12, a_envelope, a_envelope);
        assert_eq!(session.in_flight(), 0, "A's own ACK releases A");
        let c_envelope = send(&mut session, 0x0C, 20);
        deliver_ack(&mut session, 21, a_envelope, a_envelope);
        deliver_ack(&mut session, 22, b_envelope, b_envelope);
        assert_eq!(
            session.in_flight(),
            1,
            "old duplicate ACKs do not release C"
        );
        deliver_ack(&mut session, 23, c_envelope, c_envelope);
        assert_eq!(session.in_flight(), 0);
    }

    #[test]
    fn a_chunked_message_converges_when_one_lost_chunk_is_resent() {
        let mut session = RepSession::new();
        let chunks = crate::ladder::chunk_state_record(vec![0xA5; 3_000]);
        assert!(chunks.len() >= 3, "the payload splits into chunks");
        let mut envelopes = Vec::with_capacity(chunks.len());
        for (payload, chunk) in chunks {
            let datagram = session
                .send_reliable(payload, chunk, RecordTag::wire(0x08), 0)
                .expect("the chunk frames");
            envelopes.push(envelope_of(&datagram));
        }
        let lost = 1;
        for (index, &envelope) in envelopes.iter().enumerate() {
            if index != lost {
                deliver_ack(&mut session, 100, envelope, envelope);
            }
        }
        assert_eq!(session.in_flight(), 1, "only the lost chunk waits");
        let resent = session.resend_due(300).expect("resend");
        assert_eq!(resent.len(), 1, "only the lost chunk is resent");
        let resent_envelope = envelope_of(&resent[0]);
        deliver_ack(&mut session, 310, resent_envelope, resent_envelope);
        assert_eq!(
            session.in_flight(),
            0,
            "the resent chunk releases the whole message"
        );
    }

    #[test]
    fn active_peer_resends_are_byte_identical_to_the_normal_policy() {
        let mut session = RepSession::new();
        for value in 0..4_u8 {
            send(&mut session, 0x10 + value, 0);
        }
        touch_peer(&mut session, 0);
        let resent = session.resend_due(300).expect("first resend");
        assert_eq!(resent.len(), 4);
        for (index, datagram) in resent.iter().enumerate() {
            let expected = build_datagram(
                &[0x10 + index as u8],
                None,
                4 + index as u16,
                1 + index as u16,
                1 + index as u16,
            )
            .expect("expected frames");
            assert_eq!(datagram, &expected, "resend {index} bytes unchanged");
        }
        touch_peer(&mut session, 700);
        let second = session.resend_due(900).expect("second resend");
        assert_eq!(second.len(), 4);
        for (index, datagram) in second.iter().enumerate() {
            let expected = build_datagram(
                &[0x10 + index as u8],
                None,
                8 + index as u16,
                1 + index as u16,
                1 + index as u16,
            )
            .expect("expected frames");
            assert_eq!(datagram, &expected, "second resend {index} bytes unchanged");
        }
    }

    #[test]
    fn silence_resends_one_probe_per_backoff_step_and_resumes_at_once() {
        let mut session = RepSession::new();
        for value in 0..10_u8 {
            send(&mut session, value, 0);
        }
        touch_peer(&mut session, 0);
        assert_eq!(session.resend_due(300).expect("normal burst").len(), 4);
        assert_eq!(session.resend_due(300).expect("normal burst").len(), 4);
        // 500 ms without an inbound datagram: one probe per 300/600/1200 ms step.
        assert_eq!(session.resend_due(500).expect("probe 1").len(), 1);
        assert!(session.resend_due(799).expect("gate").is_empty());
        assert_eq!(session.resend_due(800).expect("probe 2").len(), 1);
        assert!(session.resend_due(1_399).expect("gate").is_empty());
        assert_eq!(session.resend_due(1_400).expect("probe 3").len(), 1);
        assert!(session.resend_due(2_599).expect("gate").is_empty());
        assert_eq!(session.in_flight(), 10, "no reliable record dropped");
        touch_peer(&mut session, 2_600);
        assert_eq!(
            session.resend_due(2_600).expect("wake").len(),
            4,
            "the wake resumes normal 4-per-call delivery at once"
        );
        assert_eq!(session.resend_due(2_600).expect("wake").len(), 4);
        assert_eq!(session.resend_due(2_600).expect("wake").len(), 2);
    }

    #[test]
    fn silent_probes_use_new_envelopes_and_keep_every_record() {
        let mut session = RepSession::new();
        let first: Vec<u16> = (0..3_u8)
            .map(|value| send(&mut session, value, 0))
            .collect();
        touch_peer(&mut session, 0);
        let mut probes = 0_usize;
        let mut seen = std::collections::HashSet::new();
        for now in 500..12_000_u32 {
            for datagram in session.resend_due(now).expect("probe") {
                probes += 1;
                assert!(
                    seen.insert(envelope_of(&datagram)),
                    "a probe uses a fresh envelope"
                );
            }
        }
        assert!(probes >= 2, "a silent peer gets probes");
        assert_eq!(session.in_flight(), 3, "all records stay in flight");
        deliver_ack(&mut session, 12_000, first[0], first[2]);
        assert_eq!(
            session.in_flight(),
            0,
            "the original ACK still releases all"
        );
    }

    #[test]
    fn silent_probe_picks_oldest_by_wrapping_age() {
        let mut session = RepSession::new();
        touch_peer(&mut session, u32::MAX - 200);
        send(&mut session, 0x0A, u32::MAX - 100);
        send(&mut session, 0x0B, 0);
        let probe = session.resend_due(400).expect("probe");
        assert_eq!(probe.len(), 1, "one silent probe");
        let decoded = Datagram::decode(&probe[0]).expect("plaintext datagram");
        assert_eq!(
            decoded.records()[0].reliable_sequence(),
            1,
            "the record sent before the u32 wrap is the oldest"
        );
    }

    #[test]
    fn silent_wait_is_the_next_probe_not_zero() {
        let mut session = RepSession::new();
        send(&mut session, 0x0A, 0);
        send(&mut session, 0x0B, 0);
        touch_peer(&mut session, 0);
        assert_eq!(session.resend_due(500).expect("probe").len(), 1);
        assert_eq!(
            session.ladder_wait_ms(500),
            Some(300),
            "the loop sleeps to the 800 ms probe gate"
        );
        assert_eq!(session.resend_due(800).expect("probe").len(), 1);
        assert_eq!(
            session.ladder_wait_ms(800),
            Some(600),
            "the next wait is the doubled 600 ms probe gate"
        );
    }
}
