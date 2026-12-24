//! Which movement animation a player shows to the others.
//!
//! The owner's client picks its animation itself and does not tell the server in
//! a part of its input we can read. The server derives it again from how the
//! player moves. States, sequences and durations are the ones the owner's own
//! body went through in `run-20261224-local-pose-timeline`.

use everfall_sim::PlanarPoint;

/// How far a player goes before the way it moves is read. One report covers about
/// 0.27 at a run; the direction of a shorter step is mostly camera noise, and in
/// `run-20261224-remote-run` it made a runner flicker between animations.
const STEP: f32 = 0.25;
/// A player who takes longer than this for one step stands, or barely moves.
const STEP_WITHIN_MS: u32 = 250;
const RUN_START_MS: u32 = 1350;
const RUN_STOP_MS: u32 = 1350;
const STRAFE_STOP_MS: u32 = 350;
/// Cosine of the angle between camera and movement from which the player backs
/// away: 120 degrees. A sideways run was measured to start up to 114 degrees from the
/// camera, and backwards with a side key should be 135. The exact limit is a guess.
const BACKWARDS_COS: f32 = -0.5;

/// One movement animation of the full-body layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    /// Standing.
    Idle,
    /// The first strides of a run.
    RunStart,
    /// Running, for as long as it lasts.
    Run,
    /// Coming to a halt after a run.
    RunStop,
    /// Moving while still facing the camera's way.
    Strafe,
    /// Coming to a halt after a strafe.
    StrafeStop,
}

impl Motion {
    /// The state of the client's `player` script this animation belongs to.
    #[must_use]
    pub const fn state(self) -> u16 {
        const STATE_SPRINT: u16 = 25;
        const STATE_NAV: u16 = 26;
        const STATE_IDLE: u16 = 30;
        match self {
            Self::Idle => STATE_IDLE,
            Self::RunStart | Self::Run => STATE_SPRINT,
            Self::RunStop | Self::Strafe | Self::StrafeStop => STATE_NAV,
        }
    }

    /// The sequence of the client's `player` script that plays it.
    ///
    /// The client's names are `Idle`, `Sprint_Start`, `Sprint` and `Strafe`. The
    /// two stops were seen playing, but their names are not known.
    #[must_use]
    pub const fn sequence(self) -> u16 {
        match self {
            Self::Idle => 1080,
            Self::RunStart => 2793,
            Self::Run => 3049,
            Self::RunStop => 1404,
            Self::Strafe => 2421,
            Self::StrafeStop => 1373,
        }
    }

    /// What follows after `elapsed_ms` of this animation.
    const fn next(self, moving: Option<Direction>, elapsed_ms: u32) -> Self {
        match (moving, self) {
            (Some(Direction::Back), _) => Self::Strafe,
            (Some(Direction::Ahead), Self::RunStart) if elapsed_ms >= RUN_START_MS => Self::Run,
            (Some(Direction::Ahead), Self::RunStart | Self::Run) => self,
            (Some(Direction::Ahead), _) => Self::RunStart,
            (None, Self::RunStart | Self::Run) => Self::RunStop,
            (None, Self::Strafe) => Self::StrafeStop,
            (None, Self::RunStop) if elapsed_ms >= RUN_STOP_MS => Self::Idle,
            (None, Self::StrafeStop) if elapsed_ms >= STRAFE_STOP_MS => Self::Idle,
            (None, _) => self,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    Ahead,
    Back,
}

/// Where a player's camera points, in radians: yaw from +Y, pitch positive downwards.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// Turn around the vertical axis.
    pub yaw: f32,
    /// Tilt.
    pub pitch: f32,
}

impl Look {
    /// The unit vector of this look.
    #[must_use]
    pub fn direction(self) -> [f32; 3] {
        let flat = self.pitch.cos();
        [
            -self.yaw.sin() * flat,
            self.yaw.cos() * flat,
            -self.pitch.sin(),
        ]
    }
}

/// What a player's body does. Times are on the server's millisecond clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// The animation.
    pub motion: Motion,
    /// When the animation began.
    pub motion_since_ms: u32,
    /// When the script state of the animation began, maybe with an earlier animation.
    pub state_since_ms: u32,
    /// Where the body points, in radians from +Y.
    pub yaw: f32,
    /// Where the head points.
    pub look: Look,
}

impl Pose {
    /// A player who stands, facing where the camera looks.
    #[must_use]
    pub const fn standing(look: Look, now_ms: u32) -> Self {
        Self {
            motion: Motion::Idle,
            motion_since_ms: now_ms,
            state_since_ms: now_ms,
            yaw: look.yaw,
            look,
        }
    }
}

/// Follows one player's position to keep its [`Pose`].
#[derive(Debug, Clone, PartialEq)]
pub struct Gait {
    /// Where the current step began, and when.
    step_from: PlanarPoint,
    step_since_ms: u32,
    moving: Option<Direction>,
    pose: Pose,
}

impl Gait {
    /// A player first seen here, standing.
    #[must_use]
    pub const fn new(feet: PlanarPoint, look: Look, now_ms: u32) -> Self {
        Self {
            step_from: feet,
            step_since_ms: now_ms,
            moving: None,
            pose: Pose::standing(look, now_ms),
        }
    }

    /// Take the player's place at `now_ms` and return its pose.
    pub fn observe(&mut self, feet: PlanarPoint, look: Look, now_ms: u32) -> Pose {
        let (dx, dy) = (feet.x - self.step_from.x, feet.y - self.step_from.y);
        let stepped = dx.hypot(dy) >= STEP;
        if stepped {
            let heading = (-dx).atan2(dy);
            self.moving = if (heading - look.yaw).cos() < BACKWARDS_COS {
                self.pose.yaw = look.yaw;
                Some(Direction::Back)
            } else {
                self.pose.yaw = heading;
                Some(Direction::Ahead)
            };
        }
        let late = now_ms.wrapping_sub(self.step_since_ms) >= STEP_WITHIN_MS;
        if late && !stepped {
            self.moving = None;
        }
        if stepped || late {
            self.step_from = feet;
            self.step_since_ms = now_ms;
        }
        let moving = self.moving;
        let pose = &mut self.pose;
        pose.look = look;
        let next = pose
            .motion
            .next(moving, now_ms.wrapping_sub(pose.motion_since_ms));
        if next != pose.motion {
            if next.state() != pose.motion.state() {
                pose.state_since_ms = now_ms;
            }
            pose.motion = next;
            pose.motion_since_ms = now_ms;
        }
        *pose
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AHEAD: Look = Look {
        yaw: 0.0,
        pitch: 0.0,
    };

    /// Walk `(dx, dy)` every 50 ms from 0 to `until_ms`, then stand until `end_ms`.
    /// Returns each animation with the time it began.
    fn timeline(dx: f32, dy: f32, until_ms: u32, end_ms: u32) -> Vec<(Motion, u32, u32)> {
        let mut feet = PlanarPoint::new(100.0, 100.0);
        let mut gait = Gait::new(feet, AHEAD, 0);
        let mut seen: Vec<(Motion, u32, u32)> = Vec::new();
        for now in (0..=end_ms).step_by(10) {
            if now > 0 && now <= until_ms && now % 50 == 0 {
                feet = PlanarPoint::new(feet.x + dx, feet.y + dy);
            }
            let pose = gait.observe(feet, AHEAD, now);
            if seen.last().is_none_or(|last| last.0 != pose.motion) {
                seen.push((pose.motion, pose.motion_since_ms, pose.state_since_ms));
            }
        }
        seen
    }

    #[test]
    fn a_run_starts_lasts_stops_and_stands() {
        assert_eq!(
            timeline(0.0, 0.27, 3000, 6000),
            [
                (Motion::Idle, 0, 0),
                (Motion::RunStart, 50, 50),
                (Motion::Run, 1400, 50),
                (Motion::RunStop, 3250, 3250),
                (Motion::Idle, 4600, 4600),
            ]
        );
    }

    #[test]
    fn backing_away_is_a_strafe_in_one_state() {
        assert_eq!(
            timeline(0.0, -0.2, 1000, 3000),
            [
                (Motion::Idle, 0, 0),
                (Motion::Strafe, 100, 100),
                (Motion::StrafeStop, 1250, 100),
                (Motion::Idle, 1600, 1600),
            ]
        );
    }

    #[test]
    fn the_body_turns_to_the_movement_and_keeps_facing_there() {
        let mut gait = Gait::new(PlanarPoint::new(0.0, 0.0), AHEAD, 0);
        // To the right of the camera: -90 degrees from +Y.
        let right = PlanarPoint::new(0.27, 0.0);
        for now in [50, 5000] {
            let pose = gait.observe(right, AHEAD, now);
            assert!((pose.yaw + core::f32::consts::FRAC_PI_2).abs() < 0.001);
        }
        // Straight back: the body keeps the camera's heading.
        let pose = gait.observe(PlanarPoint::new(0.27, -0.27), AHEAD, 5050);
        assert_eq!(pose.motion, Motion::Strafe);
        assert!(pose.yaw.abs() < 0.001);
    }

    /// A sideways run that slowed down early, as the server saw it in
    /// `run-20261224-remote-run`. It used to change animation six times.
    #[test]
    fn a_run_that_slows_down_does_not_flicker() {
        let look = Look {
            yaw: -2.7,
            pitch: 0.0,
        };
        let path = [
            (639, 9344.282, 2770.931),
            (661, 9343.792, 2770.826),
            (717, 9343.459, 2770.749),
            (783, 9343.135, 2770.6),
            (988, 9342.931, 2770.501),
            (1452, 9342.805, 2770.438),
        ];
        let mut feet = PlanarPoint::new(9344.493, 2770.84);
        let mut gait = Gait::new(feet, look, 451);
        let mut seen = vec![Motion::Idle];
        for now in 452..4000 {
            if let Some(&(_, x, y)) = path.iter().find(|place| place.0 == now) {
                feet = PlanarPoint::new(x, y);
            }
            let motion = gait.observe(feet, look, now).motion;
            if seen.last() != Some(&motion) {
                seen.push(motion);
            }
        }
        assert_eq!(
            seen,
            [
                Motion::Idle,
                Motion::RunStart,
                Motion::RunStop,
                Motion::Idle
            ]
        );
    }

    #[test]
    fn camera_noise_is_not_a_step() {
        assert_eq!(timeline(0.0, 0.0, 1000, 2000), [(Motion::Idle, 0, 0)]);
        let mut gait = Gait::new(PlanarPoint::new(0.0, 0.0), AHEAD, 0);
        for now in 1..100 {
            let feet = PlanarPoint::new(if now % 2 == 0 { 0.02 } else { -0.02 }, 0.0);
            assert_eq!(gait.observe(feet, AHEAD, now * 50).motion, Motion::Idle);
        }
    }
}
