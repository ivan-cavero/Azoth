//! Reliable delivery: framing, ACK bookkeeping and resends.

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

/// One reliable record the client has not acknowledged yet.
#[derive(Debug, Clone)]
pub(super) struct InFlight {
    /// The envelope it last left in; an `SM_CT_ACKS` naming it settles it.
    pub(super) envelope: u16,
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
        let flight = InFlight {
            envelope: self.post_v3_envelope_seq,
            payload,
            chunk,
            message_seq: self.post_v3_message_seq,
            reliable_seq: self.post_v3_reliable_seq,
            sent_at_ms: clock_ms,
            resends: 0,
            tag,
            stall_reported: false,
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
        let in_flight = self.in_flight.len();
        for index in due {
            let envelope = self.post_v3_envelope_seq;
            self.post_v3_envelope_seq = self.post_v3_envelope_seq.wrapping_add(1);
            let (datagram, stall) = {
                let flight = &mut self.in_flight[index];
                flight.envelope = envelope;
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
            out.push(datagram);
            if let Some(stall) = stall {
                self.stall_reports.push(stall);
            }
        }
        Ok(out)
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
}
