//! The walker's body. Another agent is measuring the real sizes; defaults are provisional.

/// Maximum drop from one floor to a lower one, in metres. Provisional.
pub const MAX_DROP: f32 = 1.5;

/// Body sizes used while baking and searching, in metres and radians.
///
/// `slope` is the maximum floor slope above horizontal, in radians, not degrees.
/// Every field's default is provisional until the real player body is measured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// Radius of the body around its centre, in metres.
    pub radius: f32,
    /// Total height from feet to head, in metres.
    pub height: f32,
    /// Height of a step that can be walked up or down, in metres.
    pub step: f32,
    /// Maximum walkable floor slope, in radians above horizontal.
    pub slope: f32,
    /// Highest obstacle that can be jumped over, in metres.
    pub jump_height: f32,
    /// Longest horizontal jump from take-off to landing, in metres.
    pub jump_distance: f32,
}

impl Default for Body {
    fn default() -> Self {
        Self {
            radius: 0.35,
            height: 1.8,
            step: 0.4,
            slope: 50.0_f32.to_radians(),
            jump_height: 1.0,
            jump_distance: 2.5,
        }
    }
}
