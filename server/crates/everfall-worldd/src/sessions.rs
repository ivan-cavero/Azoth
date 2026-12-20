//! Per-peer REP sessions and their pacing deadlines.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::net::SocketAddr;

use everfall_world::{
    Decision, InputObservation, PeerId, PeerMovement, PlanarPoint, PostV3Ladder, ReceivedRecord,
    RemoteActorChange, RepAnswer, RepError, RepSession, WorldState,
};

use crate::config::MovementForce;

fn collect_objectives(ids: impl Iterator<Item = u64>) -> Vec<u64> {
    ids.collect()
}

fn actor_hex(actor: [u8; 16]) -> String {
    let mut out = String::with_capacity(32);
    for byte in actor {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// Process-wide trial configuration copied into each peer's new session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TrialConfig {
    /// Actor GUIDs rotate, preferring free actors. An empty list means no
    /// journal actor (the legacy no-CLI-actor behavior).
    pub(crate) actors: Vec<[u8; 16]>,
    /// Trial objective catalog from the remaining arguments.
    pub(crate) catalog: Vec<u64>,
}

impl TrialConfig {
    /// Build one fresh session for a peer with `actor`, seeding the trial
    /// objectives from the global catalog.
    fn new_session(
        &self,
        actor: Option<[u8; 16]>,
    ) -> Result<(RepSession, Option<Decision>), String> {
        let mut session = match actor {
            Some(guid) => RepSession::with_journal(guid, self.catalog.clone()),
            None => RepSession::new(),
        };
        let mut seeded = None;
        if !self.catalog.is_empty() {
            match session.seed_tracked_objectives(self.catalog.clone()) {
                Some(Decision::Rejected(rejection)) => {
                    return Err(format!("initial tracked selection rejected: {rejection:?}"));
                }
                Some(decision) => seeded = Some(decision),
                None => return Err("trial session has no player journal".into()),
            }
        }
        Ok((session, seeded))
    }

    /// Validate the trial arguments once at startup and report the seed decision.
    pub(crate) fn validate(&self) -> Result<Option<Decision>, String> {
        self.new_session(self.actors.first().copied())
            .map(|(_, decision)| decision)
    }
}

/// One peer's REP session, local id and movement policy state.
#[derive(Debug)]
struct PeerState {
    id: PeerId,
    actor: Option<[u8; 16]>,
    session: RepSession,
    movement: PeerMovement,
    stream_flowing: bool,
    remote_positions: BTreeMap<[u8; 16], PlanarPoint>,
    changes: RemoteChanges,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct RemoteChanges {
    pub(crate) entered: usize,
    pub(crate) moved: usize,
    pub(crate) left: usize,
}

impl PeerState {
    fn has_live_position(&self) -> bool {
        self.session.v3_responded() && self.movement.is_ready() && self.movement.adopted() > 0
    }
}

/// What one movement drain produced across all peers.
#[derive(Debug, Default)]
pub(crate) struct DrainOutcome {
    /// Low-noise event lines tagged with the peer they belong to.
    pub(crate) lines: Vec<(SocketAddr, String)>,
    /// Peers whose correction policy computed `Disconnect` this drain.
    pub(crate) disconnect: Vec<SocketAddr>,
}

/// One REP session and movement policy per connected peer, plus the shared ladder.
#[derive(Debug)]
pub(crate) struct Sessions {
    by_peer: HashMap<SocketAddr, PeerState>,
    /// Ladder per actor GUID; `None` means that actor's ladder failed to build.
    ladders: HashMap<[u8; 16], Option<PostV3Ladder>>,
    /// Legacy fallback ladder when the trial has no actor list.
    fallback_ladder: Option<PostV3Ladder>,
    trial: TrialConfig,
    /// Per-peer movement views, keyed by local peer id.
    world: WorldState,
    /// Next local peer id counter (saturating, collision-checked).
    next_peer: u64,
    /// Next actor index for connection order (cycles modulo actor count).
    next_actor: usize,
    /// Peers currently held by the deliberate force lever.
    forced_peers: BTreeSet<SocketAddr>,
    /// Whether the force lever was engaged on any peer; lets the off path skip
    /// sorting and allocating peer work every tick.
    force_engaged: bool,
}

/// The outcome of one application datagram for a peer.
#[derive(Debug)]
pub(crate) enum Outgoing {
    /// The datagram came from an address with no session and was dropped.
    Dropped,
    /// The world could not frame one of its own replies.
    Error(RepError),
    /// The world answered and reported what the datagram contained.
    Answered {
        answer: RepAnswer,
        retained_objectives: Option<Vec<u64>>,
        time_taught: bool,
        time_facet: Option<u64>,
        connect_answered: Option<u32>,
        v3_answered_now: bool,
    },
}

/// One datagram the session pump produced, with the log line it belongs to.
#[derive(Debug)]
pub(crate) enum Pumped {
    Ladder {
        peer: SocketAddr,
        datagram: Vec<u8>,
    },
    Resend {
        peer: SocketAddr,
        datagram: Vec<u8>,
        in_flight: usize,
    },
    LadderError {
        peer: SocketAddr,
        error: RepError,
    },
    ResendError {
        peer: SocketAddr,
        error: RepError,
    },
}

impl Sessions {
    /// Create an empty session map with one ladder per actor and trial config.
    ///
    /// `ladders` is ordered by actor GUID; a missing entry (or `None` ladder)
    /// means sessions for that actor get no post-registration ladder. When the
    /// trial actor list is empty (legacy no-CLI-actor mode), the first available
    /// ladder is kept as fallback for journal-less sessions.
    pub(crate) fn new(trial: TrialConfig, ladders: Vec<([u8; 16], Option<PostV3Ladder>)>) -> Self {
        let mut by_actor: HashMap<[u8; 16], Option<PostV3Ladder>> = HashMap::new();
        let mut fallback_ladder = None;
        for (actor, ladder) in ladders {
            if fallback_ladder.is_none() {
                fallback_ladder.clone_from(&ladder);
            }
            by_actor.insert(actor, ladder);
        }
        Self {
            by_peer: HashMap::new(),
            ladders: by_actor,
            fallback_ladder,
            trial,
            world: WorldState::new(),
            next_peer: 0,
            next_actor: 0,
            forced_peers: BTreeSet::new(),
            force_engaged: false,
        }
    }

    fn allocate_peer_id(&mut self) -> PeerId {
        let mut candidate = self.next_peer;
        loop {
            let id = PeerId::new(candidate);
            if !self.by_peer.values().any(|state| state.id == id) {
                self.next_peer = candidate.saturating_add(1);
                return id;
            }
            candidate = if candidate == u64::MAX {
                0
            } else {
                candidate + 1
            };
        }
    }

    /// The per-peer movement views recorded for the last drained tick.
    #[must_use]
    pub(crate) fn world_state(&self) -> &WorldState {
        &self.world
    }

    fn nearby_actors(&self, observer: &PeerState, radius: f64) -> BTreeSet<[u8; 16]> {
        self.neighbors(observer, radius)
            .map(|(actor, _)| actor)
            .collect()
    }

    fn neighbors(
        &self,
        observer: &PeerState,
        radius: f64,
    ) -> impl Iterator<Item = ([u8; 16], &PeerState)> {
        let own_actor = observer.actor;
        let id = observer.id;
        self.by_peer.values().filter_map(move |other| {
            let actor = other.actor?;
            (actor != own_actor? && self.world.in_range(id, other.id, radius))
                .then_some((actor, other))
        })
    }

    /// Refresh the server's view for each observer after movement and removals.
    /// Two owners of one trial GUID cannot supply an unambiguous position.
    ///
    /// New entries, accepted moves and removals become per-observer
    /// `RemoteActorChange` items on that observer's REP session. Nothing is
    /// queued when a peer only stays at the same position; a duplicate actor or
    /// self is never a remote source.
    pub(crate) fn refresh_remote_positions(&mut self, radius: f64) -> Vec<(SocketAddr, String)> {
        let mut queued_lines = Vec::new();
        let mut sources = BTreeMap::new();
        for state in self.by_peer.values() {
            if let Some(actor) = state.actor
                && state.has_live_position()
            {
                sources
                    .entry(actor)
                    .and_modify(|owner| *owner = None)
                    .or_insert(Some(state.id));
            }
        }
        let mut desired = Vec::with_capacity(self.by_peer.len());
        for (&peer, state) in &self.by_peer {
            let mut positions = BTreeMap::new();
            let own = state
                .actor
                .filter(|actor| sources.get(actor) == Some(&Some(state.id)));
            if let Some(own) = own {
                for (&actor, &owner) in &sources {
                    let Some(id) = owner else { continue };
                    if actor == own || !self.world.in_range(state.id, id, radius) {
                        continue;
                    }
                    let Some(point) = self.world.peer(id).and_then(|view| view.position) else {
                        continue;
                    };
                    positions.insert(actor, point);
                }
            }
            desired.push((peer, positions));
        }
        for (peer, positions) in desired {
            let Some(state) = self.by_peer.get_mut(&peer) else {
                continue;
            };
            let mut changes = Vec::new();
            for (&actor, &previous) in &state.remote_positions {
                match positions.get(&actor) {
                    None => {
                        state.changes.left += 1;
                        changes.push(RemoteActorChange::Absent { actor });
                        queued_lines.push((
                            peer,
                            format!("remote-actor leave actor={}", actor_hex(actor)),
                        ));
                    }
                    Some(&point) if point != previous => {
                        state.changes.moved += 1;
                        changes.push(RemoteActorChange::Present {
                            actor,
                            position: point,
                        });
                        queued_lines.push((
                            peer,
                            format!(
                                "remote-actor move actor={} x={:.3} y={:.3}",
                                actor_hex(actor),
                                point.x,
                                point.y
                            ),
                        ));
                    }
                    Some(_) => {}
                }
            }
            for (&actor, &position) in &positions {
                if state.remote_positions.contains_key(&actor) {
                    continue;
                }
                state.changes.entered += 1;
                changes.push(RemoteActorChange::Present { actor, position });
                queued_lines.push((
                    peer,
                    format!(
                        "remote-actor enter actor={} x={:.3} y={:.3}",
                        actor_hex(actor),
                        position.x,
                        position.y
                    ),
                ));
            }
            for change in changes {
                state.session.queue_remote_change(change);
            }
            state.remote_positions = positions;
        }
        queued_lines
    }

    pub(crate) fn nearby_counts(
        &self,
        radius: f64,
    ) -> impl Iterator<Item = (SocketAddr, usize, usize, &RemoteChanges)> + '_ {
        self.by_peer.iter().map(move |(&peer, state)| {
            (
                peer,
                self.nearby_actors(state, radius).len(),
                state.remote_positions.len(),
                &state.changes,
            )
        })
    }

    /// Create the peer's fresh REP session and movement state and arm the ladder.
    ///
    /// The movement simulator is seeded with the spawn baseline's wire-frame
    /// position when the shared ladder can read it; otherwise it starts
    /// unseeded and the first movement claim defines the position. Each peer
    /// gets its own independent movement state.
    pub(crate) fn connect(&mut self, peer: SocketAddr) -> Result<(), String> {
        let actor = if self.trial.actors.is_empty() {
            None
        } else {
            let len = self.trial.actors.len();
            let start = self.next_actor;
            let index = (start..len)
                .chain(0..start)
                .find(|&index| {
                    let actor = self.trial.actors[index];
                    !self
                        .by_peer
                        .values()
                        .any(|state| state.actor == Some(actor))
                })
                .unwrap_or(start);
            self.next_actor = (index + 1) % len;
            Some(self.trial.actors[index])
        };
        let (mut session, _seeded) = self.trial.new_session(actor)?;
        let ladder = match actor {
            Some(assigned) => self.ladders.get(&assigned).cloned().flatten(),
            None => self.fallback_ladder.clone(),
        };
        let mut movement = PeerMovement::new();
        if let Some(ladder) = ladder {
            if let Some(position) = ladder.spawn_position_wire() {
                movement = PeerMovement::with_seed(position);
            }
            session.set_ladder(ladder);
        }
        let id = self.allocate_peer_id();
        let initial_view = movement.view();
        self.world.record(id, initial_view);
        let state = PeerState {
            id,
            actor,
            session,
            movement,
            stream_flowing: true,
            remote_positions: BTreeMap::new(),
            changes: RemoteChanges::default(),
        };
        self.by_peer.insert(peer, state);
        Ok(())
    }

    /// The actor GUID assigned to `peer` at connect, if the trial has actors.
    #[must_use]
    pub(crate) fn peer_actor(&self, peer: SocketAddr) -> Option<[u8; 16]> {
        self.by_peer.get(&peer).and_then(|state| state.actor)
    }

    /// Retire the peer's session, its world-state entry and its forced flag.
    pub(crate) fn remove(&mut self, peer: SocketAddr) -> bool {
        let Some(state) = self.by_peer.remove(&peer) else {
            return false;
        };
        self.world.remove(state.id);
        self.forced_peers.remove(&peer);
        self.force_engaged = !self.forced_peers.is_empty();
        true
    }

    /// Smallest session deadline in milliseconds, or `None` when none is armed.
    pub(crate) fn wait_ms(&self, now: u32) -> Option<u32> {
        self.by_peer
            .values()
            .filter_map(|state| state.session.ladder_wait_ms(now))
            .min()
    }

    /// Hand one application datagram to its peer's session.
    pub(crate) fn on_app_data(&mut self, peer: SocketAddr, data: &[u8], now: u32) -> Outgoing {
        let Some(state) = self.by_peer.get_mut(&peer) else {
            return Outgoing::Dropped;
        };
        let session = &mut state.session;
        let was_answered = session.v3_responded();
        let connect_replies_before = session.connect_replies();
        let time_facet_before = session.time_facet();
        match session.on_app_data_reported(data, now) {
            Ok(answer) => {
                let retained_objectives = if answer.journal.is_empty() {
                    None
                } else {
                    session.tracked_objectives().map(collect_objectives)
                };
                let time_taught =
                    answer.time_facet.is_some() && answer.time_facet != time_facet_before;
                let time_facet = session.time_facet();
                let connect_replies = session.connect_replies();
                let connect_answered =
                    (connect_replies != connect_replies_before).then_some(connect_replies);
                let v3_answered_now = !was_answered && session.v3_responded();
                Outgoing::Answered {
                    answer,
                    retained_objectives,
                    time_taught,
                    time_facet,
                    connect_answered,
                    v3_answered_now,
                }
            }
            Err(error) => Outgoing::Error(error),
        }
    }

    /// Answer the peer's time sync with the supplied world clock.
    pub(crate) fn answer_time(
        &mut self,
        peer: SocketAddr,
        fallback_actor_word: u64,
        time_of_day: u64,
        clock_ms: u32,
    ) -> Result<Vec<Vec<u8>>, RepError> {
        let Some(state) = self.by_peer.get_mut(&peer) else {
            return Ok(Vec::new());
        };
        let actor_word = state.session.actor_word().unwrap_or(fallback_actor_word);
        state.session.answer_time(actor_word, time_of_day, clock_ms)
    }

    /// Feed the channel-1 observations carried by one datagram to the peer's
    /// movement state, stamped with the driver's monotonic milliseconds.
    ///
    /// Like Python's `_observe_movement_claim` (`rep.py:3410-3422`), at most one
    /// `Movement` claim per datagram becomes a queued claim; later movement
    /// records in the same datagram only feed the load gate. Idle and malformed
    /// records feed the gate and never queue.
    pub(crate) fn observe_inputs(
        &mut self,
        peer: SocketAddr,
        records: &[ReceivedRecord],
        at_ms: u64,
    ) -> Vec<String> {
        let Some(state) = self.by_peer.get_mut(&peer) else {
            return Vec::new();
        };
        let mut events = Vec::new();
        let mut claimed_movement = false;
        for record in records {
            let Some(observation) = record.input.as_ref() else {
                continue;
            };
            if matches!(observation, InputObservation::Movement { .. }) {
                if claimed_movement {
                    events.extend(state.movement.observe_gate(observation, at_ms));
                    continue;
                }
                claimed_movement = true;
            }
            events.extend(state.movement.observe_input(observation, at_ms));
        }
        events
    }

    /// Apply the deliberate-provocation lever, globally or to one selected peer.
    ///
    /// A force with `peer: None` targets every connected peer; a force with
    /// `peer: Some(address)` targets only that address. Peers that were forced
    /// by an earlier selector but are excluded now are released; healthy peers
    /// that were never forced are skipped. Removing the force (empty/missing/
    /// invalid file) releases only `forced_peers`. Low-noise activation/change/
    /// release lines are returned per affected peer.
    pub(crate) fn apply_movement_force(
        &mut self,
        forced: Option<MovementForce>,
    ) -> Vec<(SocketAddr, String)> {
        if forced.is_none() && self.forced_peers.is_empty() {
            self.force_engaged = false;
            return Vec::new();
        }
        let mut addresses: Vec<SocketAddr> = self.by_peer.keys().copied().collect();
        addresses.sort_unstable();
        let mut events = Vec::new();
        for peer in addresses {
            let wanted = forced.and_then(|force| force.point_for(peer));
            let active = {
                let Some(state) = self.by_peer.get_mut(&peer) else {
                    continue;
                };
                if wanted.is_none() && !state.movement.is_force_active() {
                    false
                } else {
                    for line in state.movement.apply_movement_force(wanted) {
                        events.push((peer, line));
                    }
                    state.movement.is_force_active()
                }
            };
            if active {
                self.forced_peers.insert(peer);
            } else {
                self.forced_peers.remove(&peer);
            }
        }
        self.force_engaged = !self.forced_peers.is_empty();
        events
    }

    /// Drain every peer's pending movement claims in deterministic peer order.
    ///
    /// Applies the policy's stream-flow state to each peer's `RepSession` when
    /// it changes (`set_player_state_flowing`) and reports peers whose policy
    /// computed `Disconnect`. Removal from `Sessions`, `InputLog` and the DTLS
    /// `Server` is done by the tick driver so a disconnect retires only that
    /// peer.
    pub(crate) fn drain_movement(&mut self, now_ms: u64, clock_ms: u32) -> DrainOutcome {
        let mut addresses: Vec<SocketAddr> = self.by_peer.keys().copied().collect();
        addresses.sort_unstable();
        let mut outcome = DrainOutcome::default();
        for peer in addresses {
            let Some(state) = self.by_peer.get_mut(&peer) else {
                continue;
            };
            let lines = state.movement.drain(now_ms);
            let disconnect = state.movement.take_disconnect();
            let flowing = state.movement.stream_should_flow();
            if state.stream_flowing != flowing {
                state.session.set_player_state_flowing(flowing, clock_ms);
                state.stream_flowing = flowing;
            }
            let view = state.movement.view();
            self.world.record(state.id, view);
            for line in lines {
                outcome.lines.push((peer, line));
            }
            if disconnect {
                outcome.disconnect.push(peer);
            }
        }
        outcome
    }

    /// Pump every peer's due ladder datagrams and overdue resends.
    pub(crate) fn pump(&mut self, now: u32) -> Vec<Pumped> {
        let mut addresses: Vec<SocketAddr> = self.by_peer.keys().copied().collect();
        addresses.sort_unstable();
        let mut actions = Vec::new();
        for peer in addresses {
            let Some(state) = self.by_peer.get_mut(&peer) else {
                continue;
            };
            let session = &mut state.session;
            match session.tick(now) {
                Ok(replies) => {
                    for datagram in replies {
                        actions.push(Pumped::Ladder { peer, datagram });
                    }
                }
                Err(error) => actions.push(Pumped::LadderError { peer, error }),
            }
            match session.resend_due(now) {
                Ok(resends) => {
                    let in_flight = session.in_flight();
                    for datagram in resends {
                        actions.push(Pumped::Resend {
                            peer,
                            datagram,
                            in_flight,
                        });
                    }
                }
                Err(error) => actions.push(Pumped::ResendError { peer, error }),
            }
        }
        actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus::post_v3_ladder;

    fn hex_bytes(value: &str) -> Vec<u8> {
        crate::corpus::hex_bytes(value).expect("valid hex fixture")
    }

    /// Real `SM_CONNECT_REQUEST` datagram, envelope sequence 2.
    const CONNECT_REQUEST: &str =
        "80010002a00005030000ffff0000000501880006ffff000000050101880002ffff2006";

    /// Real V3 registration request datagram, envelope sequence 5.
    const V3_REGISTRATION: &str = "81010005f00205045b000300000000890bd9290000099d0c00090200f00e0113970c0a5d06000000040436303331000000030334303000000002010e00f00501074a6176656c696e00000005073630303431351800f23700085b52455441494c5d00287369673a31373134383230302d616238662d343032302d393934322d3666636338376362663966340e3132372e302e302e313a393030302430300200102d0700702d343030302d380500000f00030200333124310100102d08000b0500040200ff473d616d7a6e312e646576656c6f706572506572736f6e6149642e66633930366330372d343261322d326464312d663539662d39633536636634663231326300103b321137363536313139373936303238373933300024d300116000006ace96fe0400045701520a000001010d002f01015b0003af8620737465616d7c61350200ffffad506135613561";

    const CLOCK_MS: u32 = 0x9947_9CB9;

    fn peer(port: u16) -> SocketAddr {
        SocketAddr::from(([127, 0, 0, 1], port))
    }

    fn answered_replies(outgoing: Outgoing) -> Vec<Vec<u8>> {
        assert!(matches!(outgoing, Outgoing::Answered { .. }));
        let Outgoing::Answered { answer, .. } = outgoing else {
            return Vec::new();
        };
        answer.replies
    }

    fn sessions_with_single_ladder(trial: TrialConfig, ladder: Option<PostV3Ladder>) -> Sessions {
        let ladders = match ladder {
            Some(ladder) => vec![(ladder.actor_guid(), Some(ladder))],
            None => Vec::new(),
        };
        Sessions::new(trial, ladders)
    }

    #[test]
    fn reconnect_reuses_the_free_actor_when_the_other_player_stays() {
        let actors = [[1; 16], [2; 16]];
        let trial = TrialConfig {
            actors: actors.to_vec(),
            catalog: vec![],
        };
        let mut sessions = Sessions::new(trial, Vec::new());
        let [a, b, reconnected] = [27001, 27002, 27003].map(peer);
        sessions.connect(a).expect("connect A");
        sessions.connect(b).expect("connect B");
        assert!(sessions.remove(b));
        sessions.connect(reconnected).expect("reconnect B");
        assert_eq!(sessions.peer_actor(reconnected), Some(actors[1]));
        assert_eq!(sessions.peer_actor(a), Some(actors[0]));
    }

    #[test]
    fn reconnect_after_disconnect_keeps_leave_before_enter_for_observer() {
        let actors = [[1; 16], [2; 16]];
        let trial = TrialConfig {
            actors: actors.to_vec(),
            catalog: vec![],
        };
        let mut sessions = Sessions::new(trial, Vec::new());
        let [a, b, reconnected] = [27001, 27002, 27003].map(peer);
        sessions.connect(a).expect("connect A");
        sessions.connect(b).expect("connect B");
        sessions.observe_inputs(a, &[movement_record(0.0, 0.0)], 0);
        sessions.observe_inputs(b, &[movement_record(1.0, 0.0)], 0);
        sessions.drain_movement(0, CLOCK_MS);
        for address in [a, b] {
            answered_replies(sessions.on_app_data(address, &hex_bytes(CONNECT_REQUEST), CLOCK_MS));
            answered_replies(sessions.on_app_data(
                address,
                &hex_bytes(V3_REGISTRATION),
                CLOCK_MS + 100,
            ));
        }
        sessions.refresh_remote_positions(10.0);
        assert_eq!(sessions.by_peer[&a].session.pending_remote_len(), 1);
        assert_eq!(sessions.by_peer[&b].session.pending_remote_len(), 1);

        // B disconnects: A's queued presence for B collapses into one removal.
        assert!(sessions.remove(b));
        sessions.refresh_remote_positions(10.0);
        assert_eq!(sessions.by_peer[&a].session.pending_remote_len(), 1);
        assert_eq!(
            sessions.by_peer[&a].changes,
            RemoteChanges {
                entered: 1,
                moved: 0,
                left: 1
            }
        );

        // The replacement connection reuses the free actor B while A stays A.
        sessions.connect(reconnected).expect("reconnect B");
        assert_eq!(sessions.peer_actor(reconnected), Some(actors[1]));
        assert_eq!(sessions.peer_actor(a), Some(actors[0]));
        sessions.observe_inputs(reconnected, &[movement_record(2.0, 0.0)], 200);
        sessions.drain_movement(200, CLOCK_MS + 200);
        sessions.refresh_remote_positions(10.0);
        assert_eq!(
            sessions.by_peer[&a].session.pending_remote_len(),
            1,
            "a peer without registration is not a remote source"
        );
        answered_replies(sessions.on_app_data(
            reconnected,
            &hex_bytes(CONNECT_REQUEST),
            CLOCK_MS + 200,
        ));
        answered_replies(sessions.on_app_data(
            reconnected,
            &hex_bytes(V3_REGISTRATION),
            CLOCK_MS + 300,
        ));
        sessions.refresh_remote_positions(10.0);
        assert_eq!(
            sessions.by_peer[&a].session.pending_remote_len(),
            2,
            "the leave stays queued before the reconnected actor's presence"
        );
        assert_eq!(
            sessions.by_peer[&a].changes,
            RemoteChanges {
                entered: 2,
                moved: 0,
                left: 1
            }
        );
        assert_eq!(
            sessions.by_peer[&reconnected].session.pending_remote_len(),
            1
        );
    }

    #[test]
    fn nearby_actors_exclude_self_and_count_reused_guids_once() {
        let actors = [[1; 16], [2; 16]];
        let trial = TrialConfig {
            actors: actors.to_vec(),
            catalog: vec![],
        };
        let ladders = actors
            .into_iter()
            .map(|actor| {
                (
                    actor,
                    Some(post_v3_ladder(Some(actor)).expect("actor ladder")),
                )
            })
            .collect();
        let mut sessions = Sessions::new(trial, ladders);
        let [a, b, twin_a, twin_b] = [27001, 27002, 27003, 27004].map(peer);
        for address in [a, b, twin_a, twin_b] {
            sessions.connect(address).expect("connect actor");
        }
        assert_eq!(
            sessions.nearby_actors(&sessions.by_peer[&a], 0.0),
            BTreeSet::from([actors[1]])
        );
        assert_eq!(
            sessions.nearby_actors(&sessions.by_peer[&b], 0.0),
            BTreeSet::from([actors[0]])
        );
        sessions.remove(twin_b);
        let id = sessions.by_peer[&b].id;
        let mut remote = *sessions.world.peer(id).expect("remote view");
        remote.position = Some(everfall_world::PlanarPoint::new(0.0, 0.0));
        sessions.world.record(id, remote);
        assert!(
            sessions
                .nearby_counts(50.0)
                .all(|(_, count, ready, _)| count == 0 && ready == 0)
        );
        sessions.remove(b);
        assert!(
            sessions
                .nearby_actors(&sessions.by_peer[&a], 50.0)
                .is_empty()
        );
    }

    #[test]
    fn registration_and_accepted_movement_gate_each_observers_remote_actors() {
        let actors = [[1; 16], [2; 16]];
        let trial = TrialConfig {
            actors: actors.to_vec(),
            catalog: vec![],
        };
        let mut sessions = Sessions::new(trial, Vec::new());
        let [a, b] = [27001, 27002].map(peer);
        for address in [a, b] {
            sessions.connect(address).expect("connect actor");
        }
        let ready = |sessions: &Sessions, observer| {
            sessions.by_peer[&observer]
                .remote_positions
                .keys()
                .copied()
                .collect::<BTreeSet<_>>()
        };
        let (x, y) = a1_claim(0);
        for address in [a, b] {
            sessions.observe_inputs(address, &[movement_record(x, y)], 0);
        }
        sessions.drain_movement(0, CLOCK_MS);
        sessions.refresh_remote_positions(10.0);
        assert!(ready(&sessions, a).is_empty());
        for address in [a, b] {
            answered_replies(sessions.on_app_data(address, &hex_bytes(CONNECT_REQUEST), CLOCK_MS));
            answered_replies(sessions.on_app_data(
                address,
                &hex_bytes(V3_REGISTRATION),
                CLOCK_MS + 100,
            ));
        }
        for i in 0..=180_u32 {
            let (ax, ay) = a1_claim(i.min(180 - i));
            let now = 150 + i * 50;
            sessions.observe_inputs(a, &[movement_record(ax, ay)], u64::from(now));
            sessions.observe_inputs(b, &[movement_record(x, y)], u64::from(now));
            sessions.drain_movement(u64::from(now), CLOCK_MS + now);
            sessions.refresh_remote_positions(10.0);
            if i == 1 {
                assert_eq!(
                    sessions.by_peer[&b].remote_positions[&actors[0]],
                    PlanarPoint::new(ax, ay)
                );
                assert_eq!(
                    sessions.by_peer[&a].remote_positions[&actors[1]],
                    PlanarPoint::new(x, y)
                );
                assert_eq!(sessions.by_peer[&b].changes.moved, 1);
                assert_eq!(sessions.by_peer[&a].changes.moved, 0);
                assert_eq!(sessions.by_peer[&b].session.pending_remote_len(), 1);
                assert_eq!(sessions.by_peer[&a].session.pending_remote_len(), 1);
            }
            if i == 0 || i == 180 {
                assert_eq!(ready(&sessions, a), BTreeSet::from([actors[1]]));
                assert_eq!(ready(&sessions, b), BTreeSet::from([actors[0]]));
            } else if i == 90 {
                assert!(ready(&sessions, a).is_empty());
                assert!(ready(&sessions, b).is_empty());
                // The moving actor leaves the other observer's AOI: any queued
                // move collapses into one pending removal.
                assert_eq!(sessions.by_peer[&a].session.pending_remote_len(), 1);
                assert_eq!(sessions.by_peer[&b].session.pending_remote_len(), 1);
            }
            if i == 180 {
                // Both observers already owe a removal and then a presence for
                // the AOI exit/re-entry pair.
                assert_eq!(sessions.by_peer[&a].session.pending_remote_len(), 2);
                assert_eq!(sessions.by_peer[&b].session.pending_remote_len(), 2);
            }
        }
        assert!(sessions.world.peers().all(|(_, view)| view.violations == 0));
        assert_eq!(
            sessions.by_peer[&a].changes,
            RemoteChanges {
                entered: 2,
                moved: 0,
                left: 1
            }
        );
        sessions.remove(b);
        let lines = sessions.refresh_remote_positions(10.0);
        assert_eq!(sessions.by_peer[&a].changes.left, 2);
        assert!(ready(&sessions, a).is_empty());
        assert!(
            lines
                .iter()
                .any(|(peer, line)| *peer == a && line.contains("remote-actor leave")),
            "observer A queues the removal line: {lines:?}"
        );
        assert_eq!(sessions.by_peer[&a].session.pending_remote_len(), 1);
    }

    #[test]
    fn two_peers_get_independent_envelope_sequences() {
        let ladder = post_v3_ladder(None).expect("all ladder rungs load");
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let peer_a = peer(27_000);
        let peer_b = peer(27_001);
        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");

        for address in [peer_a, peer_b] {
            let flight = answered_replies(sessions.on_app_data(
                address,
                &hex_bytes(CONNECT_REQUEST),
                CLOCK_MS,
            ));
            assert_eq!(flight.len(), 1, "connect flight for {address}");
            let registration = answered_replies(sessions.on_app_data(
                address,
                &hex_bytes(V3_REGISTRATION),
                CLOCK_MS + 100,
            ));
            assert_eq!(
                registration.len(),
                2,
                "registration answer and ACK for {address}"
            );
        }

        let pumped = sessions.pump(CLOCK_MS + 100);
        assert_eq!(pumped.len(), 2, "one due datagram per peer");
        let mut by_peer = Vec::new();
        for action in pumped {
            if let Pumped::Ladder { peer, datagram } = action {
                by_peer.push((peer, datagram));
            }
        }
        assert_eq!(by_peer.len(), 2, "one ladder datagram per peer");
        assert_eq!(by_peer[0].0, peer_a);
        assert_eq!(by_peer[1].0, peer_b);
        assert_eq!(
            by_peer[0].1, by_peer[1].1,
            "each peer starts its own envelope sequence"
        );
    }

    #[test]
    fn unknown_peer_data_is_dropped() {
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), None);
        let outgoing = sessions.on_app_data(peer(27_002), &hex_bytes(CONNECT_REQUEST), CLOCK_MS);
        assert!(matches!(outgoing, Outgoing::Dropped));
        assert!(sessions.by_peer.is_empty());
        assert!(sessions.pump(CLOCK_MS).is_empty());
    }

    #[test]
    fn connect_and_remove_manage_peer_sessions_and_deadlines() {
        let trial = TrialConfig {
            actors: vec![[0x11; 16]],
            catalog: vec![0xaa, 0xbb],
        };
        assert_eq!(
            trial.validate().expect("trial catalog validates"),
            Some(Decision::Accepted)
        );
        let ladder = post_v3_ladder(Some([0x11; 16])).expect("ladder loads");
        let mut sessions = sessions_with_single_ladder(trial, Some(ladder));
        let peer_a = peer(27_003);
        let peer_b = peer(27_004);

        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");
        assert_eq!(sessions.by_peer.len(), 2);
        assert_eq!(sessions.wait_ms(CLOCK_MS), None, "nothing armed yet");

        let _ =
            answered_replies(sessions.on_app_data(peer_a, &hex_bytes(CONNECT_REQUEST), CLOCK_MS));
        let _ = answered_replies(sessions.on_app_data(
            peer_a,
            &hex_bytes(V3_REGISTRATION),
            CLOCK_MS + 100,
        ));
        assert!(sessions.wait_ms(CLOCK_MS + 100).is_some());
        let pumped = sessions.pump(CLOCK_MS + 100);
        assert_eq!(pumped.len(), 1, "only the armed peer has a due datagram");
        assert!(matches!(
            &pumped[0],
            Pumped::Ladder { peer, .. } if *peer == peer_a
        ));
        assert!(sessions.remove(peer_a));
        assert!(!sessions.remove(peer_a));
        assert_eq!(sessions.by_peer.len(), 1);
        assert_eq!(
            sessions.wait_ms(CLOCK_MS + 100),
            None,
            "removing one peer retires its deadline"
        );
        assert!(matches!(
            sessions.on_app_data(peer_a, &hex_bytes(CONNECT_REQUEST), CLOCK_MS),
            Outgoing::Dropped
        ));
        assert!(sessions.by_peer.contains_key(&peer_b));
    }

    #[test]
    fn trial_peers_keep_independent_journal_state() {
        let trial = TrialConfig {
            actors: vec![[0x22; 16]],
            catalog: vec![0xaa, 0xbb],
        };
        let mut sessions = sessions_with_single_ladder(trial, None);
        let peer_a = peer(27_005);
        let peer_b = peer(27_006);
        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");
        let cleared = sessions
            .by_peer
            .get_mut(&peer_a)
            .expect("session A")
            .session
            .seed_tracked_objectives(Vec::<u64>::new());
        assert_eq!(cleared, Some(Decision::Accepted));
        let a: Vec<u64> = sessions
            .by_peer
            .get(&peer_a)
            .and_then(|state| state.session.tracked_objectives().map(collect_objectives))
            .expect("A tracked");
        let b: Vec<u64> = sessions
            .by_peer
            .get(&peer_b)
            .and_then(|state| state.session.tracked_objectives().map(collect_objectives))
            .expect("B tracked");
        assert!(a.is_empty());
        assert_eq!(b, vec![0xaa, 0xbb]);
    }

    fn movement_observation(x: f32, y: f32) -> everfall_world::InputObservation {
        everfall_world::InputObservation::Movement {
            target: [0xab; 16],
            body_len: 283,
            marker_offset: 101,
            yaw: -2.6885,
            pitch: -0.0,
            x,
            y,
            samples: 5,
        }
    }

    fn movement_record(x: f32, y: f32) -> ReceivedRecord {
        ReceivedRecord {
            index: 0,
            channel: 1,
            flags: 0x20,
            system_message_id: None,
            payload_len: 311,
            head: Vec::new(),
            verdict: everfall_world::ReceivedVerdict::NoAnswerNeeded,
            input: Some(movement_observation(x, y)),
            input_payload: None,
        }
    }

    fn assert_close(actual: f32, expected: f32, tolerance: f32) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "expected {expected}, got {actual}"
        );
    }

    fn crc32_ieee(bytes: &[u8]) -> u32 {
        const POLYNOMIAL: u32 = 0xEDB8_8320;
        let mut crc = 0xFFFF_FFFF_u32;
        for &byte in bytes {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                let lsb = crc & 1;
                crc = (crc >> 1) ^ (POLYNOMIAL & lsb.wrapping_neg());
            }
        }
        !crc
    }

    fn actor_word(actor: [u8; 16]) -> u64 {
        let mut word = [0_u8; 8];
        word.copy_from_slice(&actor[..8]);
        u64::from_le_bytes(word)
    }

    fn tracking_payload(guid: [u8; 16], actor: u64, ids: &[u64]) -> Vec<u8> {
        let mut frame = Vec::new();
        frame.extend_from_slice(&guid);
        frame.extend_from_slice(&[0x00, 0x01, 0xb2, 0x16]);
        frame.extend_from_slice(&7_u64.to_be_bytes());
        frame.extend_from_slice(&actor.to_be_bytes());
        frame.push(u8::try_from(ids.len()).expect("small id list"));
        for id in ids {
            frame.extend_from_slice(&id.to_be_bytes());
        }
        let mut payload = Vec::new();
        payload.extend_from_slice(&crc32_ieee(&frame).to_be_bytes());
        payload.extend_from_slice(
            &u32::try_from(frame.len())
                .expect("frame fits")
                .to_be_bytes(),
        );
        payload.extend_from_slice(&frame);
        payload
    }

    fn tracking_datagram(envelope: u16, record: u16, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&[0x80, 0x01]);
        out.extend_from_slice(&envelope.to_be_bytes());
        out.push(0x21);
        out.extend_from_slice(
            &u16::try_from(payload.len())
                .expect("payload fits")
                .to_be_bytes(),
        );
        out.push(0x00);
        out.extend_from_slice(&record.to_be_bytes());
        out.extend_from_slice(&record.to_be_bytes());
        out.extend_from_slice(payload);
        out
    }

    fn tracking_journal(
        sessions: &mut Sessions,
        peer: SocketAddr,
        datagram: &[u8],
        now: u32,
    ) -> Vec<Result<everfall_world::DecisionRecord, everfall_world::DispatchError>> {
        match sessions.on_app_data(peer, datagram, now) {
            Outgoing::Answered { answer, .. } => answer.journal,
            _ => Vec::new(),
        }
    }

    fn a1_claim(index: u32) -> (f32, f32) {
        const START_X: f32 = 9341.434;
        const START_Y: f32 = 2790.1025;
        const END_X: f32 = 9351.501;
        const END_Y: f32 = 2769.4297;
        let fraction = f64::from(index) / 90.0;
        let x = (f64::from(START_X) + (f64::from(END_X) - f64::from(START_X)) * fraction) as f32;
        let y = (f64::from(START_Y) + (f64::from(END_Y) - f64::from(START_Y)) * fraction) as f32;
        (x, y)
    }

    #[test]
    fn two_peers_keep_independent_movement_state_and_remove_isolates() {
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), None);
        let peer_a = peer(27_010);
        let peer_b = peer(27_011);
        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");

        // A walks the real A1 trajectory: 91 samples at 20 Hz, 22.9939 u.
        let start_x = 9341.434_f32;
        let start_y = 2790.1025_f32;
        let end_x = 9351.501_f32;
        let end_y = 2769.4297_f32;
        for i in 0..=90_u32 {
            let fraction = f64::from(i) / 90.0;
            let x =
                (f64::from(start_x) + (f64::from(end_x) - f64::from(start_x)) * fraction) as f32;
            let y =
                (f64::from(start_y) + (f64::from(end_y) - f64::from(start_y)) * fraction) as f32;
            let at_ms = u64::from(i) * 50;
            sessions.observe_inputs(peer_a, &[movement_record(x, y)], at_ms);
            let drained = sessions.drain_movement(at_ms, at_ms as u32);
            assert!(drained.lines.iter().all(|(peer, _)| *peer == peer_a));
        }

        // B stands at (0, 0), then insists on a 900 u teleport 20 times.
        let ready = sessions.observe_inputs(peer_b, &[movement_record(0.0, 0.0)], 0);
        assert_eq!(ready.len(), 1, "movement-ready for B");
        let _ = sessions.drain_movement(0, 0);
        let mut b_lines = Vec::new();
        for i in 0..20_u64 {
            let at_ms = 50 + i * 50;
            sessions.observe_inputs(peer_b, &[movement_record(0.0, 900.0)], at_ms);
            for (peer, line) in sessions.drain_movement(at_ms, at_ms as u32).lines {
                if peer == peer_b {
                    b_lines.push(line);
                }
            }
        }

        let a = &sessions.by_peer[&peer_a].movement;
        assert_eq!(a.violations(), 0);
        assert_eq!(a.authority(), everfall_world::Authority::Client);
        let a_position = a.position().expect("A position");
        assert_close(a_position.x, end_x, 1e-3);
        assert_close(a_position.y, end_y, 1e-3);
        assert!(a.stream_should_flow());

        let b = &sessions.by_peer[&peer_b].movement;
        assert_eq!(b.violations(), 20);
        assert_eq!(
            b.position(),
            Some(everfall_world::PlanarPoint::new(0.0, 0.0))
        );
        assert!(!b.stream_should_flow());
        assert_eq!(
            b.last_action(),
            Some(everfall_world::CorrectionAction::Disconnect)
        );
        assert!(b_lines.iter().any(|line| line.starts_with("movement-held")));
        assert!(
            b_lines
                .iter()
                .any(|line| line.starts_with("movement-desync"))
        );
        assert!(
            b_lines
                .iter()
                .any(|line| line.contains("action=disconnect"))
        );

        // Queue one pending A claim, then retire A: B is untouched.
        sessions.observe_inputs(peer_a, &[movement_record(end_x, end_y)], 5000);
        assert_eq!(sessions.by_peer[&peer_a].movement.pending_len(), 1);
        let b_position = sessions.by_peer[&peer_b].movement.position();
        let b_violations = sessions.by_peer[&peer_b].movement.violations();
        assert!(sessions.remove(peer_a));
        assert!(!sessions.remove(peer_a));
        assert!(!sessions.by_peer.contains_key(&peer_a));
        assert!(
            sessions
                .observe_inputs(peer_a, &[movement_record(0.0, 0.0)], 5000)
                .is_empty()
        );
        let after = sessions.drain_movement(10_000, 10_000);
        assert!(after.lines.iter().all(|(peer, _)| *peer == peer_b));
        assert_eq!(sessions.by_peer[&peer_b].movement.position(), b_position);
        assert_eq!(
            sessions.by_peer[&peer_b].movement.violations(),
            b_violations
        );
    }

    #[test]
    fn two_movement_records_in_one_datagram_adopt_only_the_first() {
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), None);
        let peer_addr = peer(27_030);
        sessions.connect(peer_addr).expect("connect");
        let records = [movement_record(10.0, 10.0), movement_record(30.0, 30.0)];
        let events = sessions.observe_inputs(peer_addr, &records, 0);
        assert_eq!(
            events
                .iter()
                .filter(|line| line.starts_with("movement-ready"))
                .count(),
            1
        );
        let movement = &sessions.by_peer[&peer_addr].movement;
        assert_eq!(movement.pending_len(), 1, "only one claim queued");
        assert_eq!(
            movement.dropped_nonmonotonic(),
            0,
            "the second record never becomes a claim"
        );
        let _ = sessions.drain_movement(0, 0);
        let movement = &sessions.by_peer[&peer_addr].movement;
        assert_eq!(
            movement.position(),
            Some(everfall_world::PlanarPoint::new(10.0, 10.0))
        );
        assert_eq!(movement.samples(), 1);
        assert_eq!(movement.violations(), 0);
    }

    #[test]
    fn drain_movement_orders_peers_deterministically() {
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), None);
        let peer_a = peer(27_020);
        let peer_b = peer(27_021);
        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");
        sessions.observe_inputs(peer_b, &[movement_record(2.0, 2.0)], 0);
        sessions.observe_inputs(peer_a, &[movement_record(1.0, 1.0)], 0);
        let outcome = sessions.drain_movement(0, 0);
        let peers: Vec<SocketAddr> = outcome.lines.iter().map(|(peer, _)| *peer).collect();
        let mut sorted = peers.clone();
        sorted.sort_unstable();
        assert_eq!(peers, sorted);
        assert!(peers.contains(&peer_a));
        assert!(peers.contains(&peer_b));
    }

    #[test]
    fn draining_movement_does_not_change_pacing_journal_time_acks_or_stream_bytes() {
        let trial = TrialConfig {
            actors: vec![[0x44; 16]],
            catalog: vec![0xaa, 0xbb],
        };
        let ladder = post_v3_ladder(Some([0x44; 16])).expect("ladder loads");
        let mut a = sessions_with_single_ladder(trial.clone(), Some(ladder.clone()));
        let mut b = sessions_with_single_ladder(trial, Some(ladder));
        let peer_addr = peer(27_012);
        for sessions in [&mut a, &mut b] {
            sessions.connect(peer_addr).expect("connect");
            let flight = answered_replies(sessions.on_app_data(
                peer_addr,
                &hex_bytes(CONNECT_REQUEST),
                CLOCK_MS,
            ));
            assert_eq!(flight.len(), 1);
            let registration = answered_replies(sessions.on_app_data(
                peer_addr,
                &hex_bytes(V3_REGISTRATION),
                CLOCK_MS + 100,
            ));
            assert_eq!(registration.len(), 2);
        }

        // Both peers start seeded from the shared spawn wire position. Only A
        // receives a movement observation, drained by the world tick; B keeps
        // its seed untouched.
        let b_seed = b.by_peer[&peer_addr].movement.position();
        assert!(b_seed.is_some(), "both peers are seeded from the spawn");
        let ready = a.observe_inputs(peer_addr, &[movement_record(9341.434, 2790.1025)], 1000);
        assert_eq!(ready.len(), 1);
        let mut stats = crate::tick::TickStats::new();
        let disconnected = crate::tick::world_tick(0, 0, &mut stats, &mut a, 1000, 1000, None);
        assert!(disconnected.is_empty());
        assert!(a.by_peer[&peer_addr].movement.position().is_some());
        assert_eq!(b.by_peer[&peer_addr].movement.position(), b_seed);
        assert_eq!(a.by_peer[&peer_addr].movement.samples(), 1);
        let a_id = a.by_peer[&peer_addr].id;
        assert_eq!(a.world_state().len(), 1);
        assert!(
            a.world_state()
                .peer(a_id)
                .is_some_and(|view| view.samples == 1 && view.violations == 0)
        );
        let b_id = b.by_peer[&peer_addr].id;
        assert_eq!(b.world_state().len(), 1);
        assert!(
            b.world_state()
                .peer(b_id)
                .is_some_and(|view| view.position == b_seed && view.samples == 0)
        );

        let now = CLOCK_MS + 500;
        assert_eq!(a.wait_ms(now), b.wait_ms(now));
        let tracked = |sessions: &Sessions| {
            sessions.by_peer[&peer_addr]
                .session
                .tracked_objectives()
                .map(collect_objectives)
        };
        assert_eq!(tracked(&a), tracked(&b));
        assert_eq!(
            a.answer_time(peer_addr, 0x1111, 123_456_789, now)
                .expect("time reply A"),
            b.answer_time(peer_addr, 0x1111, 123_456_789, now)
                .expect("time reply B")
        );
        let out_a = answered_replies(a.on_app_data(peer_addr, &hex_bytes(CONNECT_REQUEST), now));
        let out_b = answered_replies(b.on_app_data(peer_addr, &hex_bytes(CONNECT_REQUEST), now));
        assert_eq!(out_a, out_b, "ACK/reply bytes unchanged by movement drain");

        let pumped_a = format!("{:?}", a.pump(now));
        let pumped_b = format!("{:?}", b.pump(now));
        assert_eq!(pumped_a, pumped_b, "ladder/pump pacing bytes unchanged");
        assert_ne!(pumped_a, "[]", "the ladder was armed for both peers");
    }

    #[test]
    fn connect_seeds_each_peer_from_spawn_wire_and_walk_a1_stays_plausible() {
        let ladder = post_v3_ladder(None).expect("ladder loads");
        let seed = ladder
            .spawn_position_wire()
            .expect("spawn position readable");
        assert_close(seed.x, 9341.441, 2e-3);
        assert_close(seed.y, 2790.1104, 2e-3);
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let peer_a = peer(27_031);
        let peer_b = peer(27_032);
        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");
        for peer_addr in [peer_a, peer_b] {
            let movement = &sessions.by_peer[&peer_addr].movement;
            assert_eq!(movement.position(), Some(seed));
            assert_eq!(movement.authority(), everfall_world::Authority::Held);
            assert_eq!(movement.violations(), 0);
        }

        let mut stats = crate::tick::TickStats::new();
        let clock = CLOCK_MS + 500;
        let start_x = 9341.434_f32;
        let start_y = 2790.1025_f32;
        let end_x = 9351.501_f32;
        let end_y = 2769.4297_f32;
        for i in 0..=90_u32 {
            let fraction = f64::from(i) / 90.0;
            let x =
                (f64::from(start_x) + (f64::from(end_x) - f64::from(start_x)) * fraction) as f32;
            let y =
                (f64::from(start_y) + (f64::from(end_y) - f64::from(start_y)) * fraction) as f32;
            let at_ms = u64::from(i) * 50;
            sessions.observe_inputs(peer_a, &[movement_record(x, y)], at_ms);
            let disconnected = crate::tick::world_tick(
                u64::from(i),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                None,
            );
            assert!(disconnected.is_empty());
        }
        let a = &sessions.by_peer[&peer_a].movement;
        assert_eq!(a.violations(), 0);
        assert_eq!(a.authority(), everfall_world::Authority::Client);
        let a_position = a.position().expect("A position");
        assert_close(a_position.x, end_x, 1e-3);
        assert_close(a_position.y, end_y, 1e-3);

        // B's first claim is a 900 u teleport from its own seed: refused, seed
        // retained and counted, while A is untouched.
        sessions.observe_inputs(peer_b, &[movement_record(seed.x, seed.y + 900.0)], 0);
        let disconnected =
            crate::tick::world_tick(100, 0, &mut stats, &mut sessions, 0, clock, None);
        assert!(disconnected.is_empty());
        let b = &sessions.by_peer[&peer_b].movement;
        assert_eq!(b.violations(), 1);
        assert_eq!(b.position(), Some(seed));
        assert_eq!(b.authority(), everfall_world::Authority::Held);
        let a = &sessions.by_peer[&peer_a].movement;
        assert_eq!(a.violations(), 0);
        assert_eq!(a.position(), Some(a_position));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one deterministic scenario walks freeze, recovery, re-freeze and disconnect across two peers"
    )]
    fn world_tick_pauses_resumes_and_disconnects_only_the_offender() {
        let ladder = post_v3_ladder(None).expect("ladder loads");
        let seed = ladder
            .spawn_position_wire()
            .expect("spawn position readable");
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let healthy = peer(27_040);
        let offender = peer(27_041);
        sessions.connect(healthy).expect("connect healthy");
        sessions.connect(offender).expect("connect offender");
        for peer_addr in [healthy, offender] {
            let flight = answered_replies(sessions.on_app_data(
                peer_addr,
                &hex_bytes(CONNECT_REQUEST),
                CLOCK_MS,
            ));
            assert_eq!(flight.len(), 1);
            let registration = answered_replies(sessions.on_app_data(
                peer_addr,
                &hex_bytes(V3_REGISTRATION),
                CLOCK_MS + 100,
            ));
            assert_eq!(registration.len(), 2);
        }
        let clock = CLOCK_MS + 500;
        let mut stats = crate::tick::TickStats::new();

        // Healthy peer walks the real A1 trajectory: position advances, stream flows.
        let start_x = 9341.434_f32;
        let start_y = 2790.1025_f32;
        let end_x = 9351.501_f32;
        let end_y = 2769.4297_f32;
        for i in 0..=90_u32 {
            let fraction = f64::from(i) / 90.0;
            let x =
                (f64::from(start_x) + (f64::from(end_x) - f64::from(start_x)) * fraction) as f32;
            let y =
                (f64::from(start_y) + (f64::from(end_y) - f64::from(start_y)) * fraction) as f32;
            let at_ms = u64::from(i) * 50;
            sessions.observe_inputs(healthy, &[movement_record(x, y)], at_ms);
            let disconnected = crate::tick::world_tick(
                u64::from(i),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                None,
            );
            assert!(disconnected.is_empty());
        }
        let a_position = sessions.by_peer[&healthy]
            .movement
            .position()
            .expect("healthy position");
        assert_eq!(sessions.by_peer[&healthy].movement.violations(), 0);
        assert_close(a_position.x, end_x, 1e-3);
        assert_close(a_position.y, end_y, 1e-3);
        assert!(sessions.by_peer[&healthy].movement.stream_should_flow());
        assert!(!sessions.by_peer[&healthy].session.is_player_state_paused());

        // Offender starts at the seed, then claims 1 u every 50 ms (20 u/s > 12):
        // five speed violations freeze its policy and pause its RepSession stream.
        sessions.observe_inputs(offender, &[movement_record(seed.x, seed.y)], 5000);
        let disconnected =
            crate::tick::world_tick(200, 0, &mut stats, &mut sessions, 5000, clock, None);
        assert!(disconnected.is_empty());
        for i in 1..=5_u32 {
            let at_ms = 5000 + u64::from(i) * 50;
            let x = (f64::from(seed.x) + f64::from(i)) as f32;
            sessions.observe_inputs(offender, &[movement_record(x, seed.y)], at_ms);
            let disconnected = crate::tick::world_tick(
                200 + u64::from(i),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                None,
            );
            assert!(disconnected.is_empty());
        }
        let b = &sessions.by_peer[&offender].movement;
        assert_eq!(b.violations(), 5);
        assert_eq!(
            b.last_action(),
            Some(everfall_world::CorrectionAction::Freeze)
        );
        assert!(!b.stream_should_flow());
        assert_eq!(b.position(), Some(seed));
        assert!(sessions.by_peer[&offender].session.is_player_state_paused());
        assert!(sessions.by_peer[&healthy].movement.stream_should_flow());
        assert!(!sessions.by_peer[&healthy].session.is_player_state_paused());

        // After a 600 ms gap the window is clear: three plausible claims near
        // the held position recover the stream on the third one.
        for step in 0..3_u32 {
            let at_ms = 6000 + u64::from(step) * 50;
            let x = (f64::from(seed.x) + f64::from(step) * 0.05) as f32;
            sessions.observe_inputs(offender, &[movement_record(x, seed.y)], at_ms);
            let disconnected = crate::tick::world_tick(
                210 + u64::from(step),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                None,
            );
            assert!(disconnected.is_empty());
            if step < 2 {
                assert!(sessions.by_peer[&offender].session.is_player_state_paused());
            }
        }
        let b = &sessions.by_peer[&offender].movement;
        assert_eq!(
            b.last_action(),
            Some(everfall_world::CorrectionAction::Accept)
        );
        assert!(b.stream_should_flow());
        assert_eq!(b.violations(), 5);
        assert!(!sessions.by_peer[&offender].session.is_player_state_paused());

        // Continue at +1 u / 50 ms from the held recovery position: two samples
        // are still within the 12 u/s window, then 15 rejections reach the
        // 20-violation Disconnect threshold.
        let mut disconnected_peers = Vec::new();
        for step in 1..=17_u32 {
            let at_ms = 6100 + u64::from(step) * 50;
            let x = (f64::from(seed.x) + 0.1 + f64::from(step)) as f32;
            sessions.observe_inputs(offender, &[movement_record(x, seed.y)], at_ms);
            let disconnected = crate::tick::world_tick(
                220 + u64::from(step),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                None,
            );
            if !disconnected.is_empty() {
                disconnected_peers = disconnected;
                assert_eq!(at_ms, 6100 + 17 * 50, "Disconnect lands on violation 20");
            }
        }
        assert_eq!(disconnected_peers, vec![offender]);
        assert!(!sessions.by_peer.contains_key(&offender));
        assert!(
            sessions.by_peer.contains_key(&healthy),
            "healthy peer stays"
        );
        assert_eq!(
            sessions.by_peer[&healthy].movement.position(),
            Some(a_position),
            "healthy position untouched by retirement"
        );
        assert_eq!(sessions.by_peer[&healthy].movement.violations(), 0);
        assert!(sessions.by_peer[&healthy].movement.stream_should_flow());
        assert!(!sessions.by_peer[&healthy].session.is_player_state_paused());
        // Pumping after retirement produces datagrams only for the healthy peer.
        let pumped = sessions.pump(CLOCK_MS + 2_300);
        assert!(!pumped.is_empty());
        assert!(pumped.iter().all(|action| match action {
            Pumped::Ladder { peer, .. }
            | Pumped::Resend { peer, .. }
            | Pumped::LadderError { peer, .. }
            | Pumped::ResendError { peer, .. } => *peer == healthy,
        }));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one deterministic scenario walks force activation, Hold/Freeze, release and 3-claim recovery"
    )]
    fn movement_force_freezes_stream_and_release_recovers_after_three_claims() {
        let ladder = post_v3_ladder(None).expect("ladder loads");
        let seed = ladder
            .spawn_position_wire()
            .expect("spawn position readable");
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let peer_addr = peer(27_060);
        sessions.connect(peer_addr).expect("connect");
        let flight = answered_replies(sessions.on_app_data(
            peer_addr,
            &hex_bytes(CONNECT_REQUEST),
            CLOCK_MS,
        ));
        assert_eq!(flight.len(), 1);
        let registration = answered_replies(sessions.on_app_data(
            peer_addr,
            &hex_bytes(V3_REGISTRATION),
            CLOCK_MS + 100,
        ));
        assert_eq!(registration.len(), 2);
        let clock = CLOCK_MS + 500;
        let mut stats = crate::tick::TickStats::new();
        let forced_point = everfall_world::PlanarPoint::new(9400.5, 2700.25);
        let forced = MovementForce::global(forced_point);

        let disconnected =
            crate::tick::world_tick(0, 0, &mut stats, &mut sessions, 0, clock, Some(forced));
        assert!(disconnected.is_empty());
        assert_eq!(
            sessions.by_peer[&peer_addr].movement.position(),
            Some(forced_point)
        );

        for i in 1..=5_u32 {
            let at_ms = u64::from(i) * 50;
            sessions.observe_inputs(peer_addr, &[movement_record(9341.434, 2790.1025)], at_ms);
            let disconnected = crate::tick::world_tick(
                u64::from(i),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                Some(forced),
            );
            assert!(disconnected.is_empty());
            if i < 5 {
                assert!(sessions.by_peer[&peer_addr].movement.stream_should_flow());
                assert!(
                    !sessions.by_peer[&peer_addr]
                        .session
                        .is_player_state_paused()
                );
            }
        }
        let moved = &sessions.by_peer[&peer_addr].movement;
        assert_eq!(moved.violations(), 5);
        assert_eq!(
            moved.last_action(),
            Some(everfall_world::CorrectionAction::Freeze)
        );
        assert!(!moved.stream_should_flow());
        assert_eq!(moved.position(), Some(forced_point));
        assert!(
            sessions.by_peer[&peer_addr]
                .session
                .is_player_state_paused()
        );

        let disconnected =
            crate::tick::world_tick(100, 0, &mut stats, &mut sessions, 6000, clock, None);
        assert!(disconnected.is_empty());
        assert_eq!(sessions.by_peer[&peer_addr].movement.position(), Some(seed));
        assert!(
            sessions.by_peer[&peer_addr]
                .session
                .is_player_state_paused()
        );

        for step in 0..3_u32 {
            let at_ms = 6050 + u64::from(step) * 50;
            let x = (f64::from(seed.x) + f64::from(step) * 0.05) as f32;
            sessions.observe_inputs(peer_addr, &[movement_record(x, seed.y)], at_ms);
            let disconnected = crate::tick::world_tick(
                101 + u64::from(step),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                None,
            );
            assert!(disconnected.is_empty());
            if step < 2 {
                assert!(
                    sessions.by_peer[&peer_addr]
                        .session
                        .is_player_state_paused()
                );
            }
        }
        let moved = &sessions.by_peer[&peer_addr].movement;
        assert_eq!(moved.violations(), 5);
        assert_eq!(
            moved.last_action(),
            Some(everfall_world::CorrectionAction::Accept)
        );
        assert!(moved.stream_should_flow());
        assert!(
            !sessions.by_peer[&peer_addr]
                .session
                .is_player_state_paused()
        );
        assert_eq!(moved.authority(), everfall_world::Authority::Client);
    }

    #[test]
    fn movement_force_off_skips_peer_work_without_changing_state() {
        let ladder = post_v3_ladder(None).expect("ladder loads");
        let seed = ladder
            .spawn_position_wire()
            .expect("spawn position readable");
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let peer_a = peer(27_070);
        let peer_b = peer(27_071);
        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");
        sessions.observe_inputs(peer_a, &[movement_record(seed.x, seed.y)], 0);
        let _ = sessions.drain_movement(0, 0);
        let a_position = sessions.by_peer[&peer_a].movement.position();
        let b_position = sessions.by_peer[&peer_b].movement.position();
        assert!(!sessions.force_engaged);

        assert!(sessions.apply_movement_force(None).is_empty());
        assert!(!sessions.force_engaged);
        assert_eq!(sessions.by_peer[&peer_a].movement.position(), a_position);
        assert_eq!(sessions.by_peer[&peer_b].movement.position(), b_position);
        assert_eq!(sessions.by_peer.len(), 2);
        assert!(sessions.by_peer.contains_key(&peer_a));
        assert!(sessions.by_peer.contains_key(&peer_b));

        let forced = MovementForce::global(everfall_world::PlanarPoint::new(9400.5, 2700.25));
        assert_eq!(sessions.apply_movement_force(Some(forced)).len(), 2);
        assert!(sessions.force_engaged);
        assert_eq!(sessions.apply_movement_force(None).len(), 2);
        assert!(!sessions.force_engaged);
        assert_eq!(sessions.by_peer[&peer_a].movement.position(), a_position);
        assert_eq!(sessions.by_peer[&peer_b].movement.position(), b_position);
        assert!(sessions.apply_movement_force(None).is_empty());
        assert_eq!(sessions.by_peer.len(), 2);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one deterministic 2-peer scenario checks selected freeze, healthy isolation and selective release"
    )]
    fn peer_scoped_movement_force_freezes_only_selected_peer_and_release_spares_healthy() {
        let actor_a = [0x11_u8; 16];
        let actor_b = [0x22_u8; 16];
        let ladder_a = post_v3_ladder(Some(actor_a)).expect("ladder A loads");
        let ladder_b = post_v3_ladder(Some(actor_b)).expect("ladder B loads");
        let seed = ladder_a
            .spawn_position_wire()
            .expect("spawn position readable");
        assert_eq!(ladder_b.spawn_position_wire(), Some(seed));
        let trial = TrialConfig {
            actors: vec![actor_a, actor_b],
            catalog: Vec::new(),
        };
        let mut sessions = Sessions::new(
            trial,
            vec![(actor_a, Some(ladder_a)), (actor_b, Some(ladder_b))],
        );
        let healthy = peer(27_000);
        let offender = peer(27_001);
        sessions.connect(healthy).expect("connect healthy");
        sessions.connect(offender).expect("connect offender");
        assert_eq!(sessions.peer_actor(healthy), Some(actor_a));
        assert_eq!(sessions.peer_actor(offender), Some(actor_b));
        let clock = CLOCK_MS + 500;
        let mut stats = crate::tick::TickStats::new();
        let forced_point = everfall_world::PlanarPoint::new(9400.5, 2700.25);
        let force = MovementForce::for_peer(offender, forced_point);

        let disconnected =
            crate::tick::world_tick(0, 0, &mut stats, &mut sessions, 0, clock, Some(force));
        assert!(disconnected.is_empty());
        assert_eq!(sessions.forced_peers.len(), 1);
        assert!(sessions.forced_peers.contains(&offender));
        assert!(!sessions.by_peer[&healthy].movement.is_force_active());
        assert_eq!(sessions.by_peer[&healthy].movement.position(), Some(seed));
        assert_eq!(
            sessions.by_peer[&offender].movement.position(),
            Some(forced_point)
        );
        assert!(sessions.by_peer[&offender].movement.is_force_active());

        let start_x = 9341.434_f32;
        let start_y = 2790.1025_f32;
        let end_x = 9351.501_f32;
        let end_y = 2769.4297_f32;
        for i in 0..=90_u32 {
            let fraction = f64::from(i) / 90.0;
            let x =
                (f64::from(start_x) + (f64::from(end_x) - f64::from(start_x)) * fraction) as f32;
            let y =
                (f64::from(start_y) + (f64::from(end_y) - f64::from(start_y)) * fraction) as f32;
            let at_ms = u64::from(i) * 50;
            sessions.observe_inputs(healthy, &[movement_record(x, y)], at_ms);
            let disconnected = crate::tick::world_tick(
                u64::from(i),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                Some(force),
            );
            assert!(disconnected.is_empty());
        }
        let healthy_position = sessions.by_peer[&healthy]
            .movement
            .position()
            .expect("healthy position");
        assert_eq!(sessions.by_peer[&healthy].movement.violations(), 0);
        assert!(sessions.by_peer[&healthy].movement.stream_should_flow());
        assert!(!sessions.by_peer[&healthy].session.is_player_state_paused());
        assert!(
            (f64::from(healthy_position.x) - f64::from(end_x)).abs() < 1e-3
                && (f64::from(healthy_position.y) - f64::from(end_y)).abs() < 1e-3
        );

        for i in 1..=5_u32 {
            let at_ms = 5000 + u64::from(i) * 50;
            sessions.observe_inputs(offender, &[movement_record(9341.434, 2790.1025)], at_ms);
            let disconnected = crate::tick::world_tick(
                200 + u64::from(i),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                Some(force),
            );
            assert!(disconnected.is_empty());
        }
        let offender_state = &sessions.by_peer[&offender].movement;
        assert_eq!(offender_state.violations(), 5);
        assert_eq!(
            offender_state.last_action(),
            Some(everfall_world::CorrectionAction::Freeze)
        );
        assert!(!offender_state.stream_should_flow());
        assert_eq!(offender_state.position(), Some(forced_point));
        assert!(sessions.by_peer[&offender].session.is_player_state_paused());
        assert_eq!(sessions.by_peer[&healthy].movement.violations(), 0);
        assert!(sessions.by_peer[&healthy].movement.stream_should_flow());
        assert!(!sessions.by_peer[&healthy].session.is_player_state_paused());
        assert_eq!(
            sessions.by_peer[&healthy].movement.position(),
            Some(healthy_position)
        );

        let disconnected =
            crate::tick::world_tick(300, 0, &mut stats, &mut sessions, 6000, clock, None);
        assert!(disconnected.is_empty());
        assert!(sessions.forced_peers.is_empty());
        assert!(!sessions.force_engaged);
        assert_eq!(sessions.by_peer[&offender].movement.position(), Some(seed));
        assert!(!sessions.by_peer[&offender].movement.is_force_active());
        assert!(sessions.by_peer[&offender].session.is_player_state_paused());
        assert_eq!(
            sessions.by_peer[&healthy].movement.position(),
            Some(healthy_position)
        );
        assert!(!sessions.by_peer[&healthy].movement.is_force_active());
        assert!(sessions.by_peer[&healthy].movement.stream_should_flow());
        assert!(!sessions.by_peer[&healthy].session.is_player_state_paused());
    }

    #[test]
    fn movement_force_selector_switch_and_global_form_apply_only_to_targets() {
        let ladder = post_v3_ladder(None).expect("ladder loads");
        let seed = ladder
            .spawn_position_wire()
            .expect("spawn position readable");
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let peer_a = peer(27_080);
        let peer_b = peer(27_081);
        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");
        let point_b = everfall_world::PlanarPoint::new(9400.5, 2700.25);
        let point_a = everfall_world::PlanarPoint::new(9500.75, 2650.5);
        let point_global = everfall_world::PlanarPoint::new(9300.25, 2750.5);

        let forced_b = MovementForce::for_peer(peer_b, point_b);
        let events = sessions.apply_movement_force(Some(forced_b));
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].0, peer_b);
        assert_eq!(sessions.forced_peers.len(), 1);
        assert!(sessions.forced_peers.contains(&peer_b));
        assert_eq!(sessions.by_peer[&peer_b].movement.position(), Some(point_b));
        assert!(!sessions.by_peer[&peer_a].movement.is_force_active());
        assert_eq!(sessions.by_peer[&peer_a].movement.position(), Some(seed));

        // Switching the selector B -> A releases B and forces A only.
        let forced_a = MovementForce::for_peer(peer_a, point_a);
        let events = sessions.apply_movement_force(Some(forced_a));
        assert_eq!(events.len(), 2);
        assert!(events.iter().any(|(peer, line)| {
            *peer == peer_b && line.starts_with("movement-force-released:")
        }));
        assert!(
            events
                .iter()
                .any(|(peer, line)| { *peer == peer_a && line.starts_with("movement-forced:") })
        );
        assert_eq!(
            sessions.forced_peers.iter().copied().collect::<Vec<_>>(),
            vec![peer_a]
        );
        assert!(!sessions.by_peer[&peer_b].movement.is_force_active());
        assert_eq!(sessions.by_peer[&peer_b].movement.position(), Some(seed));
        assert!(sessions.by_peer[&peer_a].movement.is_force_active());
        assert_eq!(sessions.by_peer[&peer_a].movement.position(), Some(point_a));

        // The global form forces both.
        let global = MovementForce::global(point_global);
        let events = sessions.apply_movement_force(Some(global));
        assert_eq!(events.len(), 2);
        assert_eq!(sessions.forced_peers.len(), 2);
        assert_eq!(
            sessions.by_peer[&peer_a].movement.position(),
            Some(point_global)
        );
        assert_eq!(
            sessions.by_peer[&peer_b].movement.position(),
            Some(point_global)
        );
        assert!(sessions.force_engaged);

        // Removing releases both; a repeated off call is inert.
        let events = sessions.apply_movement_force(None);
        assert_eq!(events.len(), 2);
        assert!(
            events
                .iter()
                .all(|(_, line)| line.starts_with("movement-force-released:"))
        );
        assert!(sessions.forced_peers.is_empty());
        assert!(!sessions.force_engaged);
        assert_eq!(sessions.by_peer[&peer_a].movement.position(), Some(seed));
        assert_eq!(sessions.by_peer[&peer_b].movement.position(), Some(seed));
        assert!(sessions.apply_movement_force(None).is_empty());

        // A selector naming a disconnected peer leaves both healthy peers alone.
        let missing = MovementForce::for_peer(peer(27_999), point_a);
        assert!(sessions.apply_movement_force(Some(missing)).is_empty());
        assert!(sessions.forced_peers.is_empty());
        assert!(!sessions.force_engaged);
        assert_eq!(sessions.by_peer[&peer_a].movement.position(), Some(seed));
    }

    #[test]
    fn world_state_tracks_two_peers_independently_through_world_tick() {
        let ladder = post_v3_ladder(None).expect("ladder loads");
        let seed = ladder
            .spawn_position_wire()
            .expect("spawn position readable");
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let peer_a = peer(27_090);
        let peer_b = peer(27_091);
        sessions.connect(peer_a).expect("connect A");
        sessions.connect(peer_b).expect("connect B");
        let id_a = sessions.by_peer[&peer_a].id;
        let id_b = sessions.by_peer[&peer_b].id;
        assert_ne!(id_a, id_b);
        assert_eq!(sessions.world_state().len(), 2);
        let initial = *sessions.world_state().peer(id_a).expect("initial A view");
        assert_eq!(initial.position, Some(seed));
        assert_eq!(initial.authority, everfall_world::Authority::Held);
        assert!(!initial.frozen);
        assert_eq!(
            (
                initial.violations,
                initial.samples,
                initial.adopted,
                initial.held
            ),
            (0, 0, 0, 0)
        );
        assert_eq!(sessions.world_state().peer(id_b), Some(&initial));

        let mut stats = crate::tick::TickStats::new();
        let clock = CLOCK_MS + 500;
        for i in 0..=90_u32 {
            let (x, y) = a1_claim(i);
            let at_ms = u64::from(i) * 50;
            sessions.observe_inputs(peer_a, &[movement_record(x, y)], at_ms);
            let disconnected = crate::tick::world_tick(
                u64::from(i),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                None,
            );
            assert!(disconnected.is_empty());
        }
        let (end_x, end_y) = a1_claim(90);
        let view_a = *sessions.world_state().peer(id_a).expect("A view");
        let position_a = view_a.position.expect("A position");
        assert_close(position_a.x, end_x, 1e-3);
        assert_close(position_a.y, end_y, 1e-3);
        assert_eq!(view_a.authority, everfall_world::Authority::Client);
        assert!(!view_a.frozen);
        assert_eq!(view_a.violations, 0);
        assert_eq!(view_a.samples, 91);
        assert_eq!(view_a.adopted, 91);
        assert_eq!(view_a.held, 0);
        let view_b = *sessions.world_state().peer(id_b).expect("B view");
        assert_eq!(view_b.position, Some(seed));
        assert_eq!(view_b.authority, everfall_world::Authority::Held);
        assert_eq!(view_b.samples, 0);
        assert_eq!(view_b.violations, 0);

        // B walks; A's view stays byte-identical.
        for i in 0..=90_u32 {
            let (x, y) = a1_claim(i);
            let at_ms = 5000 + u64::from(i) * 50;
            sessions.observe_inputs(peer_b, &[movement_record(x, y)], at_ms);
            let disconnected = crate::tick::world_tick(
                200 + u64::from(i),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                None,
            );
            assert!(disconnected.is_empty());
        }
        let view_b = *sessions.world_state().peer(id_b).expect("B final view");
        let position_b = view_b.position.expect("B position");
        assert_close(position_b.x, end_x, 1e-3);
        assert_close(position_b.y, end_y, 1e-3);
        assert_eq!(view_b.samples, 91);
        assert_eq!(view_b.violations, 0);
        assert_eq!(
            sessions.world_state().peer(id_a),
            Some(&view_a),
            "B moving does not touch A's view"
        );

        assert!(sessions.remove(peer_a));
        assert_eq!(sessions.world_state().len(), 1);
        assert_eq!(sessions.world_state().peer(id_a), None);
        assert_eq!(sessions.world_state().peer(id_b), Some(&view_b));
        assert!(sessions.remove(peer_b));
        assert!(sessions.world_state().is_empty());
        assert_eq!(sessions.world_state().peers().count(), 0);
    }

    #[test]
    fn world_state_freeze_and_disconnect_touch_only_the_offender() {
        let ladder = post_v3_ladder(None).expect("ladder loads");
        let seed = ladder
            .spawn_position_wire()
            .expect("spawn position readable");
        let mut sessions = sessions_with_single_ladder(TrialConfig::default(), Some(ladder));
        let healthy = peer(27_092);
        let offender = peer(27_093);
        sessions.connect(healthy).expect("connect healthy");
        sessions.connect(offender).expect("connect offender");
        let healthy_id = sessions.by_peer[&healthy].id;
        let offender_id = sessions.by_peer[&offender].id;
        let healthy_view = *sessions
            .world_state()
            .peer(healthy_id)
            .expect("healthy view");
        assert_eq!(healthy_view.position, Some(seed));

        let clock = CLOCK_MS + 500;
        let mut stats = crate::tick::TickStats::new();
        let forced_point = everfall_world::PlanarPoint::new(9400.5, 2700.25);
        let force = MovementForce::for_peer(offender, forced_point);
        let disconnected =
            crate::tick::world_tick(0, 0, &mut stats, &mut sessions, 0, clock, Some(force));
        assert!(disconnected.is_empty());
        assert_eq!(
            sessions
                .world_state()
                .peer(offender_id)
                .expect("offender")
                .position,
            Some(forced_point)
        );
        assert_eq!(
            sessions.world_state().peer(healthy_id).expect("healthy"),
            &healthy_view
        );

        let mut disconnected_peers = Vec::new();
        for i in 1..=20_u32 {
            let at_ms = 1000 + u64::from(i) * 50;
            sessions.observe_inputs(offender, &[movement_record(9341.434, 2790.1025)], at_ms);
            let disconnected = crate::tick::world_tick(
                u64::from(i),
                0,
                &mut stats,
                &mut sessions,
                at_ms,
                clock,
                Some(force),
            );
            if !disconnected.is_empty() {
                assert_eq!(i, 20, "disconnect lands on violation 20");
                assert_eq!(disconnected, vec![offender]);
                disconnected_peers = disconnected;
            }
            if i == 5 {
                let view = *sessions
                    .world_state()
                    .peer(offender_id)
                    .expect("offender view");
                assert!(view.frozen);
                assert_eq!(view.violations, 5);
                assert_eq!(view.samples, 5);
                assert_eq!(view.adopted, 0);
                assert_eq!(view.held, 5);
                assert_eq!(view.position, Some(forced_point));
                assert_eq!(
                    sessions.world_state().peer(healthy_id),
                    Some(&healthy_view),
                    "healthy view untouched at offender Freeze"
                );
            }
        }
        assert_eq!(disconnected_peers, vec![offender]);
        assert_eq!(sessions.world_state().len(), 1);
        assert_eq!(sessions.world_state().peer(offender_id), None);
        assert_eq!(sessions.world_state().peer(healthy_id), Some(&healthy_view));
        assert!(!sessions.by_peer.contains_key(&offender));
        assert!(sessions.by_peer.contains_key(&healthy));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one scenario pins actor rotation, independent journals and 0x5b2 GUID/word authorization across peers"
    )]
    fn sessions_assign_actors_in_order_with_independent_journals_and_tracking_auth() {
        let actor_a: [u8; 16] = [
            0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
            0xee, 0xff,
        ];
        let actor_b: [u8; 16] = [
            0xff, 0xee, 0xdd, 0xcc, 0xbb, 0xaa, 0x99, 0x88, 0x77, 0x66, 0x55, 0x44, 0x33, 0x22,
            0x11, 0x00,
        ];
        let old_actor: [u8; 16] = [
            0x1a, 0x95, 0x4a, 0xbc, 0x4b, 0x31, 0x85, 0xbf, 0xbe, 0x37, 0xc3, 0xd8, 0x59, 0x26,
            0x18, 0xe0,
        ];
        let trial = TrialConfig {
            actors: vec![actor_a, actor_b],
            catalog: vec![0xaa, 0xbb],
        };
        let ladder_a = post_v3_ladder(Some(actor_a)).expect("ladder A loads");
        let ladder_b = post_v3_ladder(Some(actor_b)).expect("ladder B loads");
        assert_eq!(ladder_a.actor_guid(), actor_a);
        assert_eq!(ladder_b.actor_guid(), actor_b);
        let mut sessions = Sessions::new(
            trial,
            vec![(actor_a, Some(ladder_a)), (actor_b, Some(ladder_b))],
        );
        let peer1 = peer(27_001);
        let peer2 = peer(27_002);
        let peer3 = peer(27_003);
        sessions.connect(peer1).expect("connect 1");
        sessions.connect(peer2).expect("connect 2");
        sessions.connect(peer3).expect("connect 3");
        assert_eq!(sessions.peer_actor(peer1), Some(actor_a));
        assert_eq!(sessions.peer_actor(peer2), Some(actor_b));
        assert_eq!(sessions.peer_actor(peer3), Some(actor_a), "cycles modulo");
        assert_eq!(sessions.peer_actor(peer(27_099)), None);

        for (peer_addr, actor) in [(peer1, actor_a), (peer2, actor_b), (peer3, actor_a)] {
            let session = &sessions.by_peer[&peer_addr].session;
            assert_eq!(session.actor_guid(), Some(actor));
            assert_eq!(session.actor_word(), Some(actor_word(actor)));
            let tracked: Vec<u64> = session
                .tracked_objectives()
                .map(collect_objectives)
                .expect("catalog seeded");
            assert_eq!(tracked, vec![0xaa, 0xbb]);
        }

        for peer_addr in [peer1, peer2, peer3] {
            let flight = answered_replies(sessions.on_app_data(
                peer_addr,
                &hex_bytes(CONNECT_REQUEST),
                CLOCK_MS,
            ));
            assert_eq!(flight.len(), 1);
            let registration = answered_replies(sessions.on_app_data(
                peer_addr,
                &hex_bytes(V3_REGISTRATION),
                CLOCK_MS + 100,
            ));
            assert_eq!(registration.len(), 2);
        }

        // 0x5b2 with GUID A / word A: accepted on peer1 (A), rejected on peer2 (B).
        let frame_a = tracking_datagram(
            10,
            10,
            &tracking_payload(actor_a, actor_word(actor_a), &[0xaa]),
        );
        let journal = tracking_journal(&mut sessions, peer1, &frame_a, CLOCK_MS + 200);
        assert!(
            matches!(journal.as_slice(), [Ok(_)]),
            "peer1 accepts GUID A/word A: {journal:?}"
        );
        let journal = tracking_journal(&mut sessions, peer2, &frame_a, CLOCK_MS + 200);
        assert!(
            matches!(
                journal.as_slice(),
                [Err(everfall_world::DispatchError::ActorMismatch)]
            ),
            "peer2 rejects GUID A/word A: {journal:?}"
        );
        // 0x5b2 with GUID B / word B: accepted on peer2, rejected on peer1.
        let frame_b = tracking_datagram(
            11,
            11,
            &tracking_payload(actor_b, actor_word(actor_b), &[0xbb]),
        );
        let journal = tracking_journal(&mut sessions, peer2, &frame_b, CLOCK_MS + 210);
        assert!(
            matches!(journal.as_slice(), [Ok(_)]),
            "peer2 accepts GUID B/word B: {journal:?}"
        );
        let journal = tracking_journal(&mut sessions, peer1, &frame_b, CLOCK_MS + 210);
        assert!(
            matches!(
                journal.as_slice(),
                [Err(everfall_world::DispatchError::ActorMismatch)]
            ),
            "peer1 rejects GUID B/word B: {journal:?}"
        );
        // The old captured GUID/word is rejected by both assigned actors.
        let old_frame = tracking_datagram(
            12,
            12,
            &tracking_payload(old_actor, 0xbf85_314b_bc4a_951a, &[]),
        );
        for peer_addr in [peer1, peer2] {
            let journal = tracking_journal(&mut sessions, peer_addr, &old_frame, CLOCK_MS + 220);
            assert!(
                matches!(
                    journal.as_slice(),
                    [Err(everfall_world::DispatchError::ActorMismatch)]
                ),
                "old captured GUID rejected on {peer_addr}: {journal:?}"
            );
        }
    }
}
