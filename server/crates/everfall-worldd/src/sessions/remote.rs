//! Which other actors each observer is near, and what changed for it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::net::SocketAddr;
use std::sync::Arc;

use crate::creature::TEST_CREATURE_ACTOR;
use everfall_world::{
    PeerId, PlanarPoint, Pose, REMOTE_ACTOR_LIMIT, RemoteActorChange, RemotePlayer,
};

use super::{PeerState, Sessions, feet_from_wire};

type Sources = BTreeMap<[u8; 16], Option<(PeerId, RemoteView)>>;

/// Steps of one player closer together than this wait for the world tick.
const SHARE_GAP_MS: u64 = 20;

/// One player as others see it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct RemoteView {
    position: PlanarPoint,
    height: f32,
    pose: Pose,
    /// The time all this belongs to. It moves on while the player stays the same.
    at_ms: u32,
}

fn actor_hex(actor: [u8; 16]) -> String {
    let mut out = String::with_capacity(32);
    for byte in actor {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct RemoteChanges {
    pub(crate) entered: usize,
    pub(crate) moved: usize,
    pub(crate) left: usize,
}

impl PeerState {
    /// Queue how `actor` looks now for this observer, with lines for the log.
    fn show(
        &mut self,
        actor: [u8; 16],
        view: RemoteView,
        player: &Arc<RemotePlayer>,
    ) -> Vec<String> {
        if self.session.character_id() == Some(player.character_id) {
            self.own_character_skips = self.own_character_skips.saturating_add(1);
            if !self.own_character_logged.insert(actor) {
                return Vec::new();
            }
            let actor = actor_hex(actor);
            return vec![format!(
                "remote-actor own-character actor={actor} count={}",
                self.own_character_skips
            )];
        }
        if !self.remote_views.contains_key(&actor) && self.remote_views.len() >= REMOTE_ACTOR_LIMIT
        {
            return Vec::new();
        }
        // Player-script action ids only apply to the humanoid remote-player slice; a creature slice
        // carries its own ActionList states.
        let (pose, invalid) = if player.slice_guid.is_some() {
            (view.pose, false)
        } else {
            view.pose.checked_action()
        };
        let mut action_lines = Vec::new();
        if invalid {
            self.invalid_action_poses = self.invalid_action_poses.saturating_add(1);
            action_lines.push(format!(
                "remote-actor invalid-action actor={} count={}",
                actor_hex(actor),
                self.invalid_action_poses
            ));
        }
        let view = RemoteView { pose, ..view };
        let previous = self.remote_views.insert(actor, view);
        // Each step of the player goes out, also of one who stands still: the client
        // plays others later the slower their states come, so a pause would change
        // how late the next movement is seen.
        if previous == Some(view) {
            return action_lines;
        }
        let RemoteView {
            position,
            height,
            pose,
            at_ms,
        } = view;
        self.session
            .queue_remote_change(RemoteActorChange::Present {
                actor,
                player: Arc::clone(player),
                position,
                height,
                pose,
                at_ms,
            });
        let place = format!("x={:.3} y={:.3} z={height:.3}", position.x, position.y);
        let Some(previous) = previous else {
            self.changes.entered += 1;
            let rejoined = !self.seen_actors.insert(actor);
            let actor = actor_hex(actor);
            let name = &player.name;
            let mut lines = action_lines;
            if rejoined {
                lines.push(format!("remote-actor rejoin actor={actor}"));
            }
            lines.push(format!(
                "remote-actor enter actor={actor} {place} name={name}"
            ));
            return lines;
        };
        let actor = actor_hex(actor);
        let mut lines = action_lines;
        if (previous.position, previous.height) != (position, height) {
            self.changes.moved += 1;
            lines.push(format!("remote-actor move actor={actor} {place}"));
        }
        if previous.pose.motion != pose.motion {
            let motion = pose.motion;
            lines.push(format!(
                "remote-actor motion actor={actor} motion={motion:?}"
            ));
        }
        lines
    }
}

impl Sessions {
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

    /// How others see this player now, if they can.
    fn view_of(&self, state: &PeerState) -> Option<RemoteView> {
        let body = state.body.as_ref().filter(|_| state.has_live_position())?;
        let point = self.world.peer(state.id)?.position?;
        Some(RemoteView {
            position: feet_from_wire(point),
            height: body.height(),
            pose: body.pose(),
            at_ms: body.at_ms(),
        })
    }

    /// What others can be shown of each actor, and who each of them is. An actor that two peers claim has no source.
    fn remote_sources(&self) -> (Sources, BTreeMap<[u8; 16], Arc<RemotePlayer>>) {
        let mut sources = BTreeMap::new();
        let mut players = BTreeMap::new();
        for state in self.by_peer.values() {
            if let Some(actor) = state.actor
                && let Some(player) = &state.player
                && let Some(view) = self.view_of(state)
            {
                players.insert(actor, Arc::clone(player));
                sources
                    .entry(actor)
                    .and_modify(|owner| *owner = None)
                    .or_insert(Some((state.id, view)));
            }
        }
        (sources, players)
    }

    /// Refresh the server's view for each observer after movement and removals.
    /// Two owners of one trial GUID cannot supply an unambiguous position.
    ///
    /// New entries, accepted moves, changes of pose and removals become
    /// per-observer `RemoteActorChange` items on that observer's REP session.
    /// Nothing is queued for a peer that stays as it was; a duplicate actor or
    /// self is never a remote source.
    pub(crate) fn refresh_remote_actors(&mut self, radius: f64) -> Vec<(SocketAddr, String)> {
        let mut queued_lines = Vec::new();
        let (sources, mut players) = self.remote_sources();
        let creature = self.creature.as_ref().map(|creature| {
            let view = RemoteView {
                position: creature.creature.position(),
                height: creature.height,
                pose: creature.pose,
                at_ms: creature.at_ms,
            };
            (TEST_CREATURE_ACTOR, view, Arc::clone(&creature.player))
        });
        if let Some((actor, _, player)) = &creature {
            players.insert(*actor, Arc::clone(player));
        }
        let mut desired = Vec::with_capacity(self.by_peer.len());
        for (&peer, state) in &self.by_peer {
            let mut views = BTreeMap::new();
            let own = state.actor.filter(
                |actor| matches!(sources.get(actor), Some(Some((id, _))) if *id == state.id),
            );
            if let Some(own) = own {
                for (&actor, &owner) in &sources {
                    let Some((id, view)) = owner else {
                        continue;
                    };
                    if actor != own && self.world.in_range(state.id, id, radius) {
                        views.insert(actor, view);
                    }
                }
            }
            if let Some((actor, view, _)) = &creature
                && state.has_live_position()
                && self
                    .world
                    .peer(state.id)
                    .and_then(|view| view.position)
                    .is_some_and(|wire| {
                        self.creature
                            .as_ref()
                            .is_some_and(|c| c.in_zone(feet_from_wire(wire), radius))
                    })
            {
                views.insert(*actor, *view);
            }
            desired.push((peer, views));
        }
        for (peer, views) in desired {
            let Some(state) = self.by_peer.get_mut(&peer) else {
                continue;
            };
            let gone: Vec<_> = state
                .remote_views
                .keys()
                .filter(|actor| !views.contains_key(*actor))
                .copied()
                .collect();
            for actor in gone {
                state.remote_views.remove(&actor);
                state.changes.left += 1;
                state
                    .session
                    .queue_remote_change(RemoteActorChange::Absent { actor });
                let actor = actor_hex(actor);
                queued_lines.push((peer, format!("remote-actor leave actor={actor}")));
            }
            for (&actor, &view) in &views {
                if let Some(player) = players.get(&actor) {
                    let lines = state.show(actor, view, player);
                    queued_lines.extend(lines.into_iter().map(|line| (peer, line)));
                }
            }
            let waiting = views
                .keys()
                .filter(|actor| {
                    players.contains_key(*actor) && !state.remote_views.contains_key(*actor)
                })
                .count();
            if waiting > 0 {
                if !state.remote_full_logged {
                    state.remote_full_logged = true;
                    queued_lines.push((
                        peer,
                        format!(
                            "remote-actor full shown={} waiting={waiting}",
                            state.remote_views.len()
                        ),
                    ));
                }
            } else {
                state.remote_full_logged = false;
            }
        }
        queued_lines
    }

    /// Take the step one player just sent and pass it to everyone who already sees them.
    ///
    /// It does not wait for the world tick. A client draws others as late as the longest
    /// recent gap between their states, and the tick makes even steps 40 and 60 ms apart.
    /// The tick still decides who sees whom and who has to go.
    ///
    /// A client that sends steps faster than they happen gets one per tick through here, so
    /// it cannot make the server flood the others.
    pub(crate) fn share_step(
        &mut self,
        peer: SocketAddr,
        now_ms: u64,
        clock_ms: u32,
    ) -> Vec<(SocketAddr, String)> {
        let Some(state) = self.by_peer.get_mut(&peer) else {
            return Vec::new();
        };
        if state
            .shared_at_ms
            .is_some_and(|last| now_ms.saturating_sub(last) < SHARE_GAP_MS)
        {
            return Vec::new();
        }
        state.shared_at_ms = Some(now_ms);
        let lines = self.drain_peer(peer, now_ms, clock_ms);
        let mut lines: Vec<_> = lines.into_iter().map(|line| (peer, line)).collect();
        let Some(state) = self.by_peer.get(&peer) else {
            return lines;
        };
        let (Some(actor), Some(player), Some(view)) =
            (state.actor, state.player.clone(), self.view_of(state))
        else {
            return lines;
        };
        for (&observer, state) in &mut self.by_peer {
            if state.remote_views.contains_key(&actor) {
                let shown = state.show(actor, view, &player);
                lines.extend(shown.into_iter().map(|line| (observer, line)));
            }
        }
        lines
    }

    pub(crate) fn nearby_counts(
        &self,
        radius: f64,
    ) -> impl Iterator<Item = (SocketAddr, usize, usize, &RemoteChanges)> + '_ {
        self.by_peer.iter().map(move |(&peer, state)| {
            (
                peer,
                self.nearby_actors(state, radius).len(),
                state.remote_views.len(),
                &state.changes,
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{
        CLOCK_MS, CONNECT_REQUEST, a1_claim, answered_replies, hex_bytes, peer, standing_record,
        v3_registration, walking_record,
    };
    use super::*;
    use crate::corpus::post_v3_ladder;
    use crate::sessions::TrialConfig;

    /// Whether `view` is where the player of `walking_record(x, y)` stands.
    fn stands_at(view: RemoteView, x: f32, y: f32) -> bool {
        let feet = feet_from_wire(PlanarPoint::new(x, y));
        let off = (view.position.x - feet.x).hypot(view.position.y - feet.y);
        off < 0.02 && (view.height - (87.5 - 1.66)).abs() < 0.01
    }

    /// The test's walk begins at full speed, which nobody can, so its first step falls short.
    fn near(view: RemoteView, x: f32, y: f32) -> bool {
        let feet = feet_from_wire(PlanarPoint::new(x, y));
        (view.position.x - feet.x).hypot(view.position.y - feet.y) < 0.25
    }

    fn register_review_peer(sessions: &mut Sessions, address: SocketAddr, instance: i64) {
        answered_replies(sessions.on_app_data(address, &hex_bytes(CONNECT_REQUEST), CLOCK_MS));
        let character = everfall_identity::character_for_instance(Some(instance));
        let _ = answered_replies(sessions.on_app_data(
            address,
            &v3_registration(&character),
            CLOCK_MS + 100,
        ));
    }

    #[test]
    fn duplicate_registration_shows_old_leave_before_new_enter() {
        let trial = TrialConfig {
            actors: vec![[1; 16], [2; 16], [3; 16]],
            catalog: vec![],
        };
        let mut sessions = Sessions::new(trial, Vec::new());
        let [observer, old, new] = [27001, 27002, 27003].map(peer);
        for peer_addr in [observer, old, new] {
            sessions.connect(peer_addr).expect("connect");
            sessions.observe_inputs(peer_addr, &[walking_record(0.0, 0.0)], 0, CLOCK_MS);
        }
        sessions.drain_movement(0, CLOCK_MS);
        register_review_peer(&mut sessions, observer, 1);
        register_review_peer(&mut sessions, old, 2);
        sessions.refresh_remote_actors(10.0);
        assert!(
            !sessions.by_peer[&observer].remote_views.is_empty(),
            "observer sees old before replacement"
        );
        // New peer registers the same character as old; old is removed at that V3.
        let character = everfall_identity::character_for_instance(Some(2));
        // Old sent its V3 at +100 ms; at +2000 ms it has been silent longer than 1.5 s.
        answered_replies(sessions.on_app_data(new, &v3_registration(&character), CLOCK_MS + 2_000));
        let lines = sessions.refresh_remote_actors(10.0);
        let observer_lines: Vec<&str> = lines
            .iter()
            .filter(|(peer, _)| *peer == observer)
            .map(|(_, line)| line.as_str())
            .collect();
        let leave = observer_lines
            .iter()
            .position(|line| line.starts_with("remote-actor leave "))
            .expect("old leaves");
        let enter = observer_lines
            .iter()
            .position(|line| line.starts_with("remote-actor enter "))
            .expect("new enters");
        assert!(leave < enter, "leave before enter: {observer_lines:?}");
        assert_eq!(
            sessions.by_peer[&observer].session.pending_remote_len(),
            2,
            "old removal and new presence queued in leave-then-enter order"
        );
    }

    #[test]
    fn own_character_remote_is_skipped_and_counted() {
        let trial = TrialConfig {
            actors: vec![[1; 16], [2; 16]],
            catalog: vec![],
        };
        let mut sessions = Sessions::new(trial, Vec::new());
        let observer = peer(27001);
        sessions.connect(observer).expect("connect");
        register_review_peer(&mut sessions, observer, 1);
        let own = sessions.by_peer[&observer]
            .session
            .character_id()
            .expect("own character");
        let actor = [0xaa; 16];
        let player = Arc::new(RemotePlayer {
            character_id: own,
            name: "Observer".to_owned(),
            outfit: None,
            slice_guid: None,
            vitals: None,
        });
        let view = RemoteView {
            position: PlanarPoint::new(9343.642, 2786.733),
            height: 87.5,
            pose: Pose::standing(test_look(), 0),
            at_ms: CLOCK_MS,
        };
        let first = sessions
            .by_peer
            .get_mut(&observer)
            .unwrap()
            .show(actor, view, &player);
        assert_eq!(
            first,
            vec![
                "remote-actor own-character actor=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa count=1"
                    .to_owned()
            ]
        );
        assert!(
            !sessions.by_peer[&observer]
                .remote_views
                .contains_key(&actor)
        );
        assert_eq!(sessions.by_peer[&observer].session.pending_remote_len(), 0);
        let second = sessions
            .by_peer
            .get_mut(&observer)
            .unwrap()
            .show(actor, view, &player);
        assert_eq!(second, Vec::<String>::new());
        assert_eq!(sessions.by_peer[&observer].own_character_skips, 2);
        assert_eq!(
            sessions.by_peer[&observer].own_character_logged.len(),
            1,
            "one log line per observer/actor pair"
        );
        assert!(sessions.remove(observer));
    }

    fn test_look() -> everfall_world::Look {
        everfall_world::Look {
            yaw: 0.0,
            pitch: 0.0,
        }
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
        sessions.observe_inputs(a, &[walking_record(0.0, 0.0)], 0, CLOCK_MS);
        sessions.observe_inputs(b, &[walking_record(1.0, 0.0)], 0, CLOCK_MS);
        sessions.drain_movement(0, CLOCK_MS);
        for (address, instance) in [(a, 1_i64), (b, 2)] {
            answered_replies(sessions.on_app_data(address, &hex_bytes(CONNECT_REQUEST), CLOCK_MS));
            let character = everfall_identity::character_for_instance(Some(instance));
            answered_replies(sessions.on_app_data(
                address,
                &v3_registration(&character),
                CLOCK_MS + 100,
            ));
        }
        sessions.refresh_remote_actors(10.0);
        assert_eq!(sessions.by_peer[&a].session.pending_remote_len(), 1);
        assert_eq!(sessions.by_peer[&b].session.pending_remote_len(), 1);

        // B disconnects: A's queued presence for B collapses into one removal.
        assert!(sessions.remove(b));
        sessions.refresh_remote_actors(10.0);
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
        sessions.observe_inputs(reconnected, &[walking_record(2.0, 0.0)], 200, CLOCK_MS);
        sessions.drain_movement(200, CLOCK_MS + 200);
        sessions.refresh_remote_actors(10.0);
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
        let character_b = everfall_identity::character_for_instance(Some(2));
        answered_replies(sessions.on_app_data(
            reconnected,
            &v3_registration(&character_b),
            CLOCK_MS + 300,
        ));
        sessions.refresh_remote_actors(10.0);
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
    fn nearby_actors_exclude_self_and_list_each_other_peer_once() {
        let actors = [[2; 16], [4; 16]];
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
        let actor_a = sessions.peer_actor(a).expect("actor A");
        let actor_b = sessions.peer_actor(b).expect("actor B");
        let actor_twin_a = sessions.peer_actor(twin_a).expect("actor twin A");
        let actor_twin_b = sessions.peer_actor(twin_b).expect("actor twin B");
        assert_eq!(
            BTreeSet::from([actor_a, actor_b, actor_twin_a, actor_twin_b]).len(),
            4,
            "every session gets its own actor once the configured list is exhausted"
        );
        assert_eq!(
            sessions.nearby_actors(&sessions.by_peer[&a], 0.0),
            BTreeSet::from([actor_b, actor_twin_a, actor_twin_b])
        );
        assert_eq!(
            sessions.nearby_actors(&sessions.by_peer[&b], 0.0),
            BTreeSet::from([actor_a, actor_twin_a, actor_twin_b])
        );
        sessions.remove(twin_a);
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
    #[expect(
        clippy::too_many_lines,
        reason = "one deterministic 2-peer walk out of range and back"
    )]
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
        let place =
            |sessions: &Sessions, observer, actor| sessions.by_peer[&observer].remote_views[&actor];
        let ready = |sessions: &Sessions, observer| {
            sessions.by_peer[&observer]
                .remote_views
                .keys()
                .copied()
                .collect::<BTreeSet<_>>()
        };
        let (x, y) = a1_claim(0);
        // A starts to the side of its walk: a camera that does not move is an old one.
        let starts = [walking_record(x + 0.01, y), standing_record(x, y)];
        for (address, nearby) in [a, b].into_iter().zip(starts) {
            sessions.observe_inputs(address, &[nearby], 0, CLOCK_MS);
        }
        sessions.drain_movement(0, CLOCK_MS);
        sessions.refresh_remote_actors(10.0);
        assert!(ready(&sessions, a).is_empty());
        for (address, instance) in [(a, 1_i64), (b, 2)] {
            answered_replies(sessions.on_app_data(address, &hex_bytes(CONNECT_REQUEST), CLOCK_MS));
            let character = everfall_identity::character_for_instance(Some(instance));
            answered_replies(sessions.on_app_data(
                address,
                &v3_registration(&character),
                CLOCK_MS + 100,
            ));
        }
        for i in 0..=180_u32 {
            let (ax, ay) = a1_claim(i.min(180 - i));
            let now = 150 + i * 50;
            sessions.observe_inputs(a, &[walking_record(ax, ay)], u64::from(now), CLOCK_MS + now);
            if i == 1 {
                // B sees the step before the next tick, once.
                sessions.share_step(a, u64::from(now), CLOCK_MS + now);
                assert!(near(place(&sessions, b, actors[0]), ax, ay));
                assert_eq!(sessions.by_peer[&b].changes.moved, 1);
            }
            sessions.observe_inputs(b, &[standing_record(x, y)], u64::from(now), CLOCK_MS + now);
            sessions.drain_movement(u64::from(now), CLOCK_MS + now);
            sessions.refresh_remote_actors(10.0);
            if i == 1 {
                assert!(near(place(&sessions, b, actors[0]), ax, ay));
                assert!(stands_at(place(&sessions, a, actors[1]), x, y));
                assert_eq!(sessions.by_peer[&b].changes.moved, 1);
                assert_eq!(sessions.by_peer[&a].changes.moved, 0);
                assert_eq!(sessions.by_peer[&b].session.pending_remote_len(), 1);
                assert_eq!(sessions.by_peer[&a].session.pending_remote_len(), 1);
            }
            // It has made up for that step, and stays with the walk.
            if (10..=30).contains(&i) {
                assert!(stands_at(place(&sessions, b, actors[0]), ax, ay), "{i}");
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
        // Of steps sent all at once, only the first goes out before the tick.
        let now = 9_200_u32;
        let moved = sessions.by_peer[&b].changes.moved;
        for step in 1..=5 {
            let (ax, ay) = a1_claim(step);
            let record = walking_record(ax, ay);
            sessions.observe_inputs(a, &[record], u64::from(now), CLOCK_MS + now);
            sessions.share_step(a, u64::from(now), CLOCK_MS + now);
        }
        assert_eq!(sessions.by_peer[&b].changes.moved, moved + 1);
        assert_eq!(
            sessions.by_peer[&a].changes,
            RemoteChanges {
                entered: 2,
                moved: 0,
                left: 1
            }
        );
        sessions.remove(b);
        let lines = sessions.refresh_remote_actors(10.0);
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
    fn rejoined_actor_is_logged_and_refreshes_do_not_repeat_enter() {
        let actors = [[1; 16], [2; 16]];
        let trial = TrialConfig {
            actors: actors.to_vec(),
            catalog: vec![],
        };
        let mut sessions = Sessions::new(trial, Vec::new());
        let [a, b, reconnected] = [27001, 27002, 27003].map(peer);
        sessions.connect(a).expect("connect A");
        sessions.connect(b).expect("connect B");
        sessions.observe_inputs(a, &[walking_record(0.0, 0.0)], 0, CLOCK_MS);
        sessions.observe_inputs(b, &[walking_record(1.0, 0.0)], 0, CLOCK_MS);
        sessions.drain_movement(0, CLOCK_MS);
        for (address, instance) in [(a, 1_i64), (b, 2)] {
            answered_replies(sessions.on_app_data(address, &hex_bytes(CONNECT_REQUEST), CLOCK_MS));
            let character = everfall_identity::character_for_instance(Some(instance));
            answered_replies(sessions.on_app_data(
                address,
                &v3_registration(&character),
                CLOCK_MS + 100,
            ));
        }
        let first = sessions.refresh_remote_actors(10.0);
        let first_for_a: Vec<&str> = first
            .iter()
            .filter(|(peer, _)| *peer == a)
            .map(|(_, line)| line.as_str())
            .collect();
        assert!(
            first_for_a
                .iter()
                .any(|line| line.starts_with("remote-actor enter ")),
            "first sight queues one enter: {first_for_a:?}"
        );
        assert!(
            !first_for_a
                .iter()
                .any(|line| line.starts_with("remote-actor rejoin ")),
            "first sight is not a rejoin: {first_for_a:?}"
        );

        assert!(sessions.remove(b));
        let left = sessions.refresh_remote_actors(10.0);
        assert!(
            left.iter()
                .any(|(peer, line)| *peer == a && line.contains("remote-actor leave")),
            "observer A sees the leave first: {left:?}"
        );

        sessions.connect(reconnected).expect("reconnect B");
        assert_eq!(sessions.peer_actor(reconnected), Some(actors[1]));
        sessions.observe_inputs(reconnected, &[walking_record(2.0, 0.0)], 200, CLOCK_MS);
        sessions.drain_movement(200, CLOCK_MS + 200);
        answered_replies(sessions.on_app_data(
            reconnected,
            &hex_bytes(CONNECT_REQUEST),
            CLOCK_MS + 200,
        ));
        let character_b = everfall_identity::character_for_instance(Some(2));
        answered_replies(sessions.on_app_data(
            reconnected,
            &v3_registration(&character_b),
            CLOCK_MS + 300,
        ));
        let back = sessions.refresh_remote_actors(10.0);
        let back_for_a: Vec<&str> = back
            .iter()
            .filter(|(peer, _)| *peer == a)
            .map(|(_, line)| line.as_str())
            .collect();
        let rejoin_at = back_for_a
            .iter()
            .position(|line| line.starts_with("remote-actor rejoin "))
            .expect("rejoin is logged before the enter");
        let enter_at = back_for_a
            .iter()
            .position(|line| line.starts_with("remote-actor enter "))
            .expect("rejoin queues one enter");
        assert!(rejoin_at < enter_at);
        assert_eq!(
            sessions.by_peer[&a].changes,
            RemoteChanges {
                entered: 2,
                moved: 0,
                left: 1
            }
        );
        assert_eq!(sessions.by_peer[&a].session.pending_remote_len(), 2);

        let settled = sessions.refresh_remote_actors(10.0);
        assert!(
            !settled
                .iter()
                .any(|(peer, line)| *peer == a && line.contains("remote-actor enter")),
            "a refresh with nothing new repeats no enter: {settled:?}"
        );
        assert_eq!(
            sessions.by_peer[&a].changes,
            RemoteChanges {
                entered: 2,
                moved: 0,
                left: 1
            }
        );
    }

    fn crowd_of_forty() -> (Sessions, Vec<SocketAddr>, SocketAddr) {
        let actors: Vec<[u8; 16]> = (0..40_u8)
            .map(|index| {
                let mut actor = [0_u8; 16];
                actor[0] = index * 2;
                actor[15] = index + 1;
                actor
            })
            .collect();
        let trial = TrialConfig {
            actors,
            catalog: vec![],
        };
        let mut sessions = Sessions::new(trial, Vec::new());
        let peers: Vec<SocketAddr> = (0..40_u16).map(|index| peer(27_100 + index)).collect();
        for &address in &peers {
            sessions.connect(address).expect("connect crowd peer");
            sessions.observe_inputs(address, &[walking_record(0.0, 0.0)], 0, CLOCK_MS);
        }
        sessions.drain_movement(0, CLOCK_MS);
        for (index, &address) in peers.iter().enumerate() {
            let instance = i64::try_from(index).expect("fits") + 1;
            register_review_peer(&mut sessions, address, instance);
        }
        let observer = peers[0];
        (sessions, peers, observer)
    }

    fn waiting_peer_for(
        sessions: &Sessions,
        peers: &[SocketAddr],
        observer: SocketAddr,
    ) -> SocketAddr {
        let own = sessions.peer_actor(observer).expect("observer actor");
        peers
            .iter()
            .copied()
            .find(|address| {
                let actor = sessions.peer_actor(*address).expect("peer actor");
                actor != own
                    && !sessions.by_peer[&observer]
                        .remote_views
                        .contains_key(&actor)
            })
            .expect("one waiting actor")
    }

    #[test]
    fn forty_players_show_thirty_eight_and_log_full_once() {
        let (mut sessions, peers, observer) = crowd_of_forty();
        let lines = sessions.refresh_remote_actors(10.0);
        let state = &sessions.by_peer[&observer];
        assert_eq!(state.remote_views.len(), REMOTE_ACTOR_LIMIT);
        assert_eq!(state.changes.entered, REMOTE_ACTOR_LIMIT);
        let waiting = waiting_peer_for(&sessions, &peers, observer);
        let waiting_actor = sessions.peer_actor(waiting).expect("waiting actor");
        let observer_lines: Vec<&str> = lines
            .iter()
            .filter(|(peer, _)| *peer == observer)
            .map(|(_, line)| line.as_str())
            .collect();
        assert_eq!(
            observer_lines
                .iter()
                .filter(|line| line.starts_with("remote-actor enter "))
                .count(),
            REMOTE_ACTOR_LIMIT
        );
        assert_eq!(
            observer_lines
                .iter()
                .filter(|line| line.starts_with("remote-actor full "))
                .count(),
            1
        );
        assert!(observer_lines.contains(&"remote-actor full shown=38 waiting=1"));
        assert!(
            !observer_lines
                .iter()
                .any(|line| line.contains(&actor_hex(waiting_actor))),
            "the waiting actor was not logged as entered: {observer_lines:?}"
        );
        let again = sessions.refresh_remote_actors(10.0);
        let again_lines: Vec<&str> = again
            .iter()
            .filter(|(peer, _)| *peer == observer)
            .map(|(_, line)| line.as_str())
            .collect();
        assert_eq!(
            sessions.by_peer[&observer].changes.entered,
            REMOTE_ACTOR_LIMIT
        );
        assert!(
            !again_lines
                .iter()
                .any(|line| line.starts_with("remote-actor enter ")
                    || line.starts_with("remote-actor full ")),
            "a repeated tick repeats neither enter nor full: {again_lines:?}"
        );
    }

    #[test]
    fn freed_slot_goes_at_once_to_the_waiting_actor() {
        let (mut sessions, peers, observer) = crowd_of_forty();
        sessions.refresh_remote_actors(10.0);
        let waiting = waiting_peer_for(&sessions, &peers, observer);
        let waiting_actor = sessions.peer_actor(waiting).expect("waiting actor");
        let own = sessions.peer_actor(observer).expect("observer actor");
        let shown_actor = sessions.by_peer[&observer]
            .remote_views
            .keys()
            .copied()
            .find(|actor| *actor != own)
            .expect("a shown actor");
        let shown_peer = peers
            .iter()
            .copied()
            .find(|address| sessions.peer_actor(*address) == Some(shown_actor))
            .expect("shown peer");
        assert!(sessions.remove(shown_peer));
        let lines = sessions.refresh_remote_actors(10.0);
        let state = &sessions.by_peer[&observer];
        assert_eq!(state.remote_views.len(), REMOTE_ACTOR_LIMIT);
        assert!(state.remote_views.contains_key(&waiting_actor));
        assert_eq!(state.changes.left, 1);
        assert_eq!(state.changes.entered, REMOTE_ACTOR_LIMIT + 1);
        let observer_lines: Vec<&str> = lines
            .iter()
            .filter(|(peer, _)| *peer == observer)
            .map(|(_, line)| line.as_str())
            .collect();
        let shown_hex = actor_hex(shown_actor);
        let waiting_hex = actor_hex(waiting_actor);
        let leave = observer_lines
            .iter()
            .position(|line| line.starts_with("remote-actor leave ") && line.contains(&shown_hex))
            .expect("shown actor leaves");
        let enter = observer_lines
            .iter()
            .position(|line| line.starts_with("remote-actor enter ") && line.contains(&waiting_hex))
            .expect("waiting actor enters on the freed slot");
        assert!(
            leave < enter,
            "leave before waiting enter: {observer_lines:?}"
        );
    }

    #[test]
    fn waiting_actor_leaving_unseen_logs_no_leave_and_queues_no_removal() {
        let (mut sessions, peers, observer) = crowd_of_forty();
        sessions.refresh_remote_actors(10.0);
        let waiting = waiting_peer_for(&sessions, &peers, observer);
        let waiting_actor = sessions.peer_actor(waiting).expect("waiting actor");
        let pending_before = sessions.by_peer[&observer].session.pending_remote_len();
        assert_eq!(pending_before, REMOTE_ACTOR_LIMIT);
        assert!(sessions.remove(waiting));
        let lines = sessions.refresh_remote_actors(10.0);
        let state = &sessions.by_peer[&observer];
        assert_eq!(state.remote_views.len(), REMOTE_ACTOR_LIMIT);
        assert_eq!(
            state.changes.left, 0,
            "unseen actor was never shown to leave"
        );
        assert_eq!(state.changes.entered, REMOTE_ACTOR_LIMIT);
        assert_eq!(
            state.session.pending_remote_len(),
            pending_before,
            "no removal was queued for the unseen actor"
        );
        let waiting_hex = actor_hex(waiting_actor);
        assert!(
            !lines
                .iter()
                .any(|(peer, line)| *peer == observer && line.contains(&waiting_hex)),
            "unseen actor has no leave line: {lines:?}"
        );
    }

    #[test]
    fn test_creature_enters_leaves_and_resets_as_one_actor() {
        let mut sessions = Sessions::new(TrialConfig::default(), Vec::new()).with_test_creature();
        let observer = peer(27001);
        sessions.connect(observer).expect("connect");
        let (offset_x, offset_y) = everfall_world::MOVEMENT_FRAME_OFFSET;
        let wire = |x: f32, y: f32| (x + offset_x, y + offset_y);
        let (near_x, near_y) = wire(9343.6, 2789.3);
        sessions.observe_inputs(observer, &[walking_record(near_x, near_y)], 0, CLOCK_MS);
        sessions.drain_movement(0, CLOCK_MS);
        register_review_peer(&mut sessions, observer, 1);
        let lines = sessions.refresh_remote_actors(50.0);
        assert!(
            lines.iter().any(|(peer_addr, line)| {
                *peer_addr == observer
                    && line.starts_with("remote-actor enter ")
                    && line.contains("Test Creature")
            }),
            "{lines:?}"
        );
        assert!(
            sessions.by_peer[&observer]
                .remote_views
                .contains_key(&TEST_CREATURE_ACTOR)
        );
        assert_eq!(
            sessions.by_peer[&observer]
                .session
                .shown_remote_actors()
                .count(),
            0,
            "chunk pump has not applied the view yet"
        );

        // After its stand the creature moves; an observer still sees the same actor.
        for tick in 1..=200_u64 {
            let now = tick * 20;
            sessions.advance_test_creature(now, now as u32);
        }
        let moved = sessions
            .creature
            .as_ref()
            .expect("creature")
            .creature
            .position();
        assert_ne!(moved, PlanarPoint::new(9343.6, 2789.3));
        sessions.refresh_remote_actors(50.0);
        assert!(
            sessions.by_peer[&observer]
                .remote_views
                .contains_key(&TEST_CREATURE_ACTOR)
        );

        // Reset keeps the identity and puts it back at the origin, standing.
        assert!(sessions.reset_test_creature());
        assert_eq!(
            sessions
                .creature
                .as_ref()
                .expect("creature")
                .creature
                .position(),
            PlanarPoint::new(9343.6, 2789.3)
        );
        sessions.refresh_remote_actors(50.0);
        assert_eq!(sessions.by_peer[&observer].changes.entered, 1);
        assert_eq!(sessions.by_peer[&observer].changes.left, 0);

        // Leaving the zone removes it; coming back shows the same actor GUID once.
        let generation = sessions.peer_generation(observer).expect("generation");
        let instance = sessions.instance();
        let _ = sessions.place_generation(instance, generation, 9700.0, 2789.3);
        sessions.refresh_remote_actors(50.0);
        assert!(
            !sessions.by_peer[&observer]
                .remote_views
                .contains_key(&TEST_CREATURE_ACTOR)
        );
        assert_eq!(sessions.by_peer[&observer].changes.left, 1);
        let _ = sessions.place_generation(instance, generation, 9343.6, 2789.3);
        let lines = sessions.refresh_remote_actors(50.0);
        assert!(
            sessions.by_peer[&observer]
                .remote_views
                .contains_key(&TEST_CREATURE_ACTOR)
        );
        assert_eq!(sessions.by_peer[&observer].changes.entered, 2);
        assert!(
            lines.iter().any(|(_, line)| line
                .starts_with("remote-actor rejoin actor=54455354435245415455524530303031")),
            "{lines:?}"
        );
    }

    #[test]
    fn test_creature_damage_and_reset_change_vitals() {
        let mut sessions = Sessions::new(TrialConfig::default(), Vec::new()).with_test_creature();
        let vitals = |sessions: &Sessions| {
            sessions
                .creature
                .as_ref()
                .expect("creature")
                .player
                .vitals
                .expect("vitals")
        };
        assert_eq!(vitals(&sessions).health, 100);
        assert!(!vitals(&sessions).dead);

        assert_eq!(sessions.damage_test_creature(20), Some((80, 100, false)));
        assert_eq!(vitals(&sessions).health, 80);
        assert!(!vitals(&sessions).dead);

        assert_eq!(sessions.damage_test_creature(80), Some((0, 100, true)));
        assert_eq!(vitals(&sessions).health, 0);
        assert!(vitals(&sessions).dead);

        assert!(sessions.reset_test_creature());
        assert_eq!(vitals(&sessions).health, 100);
        assert!(!vitals(&sessions).dead);
        assert_eq!(
            sessions
                .creature
                .as_ref()
                .expect("creature")
                .creature
                .position(),
            PlanarPoint::new(9343.6, 2789.3)
        );
    }
}
