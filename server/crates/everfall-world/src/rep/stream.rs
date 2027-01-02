//! The periodic local-player state stream and remote-actor presence.

use crate::animation::{Playing, Pose};
use crate::ladder::{CHUNK_GAP_MS, PostV3Ladder, Rung, STATE_STREAM_PERIOD_MS, chunk_state_record};
use crate::remote::{
    CLIENT_REMOVE_ENTRY_WIRE_ID, LayerProgress, RemoteActorChange, RemoteActorUpdate, RemotePlayer,
    client_add_entry_record, client_remove_entry_record,
};

use std::ops::RangeInclusive;
use std::sync::Arc;
use std::time::Duration;

use everfall_sim::PlanarPoint;
use everfall_wire::generated::MsgClientAddEntry;

use super::exchange::RepError;
use super::reliable::RecordTag;
use super::{QueuedChunk, RepSession};

/// How often an observer gets the state of a remote actor that does not move.
///
/// The client draws remote actors 350 ms in the past, between two states. A
/// shorter period keeps a newer state than that ready.
pub(super) const REMOTE_REFRESH_MS: u32 = 250;

/// How old a refreshed state says it is. A player's next input stands for a moment a
/// little before now, and the client needs its states in order.
const REFRESH_AGE_MS: u32 = 100;

/// How long one ALC state lasts for the client that owns the body: it makes 20 per second.
const OWNER_STATE_MS: u32 = 50;

/// The client slots remote actors get, the lowest free one first. 90 is the one of the
/// captured remote player; above 127 the id would need a second byte.
///
/// Limit for more than 39 players in one place: an observer sees at most 38 others
/// (39 including itself); the rest wait for a free slot, in actor-GUID order with no
/// distance priority. Two-byte record ids for larger crowds are not implemented.
pub const REMOTE_ACTOR_LIMIT: usize = 38;
const REMOTE_INTEREST_IDS: RangeInclusive<u16> = 90..=127;

/// The last state of one remote actor this observer was sent.
#[derive(Debug, Clone)]
pub(super) struct SentRemote {
    interest_id: u16,
    player: Arc<RemotePlayer>,
    position: PlanarPoint,
    height: f32,
    pose: Pose,
    /// Which of the states sent began the script state of each layer of `pose`.
    state_began: [u16; 3],
    updates: u16,
    /// When the state was sent, and the time it was given.
    at_ms: u32,
    state_ms: u32,
}

/// When the state stream's first bundle is due, counted from the V3 answer.
///
/// The plan's last record is the state rung, so the stream waits for it and one
/// message interval before repeating it: sending the same bundle twice in a row
/// would be two copies the client must apply in order for no gain.
pub(super) fn state_stream_start_ms(ladder: &PostV3Ladder) -> u32 {
    ladder.records().last().map_or(0, |record| {
        record
            .offset_ms()
            .saturating_add(crate::ladder::MESSAGE_INTERVAL_MS)
    })
}

/// How many states the owner's client made since `since_ms`, as state numbers wrap.
fn states_since(since_ms: u32, clock_ms: u32) -> u16 {
    let states = clock_ms.wrapping_sub(since_ms) / OWNER_STATE_MS;
    (states % (u32::from(u16::MAX) + 1)) as u16
}

/// Seconds from `since_ms` to `at_ms`; an animation that begins later has not played.
fn seconds_since(since_ms: u32, at_ms: u32) -> f32 {
    let elapsed = at_ms.wrapping_sub(since_ms).cast_signed().max(0);
    Duration::from_millis(elapsed.unsigned_abs().into()).as_secs_f32()
}

/// The third layer as sent: an empty playing when the player does not aim.
fn aim_layer(pose: &Pose) -> Playing {
    pose.aim.unwrap_or(Playing {
        state: 0,
        state_since_ms: 0,
        sequence: None,
        sequence_since_ms: 0,
    })
}

impl SentRemote {
    fn layers(&self) -> [Playing; 3] {
        [
            self.pose.full_body,
            self.pose.upper_body,
            aim_layer(&self.pose),
        ]
    }
}

impl RepSession {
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

    /// Queue again every remote actor whose last state is `REMOTE_REFRESH_MS` old.
    fn queue_remote_refreshes(&mut self, clock_ms: u32) {
        let due: Vec<_> = self
            .registered_remote
            .iter()
            .filter(|(actor, sent)| {
                clock_ms.wrapping_sub(sent.at_ms) >= REMOTE_REFRESH_MS
                    && !self
                        .pending_remote
                        .iter()
                        .any(|queued| queued.actor() == **actor)
            })
            .map(|(&actor, sent)| RemoteActorChange::Present {
                actor,
                player: Arc::clone(&sent.player),
                position: sent.position,
                height: sent.height,
                pose: sent.pose,
                at_ms: clock_ms.wrapping_sub(REFRESH_AGE_MS),
            })
            .collect();
        self.pending_remote.extend(due);
    }

    /// When the next remote-actor send is due.
    pub(super) fn next_remote_at_ms(&self, clock_ms: u32) -> Option<u32> {
        if !self.pending_remote.is_empty() {
            return Some(clock_ms);
        }
        self.registered_remote
            .values()
            .map(|sent| sent.at_ms.wrapping_add(REMOTE_REFRESH_MS))
            .min_by_key(|due| due.wrapping_sub(clock_ms).cast_signed())
    }

    /// The client's world clock now, in microseconds, once `TimeSynchMsg` started it.
    fn client_world_time_us(&self, clock_ms: u32) -> Option<u64> {
        let elapsed_ms = clock_ms.wrapping_sub(self.time_synch_at_ms?);
        Some(self.ladder.as_ref()?.world_time_ns() / 1000 + u64::from(elapsed_ms) * 1000)
    }

    /// Number of unsent remote-actor presence changes for this observer.
    #[must_use]
    pub fn pending_remote_len(&self) -> usize {
        self.pending_remote.len()
    }

    /// Remote actors this observer's client has been given a record id for.
    pub fn shown_remote_actors(&self) -> impl Iterator<Item = [u8; 16]> + '_ {
        self.registered_remote.keys().copied()
    }

    /// Pause or resume the periodic local-player state stream (record 1).
    ///
    /// Pausing prevents a NEW burst from starting in `pump_state_stream`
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

    /// The lowest client slot no remote actor of this observer has.
    fn free_interest_id(&self) -> Option<u16> {
        REMOTE_INTEREST_IDS.into_iter().find(|id| {
            self.registered_remote
                .values()
                .all(|sent| sent.interest_id != *id)
        })
    }

    /// The chunks that make this observer's client stop drawing one remote actor.
    ///
    /// `ClientRemoveEntryMsg` alone leaves the body and the name on screen. The stop
    /// goes with the owner's unchanged gear, which the client ignores: the periodic
    /// state would move the player back, and it is paused while the player walks.
    fn stop_drawing_chunks(&mut self, interest_id: u16) -> Result<Vec<QueuedChunk>, RepError> {
        let (Some(ladder), Some(journal)) = (self.ladder.as_mut(), &self.journal) else {
            return Ok(Vec::new());
        };
        let chunks = ladder.inventory_change_chunks(
            &journal.inventory.paperdoll(),
            &journal.inventory.backpack_items(),
            journal.inventory.change(),
            vec![interest_id],
        )?;
        Ok(chunks
            .into_iter()
            .map(|chunk| QueuedChunk::from_state_chunk(chunk, RecordTag::rung(Rung::State)))
            .collect())
    }

    /// The chunks that take one remote actor away from this observer.
    ///
    /// An actor never given a record id was never shown, so it needs no stop and
    /// no 0xa8 remove entry.
    fn removal_chunks(&mut self, actor: [u8; 16]) -> Result<Vec<QueuedChunk>, RepError> {
        let Some(sent) = self.registered_remote.remove(&actor) else {
            return Ok(Vec::new());
        };
        let mut chunks = self.stop_drawing_chunks(sent.interest_id)?;
        chunks.extend(
            chunk_state_record(client_remove_entry_record(actor)?)
                .into_iter()
                .map(|chunk| {
                    QueuedChunk::from_state_chunk(
                        chunk,
                        RecordTag::wire(CLIENT_REMOVE_ENTRY_WIRE_ID),
                    )
                }),
        );
        Ok(chunks)
    }

    /// The chunks that tell this observer about `change`.
    fn remote_chunks(
        &mut self,
        change: RemoteActorChange,
        clock_ms: u32,
        world_time_us: u64,
    ) -> Result<Vec<QueuedChunk>, RepError> {
        let (actor, player, position, height, pose, at_ms) = match change {
            RemoteActorChange::Absent { actor } => {
                return self.removal_chunks(actor);
            }
            RemoteActorChange::Present {
                actor,
                player,
                position,
                height,
                pose,
                at_ms,
            } => {
                let (pose, invalid) = pose.checked_action();
                if invalid {
                    self.invalid_action_poses = self.invalid_action_poses.saturating_add(1);
                }
                (actor, player, position, height, pose, at_ms)
            }
        };
        let sent = self.registered_remote.get(&actor);
        let Some(interest_id) = sent
            .map(|sent| sent.interest_id)
            .or_else(|| self.free_interest_id())
        else {
            return Ok(Vec::new());
        };
        let Some(ladder) = self.ladder.as_mut() else {
            return Ok(Vec::new());
        };
        let index = sent.map_or(0, |sent| sent.updates);
        // Two states never share a time, whatever the times of the player's inputs were.
        let state_ms = match sent {
            Some(sent) if at_ms.wrapping_sub(sent.state_ms).cast_signed() <= 0 => {
                sent.state_ms.wrapping_add(1)
            }
            _ => at_ms,
        };
        // The client's steps may arrive a little ahead of their time.
        let since_ms = clock_ms.wrapping_sub(state_ms).cast_signed().max(0);
        let age_us = u64::from(since_ms.unsigned_abs()) * 1000;
        let state_began = |layer: usize, playing: Playing| match sent {
            Some(sent) if sent.layers()[layer].state_since_ms == playing.state_since_ms => {
                sent.state_began[layer]
            }
            Some(_) => index,
            None => index.wrapping_sub(states_since(playing.state_since_ms, state_ms)),
        };
        let playing = [pose.full_body, pose.upper_body, aim_layer(&pose)];
        let state_began = [
            state_began(0, playing[0]),
            state_began(1, playing[1]),
            state_began(2, playing[2]),
        ];
        let progress = |layer: usize| LayerProgress {
            state_began_index: state_began[layer],
            seconds: seconds_since(playing[layer].sequence_since_ms, state_ms),
        };
        let mut chunks = Vec::new();
        if sent.is_none() {
            chunks.extend(
                chunk_state_record(client_add_entry_record(actor)?)
                    .into_iter()
                    .map(|chunk| {
                        QueuedChunk::from_state_chunk(
                            chunk,
                            RecordTag::wire(MsgClientAddEntry::WIRE_ID),
                        )
                    }),
            );
        }
        chunks.extend(
            ladder
                .remote_actor_chunks(&RemoteActorUpdate {
                    actor,
                    interest_id,
                    player: Arc::clone(&player),
                    position,
                    height,
                    pose,
                    index,
                    layers: [progress(0), progress(1), progress(2)],
                    world_time_us: world_time_us.saturating_sub(age_us),
                })?
                .into_iter()
                .map(|chunk| QueuedChunk::from_state_chunk(chunk, RecordTag::rung(Rung::State))),
        );
        self.registered_remote.insert(
            actor,
            SentRemote {
                interest_id,
                player,
                position,
                height,
                pose,
                state_began,
                updates: index.wrapping_add(1),
                at_ms: clock_ms,
                state_ms,
            },
        );
        Ok(chunks)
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
    #[expect(
        clippy::too_many_lines,
        reason = "one stream pump keeps local bursts, waiting remote slots and chunk pacing together"
    )]
    pub(super) fn pump_state_stream(&mut self, clock_ms: u32) -> Result<Vec<Vec<u8>>, RepError> {
        if let Some(due) = self.state_burst_at_ms
            && clock_ms.wrapping_sub(due).cast_signed() < 0
        {
            return Ok(Vec::new());
        }
        if self.state_burst.is_empty() && self.remote_burst.is_empty() {
            if self.peer_silent(clock_ms) {
                // worldd closes a peer after 10 s without inbound datagrams
                // (everfall-net::server::SILENCE_LIMIT, proved by worldd test
                // a_silent_udp_peer_is_closed_by_worldd_after_ten_seconds), so
                // this pause cannot approach the client's 30 s activity timer.
                return Ok(Vec::new());
            }
            self.queue_remote_refreshes(clock_ms);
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
                self.state_burst = ladder
                    .state_stream_chunks()?
                    .into_iter()
                    .map(|chunk| QueuedChunk::from_state_chunk(chunk, RecordTag::rung(Rung::State)))
                    .collect();
                if self.pending_inventory_resends > 0
                    && let Some(journal) = &self.journal
                {
                    let worn = journal.inventory.paperdoll();
                    let backpack = journal.inventory.backpack_items();
                    let change = journal.inventory.change();
                    self.state_burst.extend(
                        ladder
                            .inventory_change_chunks(&worn, &backpack, change, Vec::new())?
                            .into_iter()
                            .map(|chunk| {
                                QueuedChunk::from_state_chunk(chunk, RecordTag::rung(Rung::State))
                            }),
                    );
                    self.pending_inventory_resends -= 1;
                }
                self.next_state_at_ms = Some(clock_ms.wrapping_add(STATE_STREAM_PERIOD_MS));
            } else if !self.pending_remote.is_empty() {
                let Some(world_time_us) = self.client_world_time_us(clock_ms) else {
                    return Ok(Vec::new());
                };
                // Absent changes and updates of registered actors process even while
                // all slots are full; a new Present waits until a slot is free.
                while let Some(position) =
                    self.pending_remote.iter().position(|change| match change {
                        RemoteActorChange::Absent { .. } => true,
                        RemoteActorChange::Present { actor, .. } => {
                            self.registered_remote.contains_key(actor)
                                || self.free_interest_id().is_some()
                        }
                    })
                {
                    let change = self.pending_remote.remove(position);
                    let chunks = self.remote_chunks(change, clock_ms, world_time_us)?;
                    if !chunks.is_empty() {
                        self.remote_burst = chunks;
                        break;
                    }
                }
                if self.remote_burst.is_empty() {
                    self.state_burst_at_ms = None;
                    return Ok(Vec::new());
                }
            } else {
                return Ok(Vec::new());
            }
        }
        let QueuedChunk {
            payload,
            chunk,
            tag,
        } = if self.state_burst.is_empty() {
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
        let datagram = self.send_reliable(payload, chunk, tag, clock_ms)?;
        Ok(vec![datagram])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::Look;

    fn present(actor: [u8; 16], position: PlanarPoint) -> RemoteActorChange {
        RemoteActorChange::Present {
            actor,
            player: Arc::new(RemotePlayer {
                character_id: [0x11; 16],
                name: "Someone".to_owned(),
                outfit: None,
                slice_guid: None,
                vitals: None,
            }),
            position,
            height: 87.5,
            pose: Pose::standing(
                Look {
                    yaw: 0.0,
                    pitch: 0.0,
                },
                0,
            ),
            at_ms: 0,
        }
    }

    #[test]
    fn remote_queue_coalesces_moves_removes_and_reconnect_order() {
        let mut session = RepSession::new();
        let a = [0xAA; 16];
        let b = [0xBB; 16];
        let p1 = everfall_sim::PlanarPoint::new(1.0, 2.0);
        let p2 = everfall_sim::PlanarPoint::new(3.0, 4.0);
        let p3 = everfall_sim::PlanarPoint::new(5.0, 6.0);

        session.queue_remote_change(present(a, p1));
        session.queue_remote_change(present(a, p2));
        assert_eq!(
            session.pending_remote_len(),
            1,
            "moves of one actor coalesce"
        );
        assert_eq!(session.pending_remote, vec![present(a, p2)]);

        // Another actor keeps its own slot after the first one.
        session.queue_remote_change(present(b, p1));
        assert_eq!(session.pending_remote_len(), 2);

        // Present then absent before sending: the unsent present is dropped and
        // one removal takes its slot, keeping B after A.
        session.queue_remote_change(RemoteActorChange::Absent { actor: a });
        assert_eq!(session.pending_remote_len(), 2);
        assert_eq!(
            session.pending_remote,
            vec![RemoteActorChange::Absent { actor: a }, present(b, p1),]
        );
        // A repeated removal does not duplicate.
        session.queue_remote_change(RemoteActorChange::Absent { actor: a });
        assert_eq!(session.pending_remote_len(), 2);

        // Reconnect after a removal keeps the removal before the new presence.
        session.queue_remote_change(present(a, p3));
        assert_eq!(session.pending_remote_len(), 3);
        assert_eq!(
            session.pending_remote,
            vec![
                RemoteActorChange::Absent { actor: a },
                present(b, p1),
                present(a, p3),
            ]
        );

        // A move after the reconnect updates the queued presence in place.
        session.queue_remote_change(present(a, p2));
        assert_eq!(session.pending_remote_len(), 3);
        assert_eq!(session.pending_remote[2], present(a, p2));

        // Leaving again cancels the queued reconnect presence, collapsing back
        // to the single removal still owed to the observer in its first slot.
        session.queue_remote_change(RemoteActorChange::Absent { actor: a });
        assert_eq!(session.pending_remote_len(), 2);
        assert_eq!(
            session.pending_remote,
            vec![RemoteActorChange::Absent { actor: a }, present(b, p1),]
        );
    }
}
