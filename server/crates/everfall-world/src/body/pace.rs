//! How far a player goes in a step.
//!
//! A dodge always goes the same way, whatever the camera does meanwhile, and a run starts and
//! stops the same way (`research/findings/2026-12-28-owner-action-rules.md`). A camera that
//! something holds, or that comes close or goes away for an aim, says nothing about it.

use everfall_sim::PlanarPoint;
use everfall_wire::InputActions;

use super::lunge;
use super::view::{View, length, minus};
use super::{RUN_GAIN, RUN_STEP};
use crate::animation::{Motion, Pose, Posture, Way};
use crate::equip_load::EquipLoad;
use crate::weapon::WeaponKind;

/// Who aims walks at this part of the usual pace.
const AIMS: f32 = 0.42;

/// What a player does who may move in a step.
#[derive(Clone, Copy)]
pub(super) struct Mover<'a> {
    pub(super) pose: Pose,
    pub(super) actions: &'a InputActions,
    pub(super) load: EquipLoad,
    pub(super) aims: bool,
    pub(super) kind: WeaponKind,
    /// How long ago the motion began.
    pub(super) since_ms: u32,
}

impl Mover<'_> {
    /// How far the player goes in the step after this one, on the ground, if they went `before`
    /// in this one. `None` when nobody measured it and only the camera can tell.
    pub(super) fn pace(&self, before: PlanarPoint, view: &View) -> Option<PlanarPoint> {
        let towards = |(side, ahead): (f32, f32), step: f32| {
            PlanarPoint::new(
                (view.right.x * side + view.forward.x * ahead) * step,
                (view.right.y * side + view.forward.y * ahead) * step,
            )
        };
        if self.pose.posture != Posture::Stand {
            return None;
        }
        match self.pose.motion {
            // How far is for `Lunge` to tell.
            motion if motion.is_attack() => {
                lunge::ahead(self.kind, motion, self.since_ms).map(|_| PlanarPoint::new(0.0, 0.0))
            }
            Motion::Dodge(way) => {
                let (first, other) = dodge(way, self.load)?;
                if self.since_ms == 0 {
                    let (x, y) = way.rolls(self.pose.yaw);
                    Some(PlanarPoint::new(x * first, y * first))
                } else {
                    // It goes on where it went.
                    let gone = length(before);
                    (gone > 0.0).then(|| scale(before, other / gone))
                }
            }
            Motion::RunStart
            | Motion::Run
            | Motion::Strafe
            | Motion::RunStop
            | Motion::StepStop
            | Motion::StrafeStop
            | Motion::Idle
                if matches!(self.load, EquipLoad::Fast | EquipLoad::Normal) =>
            {
                let aims = if self.aims { AIMS } else { 1.0 };
                let wanted = self
                    .pose
                    .motion
                    .pace(self.pose.posture, self.actions)
                    .map_or(PlanarPoint::new(0.0, 0.0), |(way, pace)| {
                        towards(way, RUN_STEP * pace * aims)
                    });
                // A dodge ends at once, unless the player runs on. A run slows down.
                let before = if length(wanted) <= 0.0 && length(before) > RUN_STEP + RUN_GAIN {
                    PlanarPoint::new(0.0, 0.0)
                } else {
                    before
                };
                let change = minus(wanted, before);
                let part = (RUN_GAIN / length(change).max(RUN_GAIN)).min(1.0);
                Some(PlanarPoint::new(
                    before.x + change.x * part,
                    before.y + change.y * part,
                ))
            }
            _ => None,
        }
    }
}

fn scale(way: PlanarPoint, by: f32) -> PlanarPoint {
    PlanarPoint::new(way.x * by, way.y * by)
}

/// How far the first step of a dodge goes, and each other one, from the owner's own feet in
/// `run-20261228-weapon-observer-live`. The game's clip times the factor of its action list does
/// not give these, see `research/pending/root-motion-dodge-lunge-path.md`.
///
/// shortcut: a normal load was measured ahead and back, a slow one never step by step, so the
/// camera tells it. Record the four ways with each load.
fn dodge(way: Way, load: EquipLoad) -> Option<(f32, f32)> {
    match (load, way) {
        (EquipLoad::Fast, Way::Left) => Some((0.273, 0.416)),
        (EquipLoad::Fast, Way::Right) => Some((0.265, 0.398)),
        (EquipLoad::Fast, _) if way.is_back() => Some((0.276, 0.415)),
        (EquipLoad::Fast, _) => Some((0.298, 0.442)),
        (EquipLoad::Normal, _) => Some((0.24, 0.36)),
        _ => None,
    }
}
