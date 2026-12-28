//! The time of a body, as its client counts it.
//!
//! A client steps every 50 ms and numbers its steps (measured 49.98 to 50.001 ms over five
//! recordings of `run-20261228-weapon-observer-live2`), but its messages arrive unevenly. What a
//! player does lasts so many steps, so a clock that followed the arrivals even by a millisecond
//! would end a dodge or a swing a step sooner or later than the client does.

use super::STEP_MS;

/// Steps may arrive this much ahead of the server's time, so nobody gains more than this by
/// counting faster.
const LEAD_MS: i32 = 250;
/// Later than this the client paused, and its steps did not go on.
const PAUSED_MS: i32 = 1_000;
/// Every message of so many steps has to be two steps early or late before the clock is set.
const JUDGED_STEPS: u8 = 20;

#[derive(Debug, Clone, Copy)]
pub(super) struct Clock {
    at_ms: u32,
    /// How late the most punctual of the last steps was, and how many those are.
    late_ms: i32,
    steps: u8,
}

impl Clock {
    pub(super) const fn new(now_ms: u32) -> Self {
        Self {
            at_ms: now_ms,
            late_ms: i32::MAX,
            steps: 0,
        }
    }

    pub(super) const fn at_ms(&self) -> u32 {
        self.at_ms
    }

    /// Count `steps` that arrive at `now_ms`. Returns `false`, and counts none, when they cannot
    /// have happened yet.
    pub(super) fn count(&mut self, steps: u16, now_ms: u32) -> bool {
        const STEP: i32 = STEP_MS.cast_signed();
        let passed = now_ms.wrapping_sub(self.at_ms).cast_signed();
        let possible = passed.saturating_add(LEAD_MS) / STEP;
        // The number can leap. The time cannot.
        let counted = i32::from(steps).min(possible);
        if counted < 1 {
            return false;
        }
        let late = passed - counted * STEP;
        self.late_ms = self.late_ms.min(late);
        self.steps += 1;
        // The clock is set by whole steps, and never back, or what goes on now would get longer
        // or have begun in the future.
        let set = if late > PAUSED_MS {
            late / STEP
        } else if self.steps < JUDGED_STEPS {
            0
        } else if self.late_ms < -2 * STEP {
            -1
        } else if self.late_ms >= 2 * STEP {
            self.late_ms / STEP
        } else {
            0
        };
        if set != 0 || self.steps >= JUDGED_STEPS {
            (self.late_ms, self.steps) = (i32::MAX, 0);
        }
        self.at_ms = self
            .at_ms
            .wrapping_add_signed(counted.saturating_add(set).saturating_mul(STEP));
        true
    }
}
