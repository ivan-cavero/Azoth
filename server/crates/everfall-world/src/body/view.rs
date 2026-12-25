//! Where a camera says the feet are.

use everfall_sim::PlanarPoint;
use everfall_wire::InputFrame;

/// How far the camera sits to the player's right.
pub(super) const RIGHT: f32 = 0.5;

/// The directions of a camera, on the ground.
pub(super) struct View {
    pub(super) forward: PlanarPoint,
    pub(super) right: PlanarPoint,
    /// How much of the camera distance lies along the ground.
    pub(super) flat: f32,
}

impl View {
    pub(super) fn new(frame: &InputFrame) -> Self {
        let (sin, cos) = frame.yaw.sin_cos();
        Self {
            forward: PlanarPoint::new(-sin, cos),
            right: PlanarPoint::new(cos, sin),
            flat: frame.pitch.cos().max(0.05),
        }
    }

    /// The feet of a player whose camera is `distance` away.
    pub(super) fn feet(&self, frame: &InputFrame, distance: f32) -> PlanarPoint {
        let back = distance * self.flat;
        PlanarPoint::new(
            frame.camera[0] + back * self.forward.x - RIGHT * self.right.x,
            frame.camera[1] + back * self.forward.y - RIGHT * self.right.y,
        )
    }
}

pub(super) fn dot(a: PlanarPoint, b: PlanarPoint) -> f32 {
    a.x * b.x + a.y * b.y
}

pub(super) fn length(a: PlanarPoint) -> f32 {
    a.x.hypot(a.y)
}

pub(super) fn minus(a: PlanarPoint, b: PlanarPoint) -> PlanarPoint {
    PlanarPoint::new(a.x - b.x, a.y - b.y)
}
