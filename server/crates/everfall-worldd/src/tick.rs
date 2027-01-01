//! Fixed 20 ms world tick schedule and duration accounting.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use everfall_net::Server;

use crate::config::{MovementForce, MovementForceLever};
use crate::input_log::InputLog;
use crate::log;
use crate::sessions::Sessions;
use crate::{clock_ms, elapsed_ms};

/// The fixed world tick period.
pub(crate) const WORLD_TICK_PERIOD: Duration = Duration::from_millis(20);

/// Log one duration summary every 3,000 ticks (60 s at 20 ms).
pub(crate) const TICK_SUMMARY_EVERY: u64 = 3_000;

/// Absolute-deadline schedule for the 20 ms world tick.
#[derive(Debug)]
pub(crate) struct TickSchedule {
    start: Instant,
    period: Duration,
    next: u64,
    overruns: u64,
}

impl TickSchedule {
    /// Start a 20 ms schedule whose deadlines are measured from `start`.
    pub(crate) fn new(start: Instant) -> Self {
        Self {
            start,
            period: WORLD_TICK_PERIOD,
            next: 0,
            overruns: 0,
        }
    }

    /// Return the next tick index when its absolute deadline has arrived,
    /// advancing the schedule by one tick.
    pub(crate) fn due(&mut self, now: Instant) -> Option<u64> {
        self.due_elapsed(now.saturating_duration_since(self.start))
    }

    /// Return how long until the next tick deadline (zero when already due).
    pub(crate) fn wait(&self, now: Instant) -> Duration {
        self.wait_elapsed(now.saturating_duration_since(self.start))
    }

    /// Ticks that started after their absolute deadline.
    pub(crate) fn overruns(&self) -> u64 {
        self.overruns
    }

    fn due_elapsed(&mut self, elapsed: Duration) -> Option<u64> {
        let deadline = self.deadline(self.next);
        if elapsed < deadline {
            return None;
        }
        let index = self.next;
        self.next = self.next.saturating_add(1);
        if elapsed > deadline {
            self.overruns = self.overruns.saturating_add(1);
        }
        Some(index)
    }

    fn wait_elapsed(&self, elapsed: Duration) -> Duration {
        self.deadline(self.next).saturating_sub(elapsed)
    }

    fn deadline(&self, index: u64) -> Duration {
        let nanos = self.period.as_nanos().saturating_mul(u128::from(index));
        Duration::from_nanos(u64::try_from(nanos).unwrap_or(u64::MAX))
    }
}

/// Duration counters for `world_tick`.
#[derive(Debug, Default)]
pub(crate) struct TickStats {
    ticks: u64,
    overruns: u64,
    max_duration: Duration,
    total_duration: Duration,
}

impl TickStats {
    /// Start empty duration counters.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    fn record(&mut self, index: u64, duration: Duration, schedule_overruns: u64) -> Vec<String> {
        self.ticks = self.ticks.saturating_add(1);
        self.total_duration = self.total_duration.saturating_add(duration);
        if duration > self.max_duration {
            self.max_duration = duration;
        }
        let mut lines = Vec::new();
        if duration > WORLD_TICK_PERIOD {
            self.overruns = self.overruns.saturating_add(1);
            lines.push(format!(
                "world tick overrun: index={index} duration_us={} budget_us={}",
                duration.as_micros(),
                WORLD_TICK_PERIOD.as_micros()
            ));
        }
        if self.ticks.is_multiple_of(TICK_SUMMARY_EVERY) {
            let avg_us = self.total_duration.as_micros() / u128::from(self.ticks);
            lines.push(format!(
                "world tick summary: ticks={} overruns={} schedule_overruns={schedule_overruns} max_us={} avg_us={avg_us}",
                self.ticks,
                self.overruns,
                self.max_duration.as_micros()
            ));
        }
        lines
    }
}

/// Run one world tick, draining pending movement claims, and record its duration.
///
/// Applies each peer's stream pause/resume state to its `RepSession` and retires
/// a peer from `Sessions` when its policy computes `Disconnect`; the returned
/// addresses are the peers the driver must also remove from `InputLog` and the
/// DTLS `Server`. Remote positions follow the accepted movement for the tick. REP
/// pacing, deadlines, plan rungs, journal, time and ACKs are unchanged here, and
/// the measured duration excludes transport sends and pacing.
pub(crate) fn world_tick(
    index: u64,
    schedule_overruns: u64,
    stats: &mut TickStats,
    sessions: &mut Sessions,
    now_ms: u64,
    clock_ms: u32,
    movement_force: Option<MovementForce>,
) -> Vec<SocketAddr> {
    let started = Instant::now();
    for (peer, line) in sessions.apply_movement_force(movement_force) {
        log::log_peer(peer, format_args!("{line}"));
    }
    let outcome = sessions.drain_movement(now_ms, clock_ms);
    for (peer, line) in outcome.lines {
        log::log_peer(peer, format_args!("{line}"));
    }
    let mut disconnected = Vec::new();
    for peer in outcome.disconnect {
        if sessions.remove(peer) {
            log::log_peer(
                peer,
                format_args!("movement-disconnect: retired from sessions after Disconnect"),
            );
            disconnected.push(peer);
        }
    }
    const TRIAL_RADIUS: f64 = 50.0;
    sessions.advance_test_creature(now_ms, clock_ms);
    for (peer, line) in sessions.refresh_remote_actors(TRIAL_RADIUS) {
        log::log_peer(peer, format_args!("{line}"));
    }
    if index > 0 && index.is_multiple_of(500) {
        for (peer, count, ready, changes) in sessions.nearby_counts(TRIAL_RADIUS) {
            log::log_peer(
                peer,
                format_args!(
                    "aoi: radius={TRIAL_RADIUS} nearby_actors={count} ready_actors={ready} entered={} moved={} left={}",
                    changes.entered, changes.moved, changes.left
                ),
            );
        }
        let registry = sessions.world_state();
        let frozen = registry.peers().filter(|(_, view)| view.frozen).count();
        log::log(format_args!(
            "world-state: peers={} frozen={frozen}",
            registry.len()
        ));
    }
    let duration = started.elapsed();
    for line in stats.record(index, duration, schedule_overruns) {
        log::log(format_args!("{line}"));
    }
    disconnected
}

/// Run the due 20 ms world tick and retire any peer it disconnected from the
/// transport and input log as well as from `Sessions`.
pub(crate) fn run_world_tick(
    sessions: &mut Sessions,
    server: &mut Server,
    input_logs: &mut HashMap<SocketAddr, InputLog>,
    tick: &mut TickSchedule,
    tick_stats: &mut TickStats,
    movement_force: &mut MovementForceLever,
    start: Instant,
) {
    if let Some(index) = tick.due(Instant::now()) {
        let (forced, notice) = movement_force.read();
        if let Some(notice) = notice {
            log::log(format_args!("{notice}"));
        }
        let disconnected = world_tick(
            index,
            tick.overruns(),
            tick_stats,
            sessions,
            elapsed_ms(start),
            clock_ms(start),
            forced,
        );
        for peer in disconnected {
            input_logs.remove(&peer);
            let removed = server.remove(peer);
            log::log_peer(
                peer,
                format_args!("movement-disconnect: retired from server={removed}"),
            );
        }
    }
}

/// Combine the next world-tick deadline with the session deadline. The socket
/// wait must never be zero (Windows rejects `set_read_timeout(Some(0))`).
pub(crate) fn step_timeout(tick_wait: Duration, session_wait_ms: u64) -> Duration {
    tick_wait
        .min(Duration::from_millis(session_wait_ms))
        .max(Duration::from_millis(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn schedule() -> TickSchedule {
        TickSchedule::new(Instant::now())
    }

    #[test]
    fn due_returns_indices_at_fixed_20ms_deadlines() {
        let mut schedule = schedule();
        assert_eq!(schedule.due_elapsed(Duration::from_millis(0)), Some(0));
        assert_eq!(schedule.due_elapsed(Duration::from_millis(20)), Some(1));
        assert_eq!(schedule.due_elapsed(Duration::from_millis(40)), Some(2));
        assert_eq!(schedule.due_elapsed(Duration::from_millis(59)), None);
        assert_eq!(schedule.overruns(), 0);
        assert_eq!(
            schedule.wait_elapsed(Duration::from_millis(59)),
            Duration::from_millis(1)
        );
    }

    #[test]
    fn ten_thousand_ticks_do_not_drift() {
        let mut schedule = schedule();
        assert_eq!(schedule.due_elapsed(Duration::from_millis(1)), Some(0));
        assert_eq!(schedule.overruns(), 1);
        for index in 1..10_000u64 {
            let elapsed = Duration::from_millis(index * 20);
            assert_eq!(schedule.due_elapsed(elapsed), Some(index));
        }
        assert_eq!(schedule.next, 10_000);
        assert_eq!(
            schedule.wait_elapsed(Duration::from_millis(200_000 - 1)),
            Duration::from_millis(1)
        );
        assert_eq!(schedule.overruns(), 1);
    }

    #[test]
    fn a_100ms_stall_yields_one_tick_per_call_and_counts_overruns() {
        let mut schedule = schedule();
        let stalled = Duration::from_millis(100);
        for expected in 0..=5u64 {
            assert_eq!(schedule.due_elapsed(stalled), Some(expected));
        }
        assert_eq!(schedule.due_elapsed(stalled), None);
        assert_eq!(schedule.overruns(), 5);
        assert_eq!(schedule.next, 6);
    }

    #[test]
    fn tick_stats_count_duration_overruns_and_summaries() {
        let mut stats = TickStats::new();
        assert!(stats.record(0, Duration::from_millis(1), 0).is_empty());
        assert_eq!(stats.ticks, 1);
        assert_eq!(stats.overruns, 0);
        assert_eq!(stats.max_duration, Duration::from_millis(1));
        let overrun = stats.record(1, Duration::from_millis(25), 2);
        assert_eq!(
            overrun,
            vec!["world tick overrun: index=1 duration_us=25000 budget_us=20000"]
        );
        assert_eq!(stats.ticks, 2);
        assert_eq!(stats.overruns, 1);
        assert_eq!(stats.max_duration, Duration::from_millis(25));

        let mut summary = TickStats::new();
        for index in 0..TICK_SUMMARY_EVERY {
            let lines = summary.record(index, Duration::from_micros(100), 3);
            if index + 1 == TICK_SUMMARY_EVERY {
                assert_eq!(
                    lines,
                    vec![
                        "world tick summary: ticks=3000 overruns=0 schedule_overruns=3 max_us=100 avg_us=100"
                    ]
                );
            } else {
                assert!(lines.is_empty(), "no summary before 3000 ticks");
            }
        }
        assert_eq!(summary.ticks, TICK_SUMMARY_EVERY);
        assert_eq!(summary.overruns, 0);
        assert_eq!(summary.total_duration, Duration::from_millis(300));

        for index in TICK_SUMMARY_EVERY..TICK_SUMMARY_EVERY * 2 {
            let lines = summary.record(index, Duration::from_micros(100), 7);
            if index + 1 == TICK_SUMMARY_EVERY * 2 {
                assert_eq!(
                    lines,
                    vec![
                        "world tick summary: ticks=6000 overruns=0 schedule_overruns=7 max_us=100 avg_us=100"
                    ]
                );
            } else {
                assert!(lines.is_empty(), "no summary before 6000 ticks");
            }
        }
        assert_eq!(summary.ticks, TICK_SUMMARY_EVERY * 2);
    }

    #[test]
    fn world_tick_records_one_measured_tick() {
        let mut stats = TickStats::new();
        let mut sessions = Sessions::new(crate::sessions::TrialConfig::default(), Vec::new());
        let disconnected = world_tick(0, 0, &mut stats, &mut sessions, 0, 0, None);
        assert!(disconnected.is_empty());
        assert_eq!(stats.ticks, 1);
    }

    #[test]
    fn step_timeout_combines_tick_and_session_deadlines_without_zero() {
        assert_eq!(
            step_timeout(Duration::from_millis(19), 4),
            Duration::from_millis(4)
        );
        assert_eq!(
            step_timeout(Duration::from_millis(7), 20),
            Duration::from_millis(7)
        );
        assert_eq!(step_timeout(Duration::ZERO, 20), Duration::from_millis(1));
        assert_eq!(
            step_timeout(Duration::from_millis(19), 0),
            Duration::from_millis(1)
        );
        assert_eq!(
            step_timeout(Duration::from_millis(20), 0),
            Duration::from_millis(1)
        );
        assert_eq!(
            step_timeout(Duration::from_millis(20), 20),
            Duration::from_millis(20)
        );
    }
}
