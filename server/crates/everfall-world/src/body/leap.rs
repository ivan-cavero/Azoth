//! The height of a player in the air, which the camera follows too late to tell.

use crate::animation::Way;

/// Height above the start of a jump, step by step: on the run and from standing.
const RUNNING_JUMP: [f32; 17] = [
    0.0, 0.0, 0.09, 0.33, 0.53, 0.70, 0.83, 0.93, 0.98, 0.97, 0.92, 0.85, 0.75, 0.63, 0.48, 0.31,
    0.11,
];
const STANDING_JUMP: [f32; 19] = [
    0.0, 0.0, 0.0, 0.0, 0.0, 0.18, 0.49, 0.79, 1.02, 1.15, 1.17, 1.16, 1.10, 1.00, 0.84, 0.64,
    0.41, 0.17, 0.0,
];
/// How far a player falls in the first step after a jump that found no ground, and how much
/// further in each step after it: 9.8 m/s² in steps of 50 ms.
const FALL_STEP: f32 = 0.22;
const GRAVITY_STEP: f32 = 0.0245;
/// The camera of a frame was placed this many steps before the pose its keys lead to.
const CAMERA_BEHIND: u8 = 2;
/// Whoever found no ground after this many steps is not in the air.
const LONGEST: u8 = 100;
/// The body lands this far above the ground.
const LANDS: f32 = 0.15;

/// How a player got into the air.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Start {
    Running,
    Standing,
    /// Falling, this far per step at first.
    Falling(f32),
}

/// A way through the air.
#[derive(Debug, Clone, Copy)]
pub(super) struct Leap {
    /// Height it started from.
    from: f32,
    start: Start,
    steps: u8,
}

impl Leap {
    pub(super) const fn jump(from: f32, way: Option<Way>) -> Self {
        Self {
            from,
            start: match way {
                None => Start::Standing,
                Some(_) => Start::Running,
            },
            steps: 0,
        }
    }

    pub(super) const fn fall(from: f32, speed: f32) -> Self {
        Self {
            from,
            start: Start::Falling(speed),
            steps: 0,
        }
    }

    pub(super) fn is_fall(self) -> bool {
        matches!(self.start, Start::Falling(_))
    }

    /// Whether this leap is past its highest point.
    pub(super) fn comes_down(self) -> bool {
        let highest = match self.start {
            Start::Running => RUNNING_JUMP.len() / 2,
            Start::Standing => STANDING_JUMP.len() / 2,
            Start::Falling(_) => 0,
        };
        self.steps > CAMERA_BEHIND && usize::from(self.steps - CAMERA_BEHIND) > highest + 2
    }

    /// Whether the next step brings the player down on `floor`.
    pub(super) fn lands(mut self, floor: Option<f32>) -> bool {
        self.next(floor.map(|floor| floor + LANDS)).is_none()
    }

    /// The height in the next step, or `None` once the player is back on `floor`.
    pub(super) fn next(&mut self, floor: Option<f32>) -> Option<f32> {
        let (arc, speed, behind): (&[f32], f32, u8) = match self.start {
            Start::Running => (&RUNNING_JUMP, FALL_STEP, CAMERA_BEHIND),
            Start::Standing => (&STANDING_JUMP, FALL_STEP, CAMERA_BEHIND),
            Start::Falling(speed) => (&[], speed, 0),
        };
        let step = usize::from(self.steps.saturating_sub(behind));
        self.steps += 1;
        let height = self.from
            + arc.get(step).copied().unwrap_or_else(|| {
                let after = f32::from(u8::try_from(step - arc.len()).unwrap_or(u8::MAX));
                -speed * after - GRAVITY_STEP * after * after / 2.0
            });
        let landed = match floor {
            Some(floor) => (self.is_fall() || self.comes_down()) && height <= floor,
            None => step + 1 >= arc.len(),
        };
        (!landed && self.steps < LONGEST).then_some(height)
    }
}
