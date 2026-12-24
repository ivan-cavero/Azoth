//! The height of a world position, which the wire packs in a `u16`.
//!
//! Both `worldPosAbs` (`codec.alc-replicated-state`) and the client's input
//! (`msg.action-list-receive-input-from-client`) use this form.

/// The lowest height the wire can carry, in world units.
const LOWEST: f32 = -100.0;
/// Distance from the lowest to the highest height.
const RANGE: f32 = 1100.0;
const STEPS: f32 = 65_535.0;

/// The height a wire value stands for.
#[must_use]
pub fn height_from_wire(value: u16) -> f32 {
    f32::from(value) / STEPS * RANGE + LOWEST
}

/// The wire value for a height; one outside the range goes to the nearest end.
#[must_use]
pub fn height_to_wire(height: f32) -> u16 {
    ((height - LOWEST) / RANGE * STEPS).round() as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_match_a_measured_body_and_round_trip() {
        // A live client drew the body of this captured value at 82.73, of which
        // 0.05 came from the relative part.
        assert!((height_from_wire(0x2a84) - 82.69).abs() < 0.01);
        for value in [0, 1, 0x2a84, 0x2bc1, u16::MAX] {
            assert_eq!(height_to_wire(height_from_wire(value)), value);
        }
        assert_eq!(height_to_wire(-500.0), 0);
        assert_eq!(height_to_wire(5_000.0), u16::MAX);
    }
}
