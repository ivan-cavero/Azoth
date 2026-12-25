//! Checks the posture the keys tell against the height of the camera.
//!
//! A posture key toggles, so one key the server read in another way would leave the player
//! lying for everybody else from then on. The camera stands clearly lower over a player who
//! lies down (`run-20261224-movement-set`), which tells the posture a moment later.

use crate::animation::Posture;

use super::{CROUCHING, PRONE, STANDING};

/// Steps until the camera has settled at the height of a new posture, and until it is no
/// use to look any longer.
const SETTLES: u32 = 30;
const GIVES_UP: u32 = 80;
/// So many steps in a row must show the same other posture. A camera on its way from one
/// height to another passes by the heights between them.
const AGREE: u32 = 8;
/// A height this near to that of a posture shows it, and this far from it denies it.
const SHOWS: f32 = 0.08;
const DENIES: f32 = 0.17;

/// A posture that was just taken and that the camera has not confirmed.
#[derive(Debug, Clone, Copy)]
pub(super) struct Unconfirmed {
    steps: u32,
    /// The posture to check, and the other one the camera showed, for how many steps.
    held: Posture,
    shown: Option<(Posture, u32)>,
    /// How far above the ground the player stood before.
    pub(super) on_top: f32,
}

impl Unconfirmed {
    pub(super) const fn new(held: Posture, on_top: f32) -> Self {
        Self {
            steps: 0,
            held,
            shown: None,
            on_top,
        }
    }

    /// Another key came while this waited: look again, from the same place.
    pub(super) const fn again(self, held: Posture) -> Self {
        Self::new(held, self.on_top)
    }

    /// Take a step in which the camera orbits `orbit` above the feet, if that is known.
    pub(super) fn take(&mut self, held: Posture, orbit: Option<f32>) -> Verdict {
        if held != self.held {
            *self = self.again(held);
        }
        self.steps += 1;
        if self.steps > GIVES_UP {
            return Verdict::Holds;
        }
        let Some(orbit) = orbit.filter(|_| self.steps > SETTLES) else {
            return Verdict::Unknown;
        };
        let shows = |posture| (orbit - height(posture)).abs();
        if shows(held) < SHOWS {
            return Verdict::Holds;
        }
        let other = [Posture::Stand, Posture::Crouch, Posture::Prone]
            .into_iter()
            .find(|&posture| shows(posture) < SHOWS && shows(held) > DENIES);
        self.shown = other.map(|posture| match self.shown {
            Some((before, count)) if before == posture => (posture, count + 1),
            _ => (posture, 1),
        });
        match self.shown {
            Some((posture, AGREE..)) => Verdict::Is(posture),
            _ => Verdict::Unknown,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Verdict {
    Unknown,
    Holds,
    /// The player holds this posture instead.
    Is(Posture),
}

/// Height of the point the camera orbits above the feet.
pub(super) const fn height(posture: Posture) -> f32 {
    match posture {
        Posture::Stand => STANDING,
        Posture::Crouch => CROUCHING,
        Posture::Prone => PRONE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verdict(held: Posture, orbit: f32) -> Verdict {
        let mut check = Unconfirmed::new(held, 0.0);
        (0..GIVES_UP)
            .map(|_| check.take(held, Some(orbit)))
            .find(|&verdict| verdict != Verdict::Unknown)
            .unwrap_or(Verdict::Unknown)
    }

    #[test]
    fn a_high_camera_does_not_belong_to_a_player_who_lies() {
        assert_eq!(verdict(Posture::Prone, 1.66), Verdict::Is(Posture::Stand));
        assert_eq!(verdict(Posture::Stand, 0.79), Verdict::Is(Posture::Prone));
        assert_eq!(verdict(Posture::Prone, 0.99), Verdict::Is(Posture::Crouch));
    }

    #[test]
    fn a_camera_that_rises_past_a_crouch_does_not_show_one() {
        let mut check = Unconfirmed::new(Posture::Prone, 0.0);
        for _ in 0..SETTLES {
            check.take(Posture::Prone, Some(PRONE));
        }
        for step in 0..60_u8 {
            let orbit = (PRONE + 0.07 * f32::from(step)).min(STANDING);
            let verdict = check.take(Posture::Stand, Some(orbit));
            assert!(!matches!(verdict, Verdict::Is(_)), "step {step}");
        }
    }

    #[test]
    fn a_height_between_two_postures_changes_nothing() {
        assert_eq!(verdict(Posture::Crouch, 0.95), Verdict::Holds);
        assert_eq!(verdict(Posture::Stand, 1.3), Verdict::Unknown);
    }
}
