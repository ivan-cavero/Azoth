//! Per-peer movement policy plumbing: `0x635` observations in, tick-drained state out.
//!
//! This composes the pure policy ported in `everfall-sim`:
//! [`LoadGate`], [`MovementSimulator`], [`DesyncTracker`] and [`CorrectionPolicy`].
//! It performs no I/O: the driver hands it a decoded [`InputObservation`] with a
//! monotonic millisecond timestamp and drains it from the fixed 20 ms tick.
//!
//! The tracker is calibrated with offset `(0, 0)` by construction: the claim and
//! the server's held position are both in the wire frame. As in `rep.py:3410-3422`,
//! the driver feeds at most one movement claim per datagram and `PeerMovement`
//! additionally drops any claim whose timestamp is not strictly newer than the
//! last queued claim, so a repeated timestamp cannot bypass validation and adopt
//! a sub-teleport jump. The desync truth is the simulator's position BEFORE
//! `consume`, matching Python's `movement_truth`: on rejected claims it is the
//! held position, and on accepted large steps the error is the attempted step
//! (the correction decision still measures the claim against the adopted
//! position). The first unseeded claim has no prior truth and compares against
//! itself (error 0).
//!
//! `ReferenceOffset`, `PredictiveSimulator`, `YawAwareSimulator` and the
//! event-driven bundle correction are not part of this port. The pure policy
//! here computes and logs the decision; the world driver maps
//! `stream_should_flow` to `RepSession::set_player_state_flowing` (pause/resume
//! record-1 bursts) and retires a peer when `Disconnect` is computed. Seeding
//! from the spawn baseline is done through `PeerMovement::with_seed` with the
//! ladder's wire-frame spawn position; when no seed is available the first
//! movement claim defines the server's position (`Authority::Client`).
use std::collections::VecDeque;

use everfall_sim::{
    Authority, CorrectionAction, CorrectionPolicy, DesyncLimits, DesyncTracker, LoadGate,
    LoadSignal, MovementSimulator, PeerView, PlanarOffset, PlanarPoint, Verdict,
};

use crate::rep::InputObservation;

/// Most pending movement claims kept per peer before the oldest is dropped.
pub const MAX_PENDING_CLAIMS: usize = 64;

/// Period between low-noise `movement-simulation-summary` lines.
pub const SUMMARY_PERIOD_MS: u64 = 10_000;

/// One movement sample waiting for the next tick, with the driver's timestamp.
#[derive(Debug, Clone, Copy, PartialEq)]
struct PendingClaim {
    point: PlanarPoint,
    at_ms: u64,
}

/// Transition log flags for a peer's movement events.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct LoggedTransitions {
    held: bool,
    live: bool,
    desync: bool,
}

/// Per-peer movement state: load gate, authoritative simulator, desync tracker,
/// correction policy and a bounded pending-claim queue.
#[derive(Debug)]
pub struct PeerMovement {
    gate: LoadGate,
    simulator: MovementSimulator,
    tracker: DesyncTracker,
    policy: CorrectionPolicy,
    pending: VecDeque<PendingClaim>,
    dropped_inputs: u64,
    dropped_nonmonotonic: u64,
    last_at_ms: Option<u64>,
    logged: LoggedTransitions,
    last_action: Option<CorrectionAction>,
    last_stream_flowing: bool,
    disconnect_requested: bool,
    forced_position: Option<PlanarPoint>,
    force_restore_position: Option<PlanarPoint>,
    next_summary_at_ms: u64,
}

impl PeerMovement {
    /// A peer with no position, no observations and an unseeded simulator.
    #[must_use]
    pub fn new() -> Self {
        Self::with_simulator(MovementSimulator::new())
    }

    /// A peer seeded with the server's spawn position in the wire frame.
    ///
    /// The simulator starts holding that position (`Authority::Held`) and its
    /// validator is fresh; the first client claim is measured against the seed,
    /// so a teleport (> 50 u) is refused and the seed is retained rather than
    /// overwritten blindly.
    #[must_use]
    pub fn with_seed(position_wire: PlanarPoint) -> Self {
        Self::with_simulator(MovementSimulator::with_start(position_wire))
    }

    fn with_simulator(simulator: MovementSimulator) -> Self {
        let tracker = DesyncTracker::new(DesyncLimits {
            offset: Some(PlanarOffset::new(0.0, 0.0)),
            ..DesyncLimits::default()
        })
        .expect("default desync limits are valid");
        Self {
            gate: LoadGate::new(),
            simulator,
            tracker,
            policy: CorrectionPolicy::default(),
            pending: VecDeque::new(),
            dropped_inputs: 0,
            dropped_nonmonotonic: 0,
            last_at_ms: None,
            logged: LoggedTransitions::default(),
            last_action: None,
            last_stream_flowing: true,
            disconnect_requested: false,
            forced_position: None,
            force_restore_position: None,
            next_summary_at_ms: 0,
        }
    }

    /// Move the server's place for a local control order, clearing queued claims.
    pub fn place(&mut self, position_wire: PlanarPoint) {
        self.simulator.seed(position_wire);
        self.tracker.rebaseline();
        self.pending.clear();
    }

    /// Feed one decoded `0x635` observation. Idle and malformed records only
    /// feed the load gate; a movement sample with a strictly newer timestamp is
    /// queued for the next tick. A repeated or older timestamp is dropped and
    /// counted in `dropped_nonmonotonic`. Returns the low-noise
    /// `movement-ready` line on that one-time transition.
    pub fn observe_input(&mut self, observation: &InputObservation, at_ms: u64) -> Vec<String> {
        let events = self.feed_load_gate(observation, at_ms);
        let InputObservation::Movement { x, y, .. } = observation else {
            return events;
        };
        if self.last_at_ms.is_some_and(|last| at_ms <= last) {
            self.dropped_nonmonotonic = self.dropped_nonmonotonic.saturating_add(1);
            return events;
        }
        self.last_at_ms = Some(at_ms);
        if self.gate.is_ready() {
            if self.pending.len() >= MAX_PENDING_CLAIMS {
                self.pending.pop_front();
                self.dropped_inputs = self.dropped_inputs.saturating_add(1);
            }
            self.pending.push_back(PendingClaim {
                point: PlanarPoint::new(*x, *y),
                at_ms,
            });
        }
        events
    }

    /// Feed one observation to the load gate only; never queues or validates a
    /// claim. The driver uses this for extra movement records in one datagram
    /// after the first claim.
    pub fn observe_gate(&mut self, observation: &InputObservation, at_ms: u64) -> Vec<String> {
        self.feed_load_gate(observation, at_ms)
    }

    fn feed_load_gate(&mut self, observation: &InputObservation, at_ms: u64) -> Vec<String> {
        match observation {
            InputObservation::Movement { x, y, .. } => {
                let mut events = Vec::new();
                if self.gate.observe(LoadSignal::Ready, at_ms) {
                    let after_ms = self.gate.ready_after_ms().unwrap_or(0);
                    let observations = self.gate.observations();
                    events.push(format!(
                        "movement-ready: after_ms={after_ms} observations={observations} position=({x:.3}, {y:.3}) source=channel-1 position marker"
                    ));
                }
                events
            }
            InputObservation::Idle { .. } | InputObservation::Malformed { .. } => {
                let _ = self.gate.observe(LoadSignal::NotReady, at_ms);
                Vec::new()
            }
        }
    }

    /// Drain this peer's pending claims in arrival order and return transition
    /// and summary lines. Never logs per sample unless a transition changes.
    pub fn drain(&mut self, now_ms: u64) -> Vec<String> {
        let mut events = Vec::new();
        while let Some(claim) = self.pending.pop_front() {
            // Python parity: movement_truth is the simulator position before
            // consume. The first unseeded claim has no prior truth, so it is
            // compared with itself (error 0).
            let truth_before = self.simulator.position();
            let result = self.simulator.consume(claim.point, claim.at_ms);
            let truth = truth_before.unwrap_or(result.position);
            let report = self.tracker.observe(claim.point, truth);
            let decision = self.policy.observe(&result, Some(claim.point));

            if result.rejected {
                if !self.logged.held {
                    self.logged.held = true;
                    let px = result.position.x;
                    let py = result.position.y;
                    let cx = claim.point.x;
                    let cy = claim.point.y;
                    events.push(format!(
                        "movement-held: reason={} claim=({cx:.3}, {cy:.3}) position=({px:.3}, {py:.3}) violations={}",
                        result.reason, result.violations
                    ));
                }
            } else {
                self.logged.held = false;
                if !self.logged.live {
                    self.logged.live = true;
                    let px = result.position.x;
                    let py = result.position.y;
                    events.push(format!(
                        "movement-live: position=({px:.3}, {py:.3}) authority={} moved_u={:.3}",
                        authority_str(result.authority),
                        result.moved
                    ));
                }
            }

            if report.verdict == Verdict::Correct {
                if !self.logged.desync {
                    self.logged.desync = true;
                    let cx = claim.point.x;
                    let cy = claim.point.y;
                    let tx = truth.x;
                    let ty = truth.y;
                    events.push(format!(
                        "movement-desync: error_u={:.3} threshold_u={:.3} streak={} claim=({cx:.3}, {cy:.3}) truth=({tx:.3}, {ty:.3})",
                        report.error, report.threshold, report.streak
                    ));
                }
            } else {
                self.logged.desync = false;
            }

            let flowing = self.policy.stream_should_flow();
            if decision.action == CorrectionAction::Disconnect {
                self.disconnect_requested = true;
            }
            if self.last_action != Some(decision.action) || self.last_stream_flowing != flowing {
                self.last_action = Some(decision.action);
                self.last_stream_flowing = flowing;
                events.push(format!(
                    "movement-decision: action={} reason={} violations={} divergence_u={:.3} stream_flowing={}",
                    action_str(decision.action),
                    decision.reason,
                    decision.violations,
                    decision.error,
                    flowing
                ));
            }
        }

        if self.simulator.samples() > 0 && now_ms >= self.next_summary_at_ms {
            self.next_summary_at_ms = now_ms.saturating_add(SUMMARY_PERIOD_MS);
            events.push(self.summary_line());
        }
        events
    }

    /// Number of movement claims waiting for the next tick.
    #[must_use]
    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    /// Movement claims dropped because the bounded queue was full.
    #[must_use]
    pub const fn dropped_inputs(&self) -> u64 {
        self.dropped_inputs
    }

    /// Movement claims dropped because their timestamp was not strictly newer.
    #[must_use]
    pub const fn dropped_nonmonotonic(&self) -> u64 {
        self.dropped_nonmonotonic
    }

    /// Whether the load gate has seen a position claim.
    #[must_use]
    pub const fn is_ready(&self) -> bool {
        self.gate.is_ready()
    }

    /// The server's held position, or `None` before the first movement claim.
    #[must_use]
    pub const fn position(&self) -> Option<PlanarPoint> {
        self.simulator.position()
    }

    /// Who decided the currently held position.
    #[must_use]
    pub const fn authority(&self) -> Authority {
        self.simulator.authority()
    }

    /// Implausible claims seen by this peer.
    #[must_use]
    pub const fn violations(&self) -> u32 {
        self.simulator.violations()
    }

    /// Claims processed by this peer's simulator.
    #[must_use]
    pub const fn samples(&self) -> u32 {
        self.simulator.samples()
    }

    /// Claims adopted by this peer's simulator.
    #[must_use]
    pub const fn adopted(&self) -> u32 {
        self.simulator.adopted()
    }

    /// Claims refused and held by this peer's simulator.
    #[must_use]
    pub const fn held(&self) -> u32 {
        self.simulator.held()
    }

    /// Whether the correction policy has computed the frozen state.
    #[must_use]
    pub const fn is_frozen(&self) -> bool {
        self.policy.is_frozen()
    }

    /// Whether the state stream should flow; F3b only computes this value.
    #[must_use]
    pub const fn stream_should_flow(&self) -> bool {
        self.policy.stream_should_flow()
    }

    /// Last correction action computed for this peer.
    #[must_use]
    pub const fn last_action(&self) -> Option<CorrectionAction> {
        self.last_action
    }

    /// Whether any drained sample computed `Disconnect`; cleared on read.
    ///
    /// Structured counterpart of the `movement-decision: ... action=disconnect`
    /// line, consumed by the world driver instead of parsing the log text.
    pub fn take_disconnect(&mut self) -> bool {
        std::mem::take(&mut self.disconnect_requested)
    }

    /// Snapshot the getters into a `WorldState` peer view.
    #[must_use]
    pub const fn view(&self) -> PeerView {
        PeerView {
            position: self.simulator.position(),
            authority: self.simulator.authority(),
            frozen: self.policy.is_frozen(),
            violations: self.simulator.violations(),
            samples: self.simulator.samples(),
            adopted: self.simulator.adopted(),
            held: self.simulator.held(),
        }
    }

    /// Whether the deliberate provocation currently holds this peer's position.
    #[must_use]
    pub const fn is_force_active(&self) -> bool {
        self.forced_position.is_some()
    }

    /// Apply the deliberate desync provocation lever for one tick.
    ///
    /// `forced` is a wire-frame server position read from the lab-compatible
    /// force file (`x,y` decimal, re-read by the driver every tick). When it
    /// is `Some`, the simulator's held position is the forced point, so ordinary
    /// client claims far from it fail the 50 u teleport check and drive
    /// HOLD -> FREEZE -> DISCONNECT. When it changes, the forced position moves
    /// and one `movement-forced` line is returned; the same value produces no
    /// line and only re-asserts the held position if a claim had moved it.
    ///
    /// When the force is removed (`Some -> None`), the simulator is restored to
    /// the position it held before the force engaged (validator reset), so
    /// three plausible claims can clear the frozen policy and let the driver
    /// resume record-1. Python leaves the simulator at the last forced point
    /// (which keeps rejecting far claims); this restore-on-release is the
    /// deliberate difference that makes recovery observable without writing a
    /// nearby fake coordinate.
    ///
    /// If the peer had no position when the force engaged (unseeded peer before
    /// its first claim), releasing installs a fresh `MovementSimulator::new()`:
    /// the simulator counters (`samples`, `adopted`, `held`, `violations`),
    /// authority and validator state reset, while the correction policy keeps its
    /// frozen/recovery state and the next claim defines the position again.
    pub fn apply_movement_force(&mut self, forced: Option<PlanarPoint>) -> Vec<String> {
        match (self.forced_position, forced) {
            (None, None) => Vec::new(),
            (None, Some(position)) => {
                self.force_restore_position = self.simulator.position();
                self.simulator.seed(position);
                self.forced_position = Some(position);
                vec![format!(
                    "movement-forced: position=({:.3}, {:.3}) note=deliberate provocation server moved not client",
                    position.x, position.y
                )]
            }
            (Some(current), Some(position)) if current != position => {
                self.simulator.seed(position);
                self.forced_position = Some(position);
                vec![format!(
                    "movement-forced: position=({:.3}, {:.3}) note=deliberate provocation updated",
                    position.x, position.y
                )]
            }
            (Some(position), Some(_)) => {
                if self.simulator.position() != Some(position) {
                    self.simulator.seed(position);
                }
                Vec::new()
            }
            (Some(_), None) => {
                let line = if let Some(position) = self.force_restore_position.take() {
                    self.simulator.seed(position);
                    format!(
                        "movement-force-released: restore_position=({:.3}, {:.3}) note=provocation removed",
                        position.x, position.y
                    )
                } else {
                    self.simulator = MovementSimulator::new();
                    "movement-force-released: restore_position=(none) note=provocation removed"
                        .to_owned()
                };
                self.forced_position = None;
                vec![line]
            }
        }
    }

    fn summary_line(&self) -> String {
        let position = match self.simulator.position() {
            Some(point) => format!("({:.3}, {:.3})", point.x, point.y),
            None => "(none)".to_owned(),
        };
        format!(
            "movement-simulation-summary: position={position} authority={} samples={} adopted={} held={} violations={} stream_flowing={} pending={} dropped={} dropped_nonmonotonic={}",
            authority_str(self.simulator.authority()),
            self.simulator.samples(),
            self.simulator.adopted(),
            self.simulator.held(),
            self.simulator.violations(),
            self.policy.stream_should_flow(),
            self.pending.len(),
            self.dropped_inputs,
            self.dropped_nonmonotonic
        )
    }
}

impl Default for PeerMovement {
    fn default() -> Self {
        Self::new()
    }
}

const fn authority_str(authority: Authority) -> &'static str {
    match authority {
        Authority::Unknown => "unknown",
        Authority::Client => "client",
        Authority::Held => "held",
    }
}

const fn action_str(action: CorrectionAction) -> &'static str {
    match action {
        CorrectionAction::Accept => "accept",
        CorrectionAction::Hold => "hold",
        CorrectionAction::Freeze => "freeze",
        CorrectionAction::Disconnect => "disconnect",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use everfall_wire::InputError;

    fn movement(x: f32, y: f32) -> InputObservation {
        InputObservation::Movement {
            target: [0xab; 16],
            body_len: 283,
            marker_offset: 101,
            yaw: -2.6885,
            pitch: -0.0,
            x,
            y,
            height: 87.5,
            samples: 5,
            frames: Ok(Vec::new()),
        }
    }

    fn idle() -> InputObservation {
        InputObservation::Idle {
            target: [0xab; 16],
            body_len: 93,
        }
    }

    fn malformed() -> InputObservation {
        InputObservation::Malformed {
            error: InputError::MarkerMismatch,
        }
    }

    fn assert_close(actual: f32, expected: f32, tolerance: f32) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn idle_and_malformed_feed_the_gate_but_never_queue_a_claim() {
        let mut peer = PeerMovement::new();
        assert!(peer.observe_input(&idle(), 0).is_empty());
        assert!(peer.observe_input(&malformed(), 50).is_empty());
        assert!(!peer.is_ready());
        assert_eq!(peer.pending_len(), 0);
        assert!(peer.drain(50).is_empty());
        assert_eq!(peer.samples(), 0);
        assert_eq!(peer.position(), None);

        let ready = peer.observe_input(&movement(9341.434, 2790.1025), 100);
        assert_eq!(ready.len(), 1);
        assert!(ready[0].starts_with("movement-ready: "));
        assert!(ready[0].contains("observations=3"));
        assert_eq!(peer.pending_len(), 1);
        assert!(peer.observe_input(&idle(), 150).is_empty());
        assert!(peer.is_ready());
        assert_eq!(peer.pending_len(), 1);
    }

    #[test]
    fn movement_ready_line_is_emitted_once() {
        let mut peer = PeerMovement::new();
        let first = peer.observe_input(&movement(9341.434, 2790.1025), 0);
        assert_eq!(first.len(), 1);
        for _ in 0..4 {
            assert!(
                peer.observe_input(&movement(9341.434, 2790.1025), 20)
                    .is_empty()
            );
        }
    }

    #[test]
    fn the_real_a1_walk_updates_the_server_position_with_zero_violations() {
        // Run A1: anchor (LOADED_311 at rest) then a clean 4.5 s W hold at 20 Hz
        // from (9341.4336, 2790.1025) to (9351.5010, 2769.4297), 22.9939 u.
        let start_x = 9341.434_f32;
        let start_y = 2790.1025_f32;
        let end_x = 9351.501_f32;
        let end_y = 2769.4297_f32;
        let mut peer = PeerMovement::new();
        let mut lines = Vec::new();
        for i in 0..=90_u32 {
            let fraction = f64::from(i) / 90.0;
            let x =
                (f64::from(start_x) + (f64::from(end_x) - f64::from(start_x)) * fraction) as f32;
            let y =
                (f64::from(start_y) + (f64::from(end_y) - f64::from(start_y)) * fraction) as f32;
            let at_ms = u64::from(i) * 50;
            lines.extend(peer.observe_input(&movement(x, y), at_ms));
            lines.extend(peer.drain(at_ms));
        }
        let position = peer.position().expect("position is set");
        assert_eq!(peer.violations(), 0);
        assert_eq!(peer.held(), 0);
        assert_eq!(peer.adopted(), 91);
        assert_eq!(peer.samples(), 91);
        assert_eq!(peer.authority(), Authority::Client);
        assert_eq!(peer.last_action(), Some(CorrectionAction::Accept));
        assert!(peer.stream_should_flow());
        assert_close(position.x, end_x, 1e-3);
        assert_close(position.y, end_y, 1e-3);
        assert_eq!(peer.pending_len(), 0);

        let view = peer.view();
        assert_eq!(view.authority, Authority::Client);
        assert!(!view.frozen);
        assert_eq!(view.violations, 0);
        assert_eq!(view.samples, 91);
        assert_eq!(view.adopted, 91);
        assert_eq!(view.held, 0);
        let view_position = view.position.expect("view position");
        assert_close(view_position.x, end_x, 1e-3);
        assert_close(view_position.y, end_y, 1e-3);

        let count = |prefix: &str| lines.iter().filter(|line| line.starts_with(prefix)).count();
        assert_eq!(count("movement-ready"), 1);
        assert_eq!(count("movement-live"), 1);
        assert_eq!(count("movement-decision"), 1);
        assert_eq!(count("movement-simulation-summary"), 1);
        assert_eq!(lines.len(), 4, "no per-sample log at 20 Hz");
    }

    #[test]
    fn a_teleport_builds_hold_freeze_disconnect_and_desync_without_mutating_position() {
        let mut peer = PeerMovement::new();
        let mut lines = Vec::new();
        peer.observe_input(&movement(0.0, 0.0), 0);
        lines.extend(peer.drain(0));
        assert_eq!(peer.violations(), 0);
        assert!(peer.stream_should_flow());

        for i in 0..20_u64 {
            let at_ms = 50 + i * 50;
            peer.observe_input(&movement(0.0, 900.0), at_ms);
            lines.extend(peer.drain(at_ms));
        }
        assert_eq!(peer.violations(), 20);
        assert_eq!(peer.held(), 20);
        assert_eq!(peer.position(), Some(PlanarPoint::new(0.0, 0.0)));
        assert!(peer.is_frozen());
        assert!(!peer.stream_should_flow());
        assert_eq!(peer.last_action(), Some(CorrectionAction::Disconnect));

        let held: Vec<_> = lines
            .iter()
            .filter(|line| line.starts_with("movement-held"))
            .collect();
        assert_eq!(held.len(), 1, "held is a transition, not per sample");
        let desync: Vec<_> = lines
            .iter()
            .filter(|line| line.starts_with("movement-desync"))
            .collect();
        assert_eq!(
            desync.len(),
            1,
            "desync logged once on the sustained episode"
        );
        let decisions: Vec<_> = lines
            .iter()
            .filter(|line| line.starts_with("movement-decision"))
            .collect();
        assert_eq!(decisions.len(), 4, "accept, hold, freeze, disconnect");
        assert!(decisions[0].contains("action=accept"));
        assert!(decisions[1].contains("action=hold"));
        assert!(decisions[2].contains("action=freeze"));
        assert!(decisions[3].contains("action=disconnect"));
        assert!(decisions[3].contains("stream_flowing=false"));
        assert!(peer.take_disconnect());
        assert!(!peer.take_disconnect(), "flag is consumed once");
    }

    #[test]
    fn a_single_rejection_is_held_and_the_stream_still_flows() {
        let mut peer = PeerMovement::new();
        peer.observe_input(&movement(10.0, 10.0), 0);
        peer.drain(0);
        peer.observe_input(&movement(10.0, 310.0), 50);
        let lines = peer.drain(50);
        assert!(lines.iter().any(|line| line.starts_with("movement-held")));
        assert_eq!(peer.violations(), 1);
        assert_eq!(peer.authority(), Authority::Held);
        assert!(peer.stream_should_flow());
        assert_eq!(peer.last_action(), Some(CorrectionAction::Hold));
    }

    #[test]
    fn pending_queue_is_bounded_and_drops_the_oldest_claims() {
        let mut peer = PeerMovement::new();
        peer.observe_input(&movement(0.0, 0.0), 0);
        peer.drain(0);
        for i in 0..80_u32 {
            let x = f64::from(i) as f32;
            peer.observe_input(&movement(x, 0.0), u64::from(i + 1) * 500);
        }
        assert_eq!(peer.pending_len(), MAX_PENDING_CLAIMS);
        assert_eq!(peer.dropped_inputs(), 80 - MAX_PENDING_CLAIMS as u64);
        // 80 claims i=0..79: the oldest 16 are dropped, so i=16 is first and
        // i=79 is last.
        assert_eq!(peer.pending.front().map(|claim| claim.point.x), Some(16.0));
        assert_eq!(peer.pending.back().map(|claim| claim.point.x), Some(79.0));
        let lines = peer.drain(10_000);
        assert_eq!(peer.pending_len(), 0);
        assert_eq!(peer.samples(), 1 + MAX_PENDING_CLAIMS as u32);
        assert_eq!(peer.violations(), 0);
        assert_eq!(peer.position(), Some(PlanarPoint::new(79.0, 0.0)));
        assert!(lines.iter().any(|line| line.contains("dropped=16")));
    }

    #[test]
    fn an_earlier_timestamp_is_dropped_before_the_simulator() {
        let mut peer = PeerMovement::new();
        peer.observe_input(&movement(0.0, 0.0), 1000);
        peer.drain(1000);
        assert_eq!(peer.position(), Some(PlanarPoint::new(0.0, 0.0)));

        // Earlier than the queued timestamp, with a sub-teleport jump: dropped.
        assert!(peer.observe_input(&movement(0.0, 39.0), 900).is_empty());
        assert_eq!(peer.pending_len(), 0);
        assert_eq!(peer.dropped_nonmonotonic(), 1);
        assert!(peer.drain(1000).is_empty());
        assert_eq!(peer.position(), Some(PlanarPoint::new(0.0, 0.0)));
        assert_eq!(peer.samples(), 1);
        assert_eq!(peer.violations(), 0);

        // A newer timestamp is queued and validated normally.
        peer.observe_input(&movement(0.0, 10.0), 2000);
        peer.drain(2000);
        assert_eq!(peer.position(), Some(PlanarPoint::new(0.0, 10.0)));
        assert_eq!(peer.samples(), 2);
    }

    #[test]
    fn non_monotonic_timestamps_are_dropped_before_the_simulator() {
        let mut peer = PeerMovement::new();
        peer.observe_input(&movement(0.0, 0.0), 0);
        peer.drain(0);
        // A plausible 10 u step over 1 s is adopted.
        peer.observe_input(&movement(0.0, 10.0), 1000);
        peer.drain(1000);
        assert_eq!(peer.position(), Some(PlanarPoint::new(0.0, 10.0)));
        assert_eq!(peer.samples(), 2);
        assert_eq!(peer.violations(), 0);

        // Repeated timestamp with a 39 u jump (< teleport): must not be queued.
        let repeated = peer.observe_input(&movement(0.0, 49.0), 1000);
        assert!(repeated.is_empty());
        assert_eq!(peer.pending_len(), 0);
        assert_eq!(peer.dropped_nonmonotonic(), 1);
        assert!(peer.drain(1000).is_empty());

        // Decreasing timestamp with a 29 u jump (< teleport): also dropped.
        assert!(peer.observe_input(&movement(0.0, -19.0), 500).is_empty());
        assert_eq!(peer.pending_len(), 0);
        assert_eq!(peer.dropped_nonmonotonic(), 2);
        assert_eq!(peer.position(), Some(PlanarPoint::new(0.0, 10.0)));
        assert_eq!(peer.samples(), 2);
        assert_eq!(peer.violations(), 0);

        // A strictly newer timestamp is accepted again.
        peer.observe_input(&movement(0.0, 20.0), 2000);
        peer.drain(2000);
        assert_eq!(peer.position(), Some(PlanarPoint::new(0.0, 20.0)));
        assert_eq!(peer.samples(), 3);

        let summary = peer.drain(10_000);
        assert!(summary.iter().any(|line| {
            line.contains("position=(0.000, 20.000)") && line.contains("dropped_nonmonotonic=2")
        }));
    }

    #[test]
    fn a_seeded_peer_validates_claims_against_the_seed_and_walks_a1() {
        let seed = PlanarPoint::new(9341.441, 2790.1104);
        let mut peer = PeerMovement::with_seed(seed);
        assert_eq!(peer.position(), Some(seed));
        assert_eq!(peer.authority(), Authority::Held);
        assert_eq!(peer.samples(), 0);

        // A far first claim is a teleport from the seed: refused and held,
        // never overwriting the seed blindly. Repeating it 5 times triggers
        // the sustained desync and Freeze decision.
        let mut lines = Vec::new();
        for i in 0..5_u64 {
            let at_ms = i * 50;
            lines.extend(peer.observe_input(&movement(0.0, 0.0), at_ms));
            lines.extend(peer.drain(at_ms));
        }
        assert_eq!(peer.violations(), 5);
        assert_eq!(peer.held(), 5);
        assert_eq!(peer.position(), Some(seed));
        assert_eq!(peer.authority(), Authority::Held);
        assert!(!peer.stream_should_flow());
        assert_eq!(peer.last_action(), Some(CorrectionAction::Freeze));
        assert!(lines.iter().any(|line| line.starts_with("movement-ready")));
        assert!(lines.iter().any(|line| line.starts_with("movement-held")));
        assert!(lines.iter().any(|line| line.starts_with("movement-desync")));
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with("movement-decision") && line.contains("action=hold"))
        );
        assert!(lines.iter().any(|line| {
            line.starts_with("movement-decision") && line.contains("action=freeze")
        }));
        assert!(!lines.iter().any(|line| line.starts_with("movement-live")));

        // A fresh seeded peer walks the real A1 trajectory from the seed: the
        // anchor is within 0.02 u of the spawn wire position and all 91 samples
        // are plausible with zero violations.
        let mut walk = PeerMovement::with_seed(seed);
        let start_x = 9341.434_f32;
        let start_y = 2790.1025_f32;
        let end_x = 9351.501_f32;
        let end_y = 2769.4297_f32;
        let mut walk_lines = Vec::new();
        for i in 0..=90_u32 {
            let fraction = f64::from(i) / 90.0;
            let x =
                (f64::from(start_x) + (f64::from(end_x) - f64::from(start_x)) * fraction) as f32;
            let y =
                (f64::from(start_y) + (f64::from(end_y) - f64::from(start_y)) * fraction) as f32;
            let at_ms = u64::from(i) * 50;
            walk_lines.extend(walk.observe_input(&movement(x, y), at_ms));
            walk_lines.extend(walk.drain(at_ms));
        }
        let position = walk.position().expect("position is set");
        assert_eq!(walk.violations(), 0);
        assert_eq!(walk.held(), 0);
        assert_eq!(walk.adopted(), 91);
        assert_eq!(walk.authority(), Authority::Client);
        assert!(walk.stream_should_flow());
        assert_close(position.x, end_x, 1e-3);
        assert_close(position.y, end_y, 1e-3);
        assert_eq!(
            walk_lines
                .iter()
                .filter(|line| line.starts_with("movement-live"))
                .count(),
            1
        );
    }

    #[test]
    fn movement_force_rejects_claims_freezes_and_releases_to_recover() {
        let seed = PlanarPoint::new(9341.441, 2790.1104);
        let mut peer = PeerMovement::with_seed(seed);
        assert!(peer.apply_movement_force(None).is_empty(), "off is inert");
        peer.observe_input(&movement(seed.x, seed.y), 0);
        let mut lines = peer.drain(0);
        assert_eq!(peer.violations(), 0);
        assert!(peer.stream_should_flow());

        let forced = PlanarPoint::new(9400.5, 2700.25);
        let forced_lines = peer.apply_movement_force(Some(forced));
        assert_eq!(forced_lines.len(), 1);
        assert!(forced_lines[0].starts_with("movement-forced:"));
        assert_eq!(peer.position(), Some(forced));
        assert_eq!(peer.authority(), Authority::Held);
        assert!(peer.apply_movement_force(Some(forced)).is_empty());

        for i in 1..=5_u64 {
            let at_ms = 1000 + i * 50;
            peer.observe_input(&movement(9341.434, 2790.1025), at_ms);
            lines.extend(peer.drain(at_ms));
        }
        assert_eq!(peer.violations(), 5);
        assert_eq!(peer.held(), 5);
        assert_eq!(peer.position(), Some(forced));
        assert_eq!(peer.last_action(), Some(CorrectionAction::Freeze));
        assert!(!peer.stream_should_flow());
        let frozen_view = peer.view();
        assert_eq!(frozen_view.position, Some(forced));
        assert_eq!(frozen_view.authority, Authority::Held);
        assert!(frozen_view.frozen);
        assert_eq!(frozen_view.violations, 5);
        assert_eq!(frozen_view.samples, 6);
        assert_eq!(frozen_view.adopted, 1);
        assert_eq!(frozen_view.held, 5);
        assert_eq!(
            lines
                .iter()
                .filter(|line| line.starts_with("movement-held"))
                .count(),
            1
        );
        assert_eq!(
            lines
                .iter()
                .filter(|line| line.starts_with("movement-desync"))
                .count(),
            1
        );
        assert!(lines.iter().any(|line| {
            line.starts_with("movement-decision")
                && line.contains("action=hold")
                && line.contains("stream_flowing=true")
        }));
        assert!(lines.iter().any(|line| {
            line.starts_with("movement-decision")
                && line.contains("action=freeze")
                && line.contains("stream_flowing=false")
        }));

        let released = peer.apply_movement_force(None);
        assert_eq!(released.len(), 1);
        assert!(released[0].starts_with("movement-force-released:"));
        assert_eq!(peer.position(), Some(seed));
        assert!(!peer.stream_should_flow());
        assert!(peer.apply_movement_force(None).is_empty());

        for i in 0..3_u32 {
            let at_ms = 2000 + u64::from(i) * 50;
            let x = (f64::from(seed.x) + f64::from(i) * 0.05) as f32;
            peer.observe_input(&movement(x, seed.y), at_ms);
            let drained = peer.drain(at_ms);
            if i < 2 {
                assert!(!peer.stream_should_flow());
            } else {
                assert!(peer.stream_should_flow());
                assert_eq!(peer.last_action(), Some(CorrectionAction::Accept));
                assert!(
                    drained.iter().any(|line| {
                        line.starts_with("movement-decision")
                            && line.contains("recovered")
                            && line.contains("stream_flowing=true")
                    }),
                    "recovery logs the stream resuming: {drained:?}"
                );
            }
            lines.extend(drained);
        }
        assert_eq!(peer.violations(), 5);
        assert_eq!(peer.authority(), Authority::Client);
        let view = peer.view();
        assert!(!view.frozen, "3 clean claims clear the frozen view");
        assert_eq!(view.violations, 5);
        assert_eq!(view.samples, 9);
        assert_eq!(view.adopted, 4);
        assert_eq!(view.held, 5);
        assert_eq!(view.authority, Authority::Client);
        assert_eq!(view.position, peer.position());
        let position = peer.position().expect("position restored and adopted");
        assert!(
            (f64::from(position.x) - (f64::from(seed.x) + 0.10)).abs() < 1e-3,
            "position {position:?} near restored seed plus 0.10"
        );
    }

    #[test]
    fn force_off_is_inert_and_unseeded_release_resets_the_fresh_simulator() {
        let mut peer = PeerMovement::with_seed(PlanarPoint::new(10.0, 10.0));
        assert!(!peer.is_force_active());
        assert!(peer.apply_movement_force(None).is_empty());
        assert_eq!(peer.position(), Some(PlanarPoint::new(10.0, 10.0)));
        assert_eq!(peer.authority(), Authority::Held);

        let mut unseeded = PeerMovement::new();
        assert!(unseeded.position().is_none());
        let forced = unseeded.apply_movement_force(Some(PlanarPoint::new(100.0, 100.0)));
        assert_eq!(forced.len(), 1);
        assert!(unseeded.is_force_active());
        unseeded.observe_input(&movement(0.0, 0.0), 0);
        let drained = unseeded.drain(0);
        assert!(drained.iter().any(|line| line.starts_with("movement-held")));
        assert_eq!(unseeded.violations(), 1);
        assert_eq!(unseeded.samples(), 1);

        let released = unseeded.apply_movement_force(None);
        assert_eq!(released.len(), 1);
        assert!(released[0].contains("restore_position=(none)"));
        assert!(!unseeded.is_force_active());
        assert_eq!(unseeded.position(), None);
        assert_eq!(unseeded.authority(), Authority::Unknown);
        assert_eq!(unseeded.samples(), 0);
        assert_eq!(unseeded.adopted(), 0);
        assert_eq!(unseeded.held(), 0);
        assert_eq!(unseeded.violations(), 0);
        assert!(unseeded.stream_should_flow());

        unseeded.observe_input(&movement(10.0, 10.0), 50);
        let after = unseeded.drain(50);
        assert_eq!(unseeded.position(), Some(PlanarPoint::new(10.0, 10.0)));
        assert_eq!(unseeded.authority(), Authority::Client);
        assert_eq!(unseeded.samples(), 1);
        assert_eq!(unseeded.violations(), 0);
        assert!(
            after
                .iter()
                .any(|line| line.starts_with("movement-decision") && line.contains("action=accept"))
        );
    }

    #[test]
    fn observe_gate_feeds_the_gate_without_queueing_a_claim() {
        let mut peer = PeerMovement::new();
        let ready = peer.observe_gate(&movement(1.0, 2.0), 0);
        assert_eq!(ready.len(), 1);
        assert!(ready[0].starts_with("movement-ready"));
        assert!(peer.is_ready());
        assert_eq!(peer.pending_len(), 0);
        assert!(peer.observe_gate(&movement(3.0, 4.0), 50).is_empty());
        assert_eq!(peer.pending_len(), 0);
        assert!(peer.drain(50).is_empty());
        assert_eq!(peer.samples(), 0);
    }

    #[test]
    fn desync_truth_is_the_server_position_before_consume() {
        let mut peer = PeerMovement::new();
        peer.observe_input(&movement(0.0, 0.0), 0);
        let mut lines = peer.drain(0);
        // Five plausible 10 u steps at 1 s intervals: accepted by the simulator
        // (10 u/s, single-sample window), yet each claim is 10 u from the
        // pre-consume truth, so the tracker reports one sustained desync.
        for i in 1..=5_u32 {
            let at_ms = u64::from(i) * 1000;
            let y = (f64::from(i) * 10.0) as f32;
            peer.observe_input(&movement(0.0, y), at_ms);
            lines.extend(peer.drain(at_ms));
        }
        assert_eq!(peer.violations(), 0);
        assert_eq!(peer.held(), 0);
        assert_eq!(peer.adopted(), 6);
        assert_eq!(peer.position(), Some(PlanarPoint::new(0.0, 50.0)));
        assert_eq!(peer.last_action(), Some(CorrectionAction::Accept));
        assert!(!lines.iter().any(|line| line.starts_with("movement-held")));
        assert_eq!(
            lines
                .iter()
                .filter(|line| line.starts_with("movement-desync"))
                .count(),
            1
        );
    }

    #[test]
    fn summary_is_emitted_every_ten_seconds_not_every_sample() {
        let mut peer = PeerMovement::new();
        peer.observe_input(&movement(0.0, 0.0), 0);
        let first = peer.drain(0);
        assert_eq!(
            first
                .iter()
                .filter(|line| line.starts_with("movement-simulation-summary"))
                .count(),
            1
        );
        assert!(
            !peer
                .drain(9_999)
                .iter()
                .any(|line| line.starts_with("movement-simulation-summary"))
        );
        assert_eq!(
            peer.drain(10_000)
                .iter()
                .filter(|line| line.starts_with("movement-simulation-summary"))
                .count(),
            1
        );
        assert!(
            !peer
                .drain(20_000 - 1)
                .iter()
                .any(|line| line.starts_with("movement-simulation-summary"))
        );
        assert_eq!(
            peer.drain(20_000)
                .iter()
                .filter(|line| line.starts_with("movement-simulation-summary"))
                .count(),
            1
        );
    }

    #[test]
    fn placing_replaces_the_simulator_place_and_drops_queued_claims() {
        let mut peer = PeerMovement::new();
        peer.observe_input(&movement(0.0, 0.0), 0);
        peer.drain(0);
        peer.observe_input(&movement(1.0, 0.0), 100);
        assert_eq!(peer.pending_len(), 1);
        peer.place(PlanarPoint::new(10.0, 20.0));
        assert_eq!(peer.pending_len(), 0);
        assert_eq!(peer.position(), Some(PlanarPoint::new(10.0, 20.0)));
    }
}
