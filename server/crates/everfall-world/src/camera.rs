//! Where a player stands, from the camera position their client reports.
//!
//! The position in the client's input (`0x635`) is the camera, which orbits a
//! point above the player. Measured in `run-20261224-camera-position`.
//!
//! shortcut: this is the normal follow camera. If the client reports another
//! distance while aiming or against a wall, the body is off by the difference.

/// Distance from the orbit point back to the camera.
const BACK: f32 = 3.0;
/// How far the camera sits to the player's right.
const RIGHT: f32 = 0.5;
/// Height of the orbit point above the player's feet.
const ABOVE: f32 = 1.66;

/// What to add to a camera position to get the player's feet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraToFeet {
    /// Along world x.
    pub dx: f32,
    /// Along world y.
    pub dy: f32,
    /// Along the height.
    pub dz: f32,
}

impl CameraToFeet {
    /// The offset for a camera with this yaw (from +Y) and pitch, in radians.
    #[must_use]
    pub fn new(yaw: f32, pitch: f32) -> Self {
        let (forward_x, forward_y) = (-yaw.sin(), yaw.cos());
        let back = BACK * pitch.cos();
        Self {
            dx: back * forward_x - RIGHT * forward_y,
            dy: back * forward_y + RIGHT * forward_x,
            dz: -ABOVE - BACK * pitch.sin(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One player stood still at this point while the camera turned.
    const FEET: [f32; 3] = [9350.184, 2773.256, 87.59];

    #[test]
    #[expect(
        clippy::excessive_precision,
        reason = "the values are written as the server log printed them"
    )]
    fn every_measured_camera_angle_gives_the_same_feet() {
        // yaw, pitch, then the camera position the client sent.
        let measured: [[f32; 5]; 7] = [
            [-2.6885, 0.0, 9348.4209, 2775.7349, 89.250],
            [-2.9503, 0.0, 9349.1221, 2776.1067, 89.250],
            [3.0711, 0.0, 9349.8955, 2776.2839, 89.250],
            [2.8094, 0.0, 9350.6895, 2776.2554, 89.250],
            [2.8094, 0.1309, 9350.6807, 2776.2312, 89.636],
            [2.8094, -0.1309, 9350.6807, 2776.2312, 88.847],
            [2.5476, 0.0, 9351.4482, 2776.0222, 89.250],
        ];
        for [yaw, pitch, x, y, z] in measured {
            let offset = CameraToFeet::new(yaw, pitch);
            let feet = [x + offset.dx, y + offset.dy, z + offset.dz];
            for (got, want) in feet.into_iter().zip(FEET) {
                assert!(
                    (got - want).abs() < 0.02,
                    "yaw {yaw} pitch {pitch}: {feet:?}"
                );
            }
        }
    }
}
