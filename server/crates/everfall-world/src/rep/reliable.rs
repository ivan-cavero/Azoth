//! Reliable delivery: framing, ACK bookkeeping and resends.

use crate::ladder::{Chunk, build_datagram};

use super::RepSession;
use super::exchange::RepError;
use super::time::time_replies;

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
        for payload in payloads {
            out.push(self.send_reliable(payload, None, clock_ms)?);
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
        for payload in payloads {
            out.push(self.send_reliable(payload, None, clock_ms)?);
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
