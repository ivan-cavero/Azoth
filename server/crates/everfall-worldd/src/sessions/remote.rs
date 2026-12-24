//! Which other actors each observer is near, and what changed for it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::net::SocketAddr;
use std::sync::Arc;

use everfall_world::{Gait, PeerId, PlanarPoint, Pose, RemoteActorChange, RemotePlayer};

use super::{PeerState, Sessions};

type Sources = BTreeMap<[u8; 16], Option<(PeerId, RemoteView)>>;

/// One player as others see it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct RemoteView {
    position: PlanarPoint,
    height: f32,
    pose: Pose,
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

    /// What others can be shown of each actor at `clock_ms`, and who each of them
    /// is. An actor that two peers claim has no source.
    fn remote_sources(
        &mut self,
        clock_ms: u32,
    ) -> (Sources, BTreeMap<[u8; 16], Arc<RemotePlayer>>) {
        let mut sources = BTreeMap::new();
        let mut players = BTreeMap::new();
        for state in self.by_peer.values_mut() {
            if let Some(actor) = state.actor
                && state.has_live_position()
                && let Some(camera) = state.camera
                && let Some(player) = &state.player
                && let Some(point) = self.world.peer(state.id).and_then(|view| view.position)
            {
                let (position, height) = camera.feet(point);
                let pose = state
                    .gait
                    .get_or_insert_with(|| Gait::new(position, camera.look, clock_ms))
                    .observe(position, camera.look, clock_ms);
                let view = RemoteView {
                    position,
                    height,
                    pose,
                };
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
    /// self is never a remote source. `clock_ms` is the sessions' own clock.
    pub(crate) fn refresh_remote_actors(
        &mut self,
        radius: f64,
        clock_ms: u32,
    ) -> Vec<(SocketAddr, String)> {
        let mut queued_lines = Vec::new();
        let (sources, players) = self.remote_sources(clock_ms);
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
            desired.push((peer, views));
        }
        for (peer, views) in desired {
            let Some(state) = self.by_peer.get_mut(&peer) else {
                continue;
            };
            let mut changes = Vec::new();
            for &actor in state.remote_views.keys() {
                if !views.contains_key(&actor) {
                    state.changes.left += 1;
                    changes.push(RemoteActorChange::Absent { actor });
                    queued_lines.push((
                        peer,
                        format!("remote-actor leave actor={}", actor_hex(actor)),
                    ));
                }
            }
            for (&actor, view) in &views {
                let previous = state.remote_views.get(&actor);
                if previous == Some(view) {
                    continue;
                }
                let Some(player) = players.get(&actor) else {
                    continue;
                };
                let RemoteView {
                    position,
                    height,
                    pose,
                } = *view;
                changes.push(RemoteActorChange::Present {
                    actor,
                    player: Arc::clone(player),
                    position,
                    height,
                    pose,
                });
                let place = format!("x={:.3} y={:.3} z={height:.3}", position.x, position.y);
                let actor = actor_hex(actor);
                let Some(previous) = previous else {
                    state.changes.entered += 1;
                    let name = &player.name;
                    queued_lines.push((
                        peer,
                        format!("remote-actor enter actor={actor} {place} name={name}"),
                    ));
                    continue;
                };
                if (previous.position, previous.height) != (position, height) {
                    state.changes.moved += 1;
                    queued_lines.push((peer, format!("remote-actor move actor={actor} {place}")));
                }
                if previous.pose.motion != pose.motion {
                    queued_lines.push((
                        peer,
                        format!("remote-actor motion actor={actor} motion={:?}", pose.motion),
                    ));
                }
            }
            for change in changes {
                state.session.queue_remote_change(change);
            }
            state.remote_views = views;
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
                state.remote_views.len(),
                &state.changes,
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{
        CLOCK_MS, CONNECT_REQUEST, V3_REGISTRATION, a1_claim, answered_replies, hex_bytes,
        movement_record, peer,
    };
    use super::*;
    use crate::corpus::post_v3_ladder;
    use crate::sessions::TrialConfig;

    /// Where `movement_record`'s player stands when its camera is at `(x, y)`.
    fn feet(x: f32, y: f32) -> (PlanarPoint, f32) {
        let to_feet = everfall_world::CameraToFeet::new(-2.6885, 0.0);
        let point = PlanarPoint::new(x + to_feet.dx, y + to_feet.dy);
        (point, 87.5 + to_feet.dz)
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
        sessions.refresh_remote_actors(10.0, CLOCK_MS);
        assert_eq!(sessions.by_peer[&a].session.pending_remote_len(), 1);
        assert_eq!(sessions.by_peer[&b].session.pending_remote_len(), 1);

        // B disconnects: A's queued presence for B collapses into one removal.
        assert!(sessions.remove(b));
        sessions.refresh_remote_actors(10.0, CLOCK_MS);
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
        sessions.refresh_remote_actors(10.0, CLOCK_MS);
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
        sessions.refresh_remote_actors(10.0, CLOCK_MS);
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
        let place = |sessions: &Sessions, observer, actor| {
            let view = sessions.by_peer[&observer].remote_views[&actor];
            (view.position, view.height)
        };
        let ready = |sessions: &Sessions, observer| {
            sessions.by_peer[&observer]
                .remote_views
                .keys()
                .copied()
                .collect::<BTreeSet<_>>()
        };
        let (x, y) = a1_claim(0);
        for address in [a, b] {
            sessions.observe_inputs(address, &[movement_record(x, y)], 0);
        }
        sessions.drain_movement(0, CLOCK_MS);
        sessions.refresh_remote_actors(10.0, CLOCK_MS);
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
            sessions.refresh_remote_actors(10.0, CLOCK_MS + now);
            if i == 1 {
                assert_eq!(place(&sessions, b, actors[0]), feet(ax, ay));
                assert_eq!(place(&sessions, a, actors[1]), feet(x, y));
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
        let lines = sessions.refresh_remote_actors(10.0, CLOCK_MS);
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
}
