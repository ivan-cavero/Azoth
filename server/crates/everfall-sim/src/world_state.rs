//! Per-process peer registry: a local id mapped to a peer's movement view.
//!
//! This module performs no I/O and carries no wire identity. [`PeerId`] is a
//! local process id, not an `ActorId`: two connections that share an actor or
//! character still get distinct ids. The registry is pure state (`BTreeMap`) so
//! its iteration order is deterministic and it can live inside
//! `everfall-worldd` without touching bytes, pacing, journal or streams.

use std::collections::BTreeMap;

use crate::movement::{Authority, PlanarPoint};

/// A local per-process peer id, never sent on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PeerId(u64);

impl PeerId {
    /// A local peer id carrying `value`.
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// The raw local value.
    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }
}

/// One peer's authoritative movement view at the last tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeerView {
    /// The server's held wire-frame position, if any.
    pub position: Option<PlanarPoint>,
    /// Who decided the currently held position.
    pub authority: Authority,
    /// Whether the correction policy has frozen this peer's state stream.
    pub frozen: bool,
    /// Implausible claims seen by this peer.
    pub violations: u32,
    /// Claims processed by this peer.
    pub samples: u32,
    /// Claims adopted by this peer.
    pub adopted: u32,
    /// Claims refused and held by this peer.
    pub held: u32,
}

impl Default for PeerView {
    fn default() -> Self {
        Self {
            position: None,
            authority: Authority::Unknown,
            frozen: false,
            violations: 0,
            samples: 0,
            adopted: 0,
            held: 0,
        }
    }
}

/// The process-wide peer movement views, keyed by local [`PeerId`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WorldState {
    peers: BTreeMap<PeerId, PeerView>,
}

impl WorldState {
    /// An empty peer registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Record or replace one peer's current view.
    pub fn record(&mut self, peer: PeerId, view: PeerView) {
        self.peers.insert(peer, view);
    }

    /// Retire one peer, returning whether it was present.
    pub fn remove(&mut self, peer: PeerId) -> bool {
        self.peers.remove(&peer).is_some()
    }

    /// One peer's view, if recorded.
    #[must_use]
    pub fn peer(&self, peer: PeerId) -> Option<&PeerView> {
        self.peers.get(&peer)
    }

    /// Every recorded peer in deterministic ascending [`PeerId`] order.
    pub fn peers(&self) -> impl Iterator<Item = (PeerId, &PeerView)> + '_ {
        self.peers.iter().map(|(&peer, view)| (peer, view))
    }

    /// Inclusive planar radius using server-held positions, including during a freeze.
    #[must_use]
    pub fn in_range(&self, observer: PeerId, other: PeerId, radius: f64) -> bool {
        if observer == other || !radius.is_finite() || radius < 0.0 {
            return false;
        }
        let position = |id| self.peer(id).and_then(|view| view.position);
        match (position(observer), position(other)) {
            (Some(a), Some(b)) => crate::movement::planar_distance(a, b) <= radius,
            _ => false,
        }
    }

    /// Number of recorded peers.
    #[must_use]
    pub fn len(&self) -> usize {
        self.peers.len()
    }

    /// Whether no peer is recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.peers.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(x: f32, y: f32, authority: Authority) -> PeerView {
        PeerView {
            position: Some(PlanarPoint::new(x, y)),
            authority,
            frozen: false,
            violations: 0,
            samples: 1,
            adopted: 1,
            held: 0,
        }
    }

    #[test]
    fn range_tracks_held_positions_and_excludes_self_and_missing_peers() {
        let mut world = WorldState::new();
        let a = PeerId::new(1);
        let b = PeerId::new(2);
        world.record(a, view(0.0, 0.0, Authority::Client));
        world.record(b, PeerView::default());
        assert!(!world.in_range(a, a, 5.0));
        assert!(!world.in_range(a, b, 5.0));
        let mut held = view(3.0, 4.0, Authority::Held);
        held.frozen = true;
        world.record(b, held);
        assert!(world.in_range(a, b, 5.0));
        assert!(world.in_range(b, a, 5.0));
        for radius in [4.99, -5.0, f64::NAN, f64::INFINITY] {
            assert!(!world.in_range(a, b, radius), "radius={radius}");
        }
        world.record(b, view(3.0, 4.1, Authority::Client));
        assert!(!world.in_range(a, b, 5.0));
        world.record(b, view(f32::NAN, 0.0, Authority::Client));
        assert!(!world.in_range(a, b, 5.0));
        world.remove(b);
        assert!(!world.in_range(b, a, 5.0));
    }

    #[test]
    fn two_peer_ids_keep_independent_views() {
        let mut world = WorldState::new();
        assert!(world.is_empty());
        assert_eq!(world.len(), 0);
        assert_eq!(world.peers().count(), 0);

        let a = PeerId::new(1);
        let b = PeerId::new(2);
        let view_a = PeerView {
            position: Some(PlanarPoint::new(9341.5, 2790.1)),
            authority: Authority::Client,
            frozen: false,
            violations: 0,
            samples: 91,
            adopted: 91,
            held: 0,
        };
        let mut view_b = view(10.0, 20.0, Authority::Held);
        view_b.frozen = true;
        view_b.violations = 5;
        view_b.held = 5;
        view_b.adopted = 0;
        world.record(a, view_a);
        world.record(b, view_b);

        assert_eq!(world.len(), 2);
        assert!(!world.is_empty());
        assert_eq!(world.peer(a), Some(&view_a));
        assert_eq!(world.peer(b), Some(&view_b));
        assert_eq!(world.peer(PeerId::new(3)), None);

        let independent = view(50.0, 60.0, Authority::Unknown);
        world.record(a, independent);
        assert_eq!(world.peer(a), Some(&independent));
        assert_eq!(world.peer(b), Some(&view_b), "recording A must not touch B");
        assert_eq!(world.len(), 2, "re-recording the same peer replaces it");
    }

    #[test]
    fn remove_keeps_the_other_peer_and_unknown_is_false() {
        let mut world = WorldState::default();
        let a = PeerId::new(7);
        let b = PeerId::new(8);
        world.record(a, view(1.0, 2.0, Authority::Client));
        world.record(b, view(3.0, 4.0, Authority::Held));
        assert!(!world.remove(PeerId::new(9)));
        assert_eq!(world.len(), 2);
        assert!(world.remove(a));
        assert!(!world.remove(a));
        assert_eq!(world.peer(a), None);
        assert_eq!(world.peer(b), Some(&view(3.0, 4.0, Authority::Held)));
        assert_eq!(world.len(), 1);
        assert!(world.remove(b));
        assert!(world.is_empty());
    }

    #[test]
    fn peers_iterate_in_deterministic_peer_id_order() {
        let mut world = WorldState::new();
        for value in [5_u32, 1, 9, 3] {
            world.record(
                PeerId::new(u64::from(value)),
                view(f64::from(value) as f32, 0.0, Authority::Client),
            );
        }
        let ordered: Vec<u64> = world.peers().map(|(peer, _)| peer.value()).collect();
        assert_eq!(ordered, vec![1, 3, 5, 9]);
        let positions: Vec<f32> = world
            .peers()
            .filter_map(|(_, view)| view.position.map(|point| point.x))
            .collect();
        assert_eq!(positions, vec![1.0, 3.0, 5.0, 9.0]);
    }

    #[test]
    fn peer_id_limits_and_default_view() {
        let max = PeerId::new(u64::MAX);
        assert_eq!(max.value(), u64::MAX);
        let mut world = WorldState::new();
        world.record(max, PeerView::default());
        assert_eq!(world.peer(max), Some(&PeerView::default()));
        let view = world.peer(max).expect("max peer");
        assert_eq!(view.position, None);
        assert_eq!(view.authority, Authority::Unknown);
        assert!(!view.frozen);
        assert_eq!(
            (view.violations, view.samples, view.adopted, view.held),
            (0, 0, 0, 0)
        );
        // Distinct local ids with identical views remain distinct entries.
        let twin = PeerId::new(0);
        world.record(twin, PeerView::default());
        assert_eq!(world.len(), 2);
        assert_eq!(world.peers().count(), 2);
    }
}
