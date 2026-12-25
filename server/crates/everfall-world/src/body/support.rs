//! What a player has under their feet, told by how their camera rises and sinks.

use everfall_sim::PlanarPoint;

use crate::animation::Motion;

/// The game lets a player fall from this height above the ground.
const FALLS_FROM: f32 = 0.6;
/// A camera that sinks this much in a step, and faster each time, follows a fall and not
/// a slope or a stair.
const FALLS: f32 = 0.125;
const FASTER: f32 = 0.005;
/// A stair down starts slower than this, so a fall that starts from level ground shows
/// earlier.
const MAY_FALL: f32 = 0.085;
const MUCH_FASTER: f32 = 0.022;
/// No slope or stair is this steep.
const SURELY_FALLS: f32 = 0.2;
/// At that moment the body is this far below where the camera shows it, and this much
/// faster.
const FALL_AHEAD: f32 = 0.23;
const FALL_FASTER: f32 = 0.05;
/// A camera that sinks this much less than before follows a body that met something.
const CAUGHT: f32 = 0.05;
/// A camera that rises this much in a step while it goes ahead by less than that follows a
/// player onto a ledge. No jump is that fast.
const CLIMBS: f32 = 0.15;
const STANDING_CLIMBS: f32 = 0.33;
const CLIMBS_IN_PLACE: f32 = 0.1;

/// How the height the camera shows changed in the last steps.
#[derive(Debug, Clone, Copy)]
pub(super) struct Rise {
    seen: Option<f32>,
    /// Upwards, the newest first.
    steps: [f32; 3],
    /// How far the camera went aside in the last step.
    aside: PlanarPoint,
    /// Steps in which the client did not draw, so the next change belongs to all of them.
    unseen: u8,
}

impl Rise {
    pub(super) const NONE: Self = Self {
        seen: None,
        steps: [0.0; 3],
        aside: PlanarPoint::new(0.0, 0.0),
        unseen: 0,
    };

    /// Take the height at which the camera shows the feet, and where it went.
    pub(super) fn take(&mut self, seen: f32, aside: PlanarPoint) {
        let rise = self.seen.map_or(0.0, |before| seen - before);
        if rise == 0.0 && aside.x == 0.0 && aside.y == 0.0 {
            self.unseen = self.unseen.saturating_add(1);
            return;
        }
        let steps = f32::from(core::mem::take(&mut self.unseen).saturating_add(1));
        self.seen = Some(seen);
        self.steps = [rise / steps, self.steps[0], self.steps[1]];
        self.aside = PlanarPoint::new(aside.x / steps, aside.y / steps);
    }

    /// Where a player who climbs faces: the way they go, which is straight at the thing.
    pub(super) fn heading(&self) -> Option<f32> {
        /// A camera that goes less than this in a step tells no direction.
        const CLEAR: f32 = 0.015;
        (self.aside.x.hypot(self.aside.y) > CLEAR).then(|| (-self.aside.x).atan2(self.aside.y))
    }

    pub(super) const fn now(&self) -> f32 {
        if self.unseen == 0 { self.steps[0] } else { 0.0 }
    }

    /// Whether a player who jumped pulls themselves up on something.
    pub(super) fn is_climb(&self, jump: Motion) -> bool {
        let least = match jump {
            Motion::Jump(None) => STANDING_CLIMBS,
            _ => CLIMBS,
        };
        self.now() > least && self.aside.x.hypot(self.aside.y) < CLIMBS_IN_PLACE
    }

    /// Where a player who begins to fall is, and how fast. `above` is how far above the
    /// ground the camera shows them.
    pub(super) fn fall(&self, above: f32) -> Option<(f32, f32)> {
        let [now, before, earlier] = self.steps;
        let faster = now < before - FASTER && before < earlier - FASTER;
        let much_faster = now < before - MUCH_FASTER && before < earlier - MUCH_FASTER;
        let falls =
            (now < -FALLS && faster) || (now < -MAY_FALL && much_faster) || now < -SURELY_FALLS;
        (above > FALLS_FROM && self.unseen == 0 && falls)
            .then(|| (self.seen.unwrap_or(0.0) - FALL_AHEAD, FALL_FASTER - now))
    }

    /// Whether something stopped a fall before the ground.
    pub(super) fn is_caught(&self) -> bool {
        self.unseen == 0 && self.steps[0] > self.steps[1] + CAUGHT
    }
}
