//! Idle or moving, from sustained net displacement.

/// Position history depth: about one second at the measured 20 Hz input rate.
const INPUT_MOTION_WINDOW_RECORDS: usize = 20;

/// Net displacement over one window that marks walking, in wire units.
/// Walking at about 4.6 u/s yields about 4.6 u net; idle wobble returns to base.
const INPUT_MOTION_ENTER_DISTANCE: f32 = 3.0;

/// Consecutive records above `ENTER_DISTANCE` required to enter `Moving`.
const INPUT_MOTION_ENTER_WINDOWS: usize = 3;

/// Lower net displacement that starts the exit hysteresis, in wire units.
const INPUT_MOTION_EXIT_DISTANCE: f32 = 1.5;

/// Consecutive low-net records (about 0.5 s at 20 Hz) required to leave `Moving`.
const INPUT_MOTION_EXIT_RECORDS: usize = 10;

/// Teleport-scale step that resets the movement window instead of counting as motion.
const INPUT_MOTION_MAX_STEP: f32 = 20.0;

/// Movement state of one channel-1 input observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InputState {
    Idle,
    Moving,
}

impl InputState {
    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Moving => "moving",
        }
    }
}

/// Movement classification from sustained net displacement over about one second.
///
/// Each record is compared with the position about 20 records earlier (~1 s at
/// 20 Hz). Net displacement >= 3.0 wire units on 3 consecutive records enters
/// `Moving` (walking ~4.6 u/s gives ~4.6 u net, while idle oscillation returns
/// toward its base). Once moving, it exits after 10 consecutive records (~0.5 s)
/// at net <= 1.5 u (hysteresis). Steps above 20 u reset the history and state.
/// Sample count is not used as the driver: identical five-sample buffers stay
/// `Idle`, and single-sample moving records can become `Moving`.
#[derive(Debug)]
pub(super) struct MotionTracker {
    last_position: Option<(f32, f32)>,
    history: [(f32, f32); INPUT_MOTION_WINDOW_RECORDS],
    history_next: usize,
    history_len: usize,
    high_windows: usize,
    low_records: usize,
    moving: bool,
}

impl Default for MotionTracker {
    fn default() -> Self {
        Self {
            last_position: None,
            history: [(0.0, 0.0); INPUT_MOTION_WINDOW_RECORDS],
            history_next: 0,
            history_len: 0,
            high_windows: 0,
            low_records: 0,
            moving: false,
        }
    }
}

impl MotionTracker {
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    fn push_position(&mut self, position: (f32, f32)) {
        self.history[self.history_next] = position;
        self.history_next = (self.history_next + 1) % INPUT_MOTION_WINDOW_RECORDS;
        self.history_len = (self.history_len + 1).min(INPUT_MOTION_WINDOW_RECORDS);
    }

    pub(super) fn observe(&mut self, x: f32, y: f32) -> (Option<f32>, Option<f32>) {
        let delta = self.last_position.map(|(px, py)| (x - px, y - py));
        let teleport = delta.is_some_and(|(dx, dy)| {
            dx * dx + dy * dy > INPUT_MOTION_MAX_STEP * INPUT_MOTION_MAX_STEP
        });
        if teleport {
            self.reset();
        } else if self.history_len == INPUT_MOTION_WINDOW_RECORDS {
            let (ox, oy) = self.history[self.history_next];
            let nx = x - ox;
            let ny = y - oy;
            let net = (nx * nx + ny * ny).sqrt();
            if self.moving {
                if net <= INPUT_MOTION_EXIT_DISTANCE {
                    self.low_records = self.low_records.saturating_add(1);
                } else {
                    self.low_records = 0;
                }
                if self.low_records >= INPUT_MOTION_EXIT_RECORDS {
                    self.moving = false;
                    self.high_windows = 0;
                    self.low_records = 0;
                }
            } else if net >= INPUT_MOTION_ENTER_DISTANCE {
                self.high_windows = self.high_windows.saturating_add(1);
                if self.high_windows >= INPUT_MOTION_ENTER_WINDOWS {
                    self.moving = true;
                    self.low_records = 0;
                }
            } else {
                self.high_windows = 0;
            }
        }
        self.push_position((x, y));
        self.last_position = Some((x, y));
        match delta {
            Some((dx, dy)) => (Some(dx), Some(dy)),
            None => (None, None),
        }
    }

    pub(super) const fn is_moving(&self) -> bool {
        self.moving
    }
}
