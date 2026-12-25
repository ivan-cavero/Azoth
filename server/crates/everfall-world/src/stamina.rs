//! How often a player can dodge.
//!
//! The client decides by itself and sends the same keys when it refuses, so the server
//! has to count along. The cost and the delay are the game's (`Dodge_Roll`,
//! `SetStaminaRegenDelay`); the rest is from `run-20261224-jump-dodge`.

use core::time::Duration;

const FULL: f32 = 100.0;
const DODGE_COST: f32 = 45.0;
/// Nothing comes back until this long after a dodge began: the dodge and one second.
const REST_MS: u32 = 1500;
/// What comes back per second. shortcut: anything from 17.5 up explains the 21 dodges
/// that were recorded. Measure it with the client's own stamina bar.
const PER_SECOND: f32 = 30.0;
/// A player without stamina cannot dodge until this long after the last dodge began.
const EXHAUSTED_MS: u32 = 2200;

/// A player's stamina.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stamina {
    /// What the last dodge left, and when it began.
    left: f32,
    dodged_ms: u32,
}

impl Stamina {
    pub(crate) const fn full(now_ms: u32) -> Self {
        Self {
            left: FULL,
            dodged_ms: now_ms,
        }
    }

    /// Whether the player ran out of stamina and still catches their breath.
    pub(crate) fn is_exhausted(self, now_ms: u32) -> bool {
        self.left <= 0.0 && now_ms.wrapping_sub(self.dodged_ms) < EXHAUSTED_MS
    }

    /// Spend a dodge. Returns `false` when the player is too tired.
    pub(crate) fn dodge(&mut self, now_ms: u32) -> bool {
        if self.is_exhausted(now_ms) {
            return false;
        }
        let elapsed = now_ms.wrapping_sub(self.dodged_ms);
        let rested = Duration::from_millis(u64::from(elapsed.saturating_sub(REST_MS)));
        let now = (self.left + PER_SECOND * rested.as_secs_f32()).min(FULL);
        self.left = (now - DODGE_COST).max(0.0);
        self.dodged_ms = now_ms;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::Stamina;

    #[test]
    fn the_fourth_dodge_in_a_row_fails_like_the_clients() {
        // Measured presses, in milliseconds, and whether the player dodged.
        let presses = [
            (0, true),
            (4_950, true),
            (16_600, true),
            (21_500, true),
            (26_400, true),
            (31_300, true),
            (35_450, true),
            (39_000, true),
            (39_750, true),
            (40_550, true),
            (41_300, false),
            (42_050, false),
        ];
        let mut stamina = Stamina::full(0);
        for (now_ms, dodged) in presses {
            assert_eq!(stamina.dodge(now_ms), dodged, "at {now_ms} ms");
        }
    }
}
