//! How far a melee attack takes the player, step by step.
//!
//! The attack's animation carries them along where they face, always the same way
//! (`research/findings/2026-12-28-owner-action-rules.md`). Who ran into it goes on with what is
//! left of the run, which the client tells, see [`InputFrame::velocity`].

use everfall_wire::InputFrame;

use super::{RUN_STEP, STEP_MS};
use crate::animation::Motion;
use crate::weapon::WeaponKind;

// Millimetres ahead in each step of 50 ms, from the owner's own feet in
// `run-20261228-weapon-observer-live2`. Two to seven plays of each agree within 17 mm.
const GREATSWORD_1: &[i16] = &[
    0, 0, 0, 0, 0, 0, 14, 78, 242, 597, 357, 26, 0, 0, 0, 0, 0, 0, 0, 20, 62, 95, 115, 121, 115,
    95, 63, 21,
];
const GREATSWORD_2: &[i16] = &[0, 0, 0, 0, 0, 0, 72, 293, 315, 356, 305, 66];
const GREATSWORD_3: &[i16] = &[
    67, 378, 419, 299, 287, 274, 258, 230, 323, 41, 0, 0, 4, 41, 92, 127, 148,
];
const GREATSWORD_HEAVY: &[i16] = &[
    6, 80, 171, 223, 261, 271, 257, 225, 158, 84, 13, 0, 0, 0, 0, 0, 0, 6, 31, 49, 67, 78, 87, 88,
    87, 82, 70, 57, 36, 15,
];
const GREATSWORD_HEAVY_2: &[i16] = &[0, 0, 226, 475, 552, 428, 98];
const GREAT_AXE_1: &[i16] = &[
    0, 26, 160, 274, 257, 202, 157, 107, 14, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, -30,
];
const GREAT_AXE_2: &[i16] = &[-17, 0, 0, 0, -19, 146, 546, 569, 257, 217, 128];
const GREAT_AXE_HEAVY: &[i16] = &[
    0, 0, 9, 33, 126, 148, 160, 157, 167, 135, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 4, 39,
];
const GREAT_AXE_HEAVY_2: &[i16] = &[0, 0, 12, 160, 199, 146, 159, 161, 150, 126, 93, 42, 5];
const SPEAR_1: &[i16] = &[0, 0, 0, 0, 0, 381, 623, 340, 0, 0, 0, 0, 0, 5, 59, 86, 76];
const SPEAR_2: &[i16] = &[0, 0, 0, 0, 0, 635, 541, 96];
const SPEAR_HEAVY: &[i16] = &[
    0, 4, 7, 7, 14, 64, 399, 815, 349, 84, 0, 0, 0, 0, 0, 0, -22, -46, -46, -46, -46, -46, -44,
    -40, -14,
];

const STEP_SECONDS: f32 = 0.05;
/// What is left of a run gets this much less in a step, at least.
const SLOWS: f32 = 0.02;

/// How far ahead `motion` has taken the player `since_ms` after it began, or `None` for an attack
/// nobody measured.
///
/// shortcut: measured for these three weapons, every other one follows the camera. Read its
/// root motion or record it to add one.
pub(super) fn ahead(kind: WeaponKind, motion: Motion, since_ms: u32) -> Option<f32> {
    let path = match (kind, motion) {
        (WeaponKind::Greatsword | WeaponKind::GreatAxe | WeaponKind::Spear, Motion::WindUp(_)) => {
            &[]
        }
        (WeaponKind::Greatsword, Motion::Strike(0)) => GREATSWORD_1,
        (WeaponKind::Greatsword, Motion::Strike(1)) => GREATSWORD_2,
        (WeaponKind::Greatsword, Motion::Strike(_)) => GREATSWORD_3,
        (WeaponKind::Greatsword, Motion::Heavy(0)) => GREATSWORD_HEAVY,
        (WeaponKind::Greatsword, Motion::Heavy(_)) => GREATSWORD_HEAVY_2,
        (WeaponKind::GreatAxe, Motion::Strike(0)) => GREAT_AXE_1,
        (WeaponKind::GreatAxe, Motion::Strike(_)) => GREAT_AXE_2,
        (WeaponKind::GreatAxe, Motion::Heavy(0)) => GREAT_AXE_HEAVY,
        (WeaponKind::GreatAxe, Motion::Heavy(_)) => GREAT_AXE_HEAVY_2,
        (WeaponKind::Spear, Motion::Strike(0)) => SPEAR_1,
        (WeaponKind::Spear, Motion::Strike(_)) => SPEAR_2,
        (WeaponKind::Spear, Motion::Heavy(_)) => SPEAR_HEAVY,
        _ => return None,
    };
    let step = since_ms.saturating_add(STEP_MS / 2) / STEP_MS;
    let millimetres: i16 = path.iter().take(step as usize + 1).sum();
    Some(f32::from(millimetres) / 1000.0)
}

/// A step of an attack that was measured.
#[derive(Debug, Clone, Copy)]
pub(super) struct Lunge {
    pub(super) kind: WeaponKind,
    pub(super) motion: Motion,
    pub(super) since_ms: u32,
    /// Where they face.
    pub(super) yaw: f32,
    /// How far it has taken them.
    pub(super) gone: f32,
}

impl Lunge {
    /// How far the attack takes the player, and what is left of a run that took them `run`
    /// metres in the step before. `shown` is what a camera that moved would make of it.
    pub(super) fn step(&mut self, frame: &InputFrame, run: f32, shown: Option<f32>) -> (f32, f32) {
        let at = |since_ms| ahead(self.kind, self.motion, since_ms).unwrap_or(0.0);
        let now = at(self.since_ms);
        let mut left = left_of_run(frame, self.yaw, run);
        let gone = shown.map_or(now, |shown| {
            // The client can begin the swing a step sooner or later than here.
            let sooner = at(self.since_ms.saturating_add(STEP_MS));
            let later = self.since_ms.checked_sub(STEP_MS).map_or(0.0, at);
            let least = now.min(sooner).min(later);
            let most = now.max(sooner).max(later);
            let gone = (self.gone + shown - left).max(least).min(most);
            left = left.max((self.gone + shown - gone).min(most_left(run)));
            gone
        });
        (gone - core::mem::replace(&mut self.gone, gone), left)
    }
}

/// What is left of a run that took the player `run` metres in the step before, for one who
/// attacks facing `yaw`.
///
/// It is the client's word, so it only counts the way they face, and never for more than a run
/// that slows down.
fn left_of_run(frame: &InputFrame, yaw: f32, run: f32) -> f32 {
    let [x, y, _] = frame.velocity;
    let (sin, cos) = yaw.sin_cos();
    let told = (y * cos - x * sin) * STEP_SECONDS;
    told.clamp(0.0, most_left(run))
}

fn most_left(run: f32) -> f32 {
    (run.min(RUN_STEP) - SLOWS).max(0.0)
}
