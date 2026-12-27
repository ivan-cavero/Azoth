//! Deadlines: which datagram is due, and how long the driver may sleep.

use everfall_wire::clock_sync;
use everfall_wire::generated::FlowWorldEntryRungPing;

use crate::ladder::{
    HEARTBEAT_PERIOD_MS, HEARTBEAT_TICK_STEP, LadderError, PlannedRecord, PostV3Ladder,
};

use super::RepSession;
use super::exchange::RepError;
use super::reliable::RecordTag;

impl RepSession {
    /// Give the session the post-registration rungs to send after the V3 answer.
    pub fn set_ladder(&mut self, ladder: PostV3Ladder) {
        self.ladder = Some(ladder);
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
            let envelope = self.take_unreliable_envelope();
            let datagram = clock_sync(envelope, clock_ms)?;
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
            let datagram = self.send_reliable(
                payload,
                None,
                RecordTag::wire(FlowWorldEntryRungPing::WIRE_ID),
                clock_ms,
            )?;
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
        if record.rung() == crate::ladder::Rung::TimeSynch {
            self.time_synch_at_ms = Some(clock_ms);
        }
        let (payload, chunk, offset, rung) = (
            record.payload().to_vec(),
            record.chunk(),
            record.offset_ms(),
            record.rung(),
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
        let datagram = self.send_reliable(payload, chunk, RecordTag::rung(rung), clock_ms)?;
        Ok(vec![datagram])
    }

    /// Whether a chunked message has sent some chunks and still has more to send.
    ///
    /// The periodic stream's remaining chunks live in `state_burst`; the plan's
    /// next record is a continuation chunk exactly when its chunk index is above
    /// zero. A reliable single-record datagram between those chunks is what made
    /// the client's `MF_CHUNKS` reassembler concatenate the heartbeat into the
    /// message and read a fragment header 13 bytes off.
    pub(super) fn chunked_message_in_progress(&self) -> bool {
        if !self.state_burst.is_empty() || !self.remote_burst.is_empty() {
            return true;
        }
        self.ladder
            .as_ref()
            .and_then(|ladder| ladder.records().get(self.next_post_v3))
            .and_then(PlannedRecord::chunk)
            .is_some_and(|chunk| chunk.index() > 0)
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
        let silent = self.peer_silent(clock_ms);
        let heartbeat_due = self.next_heartbeat_at_ms.filter(|_| !chunked);
        let resend_due = if chunked {
            None
        } else if silent {
            self.next_silent_probe_due_ms()
        } else {
            self.next_resend_at_ms()
        };
        // The stream starts once the plan drains, so its deadline is stale while
        // plan records are still pending. A paused stream contributes no
        // deadline (otherwise a stale due instant would return Some(0) in a
        // loop); an in-flight burst still contributes `state_burst_at_ms`.
        // While silent no new stream or remote burst starts, so their stale
        // due instants are not deadlines either.
        let stream_due = if self.player_state_paused || self.ladder.is_none() || silent {
            None
        } else {
            self.next_state_at_ms
                .filter(|_| self.next_release_at_ms.is_none())
        };
        let remote_due =
            (!chunked && !silent && self.next_release_at_ms.is_none() && self.ladder.is_some())
                .then(|| self.next_remote_at_ms(clock_ms))
                .flatten();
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
}
