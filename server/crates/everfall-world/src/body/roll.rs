//! A dodge straight back, into the camera.
//!
//! The camera is behind the player, so whatever is there stops it before it stops them. A
//! camera that stands still then says nothing about how far they went, but a dodge always
//! goes the same way (`research/findings/2026-12-28-owner-action-rules.md`).
//!
//! shortcut: a player who is stopped as well is put too far back, until they walk; only the
//! ground around them could tell.

use everfall_sim::PlanarPoint;

use super::view::{View, dot, minus};
use crate::equip_load::EquipLoad;

/// The camera of a dodge nothing holds is at most this far behind where the player was one
/// step earlier.
const LAGS: f32 = 0.15;

#[derive(Debug, Clone, Copy)]
pub(super) struct Roll {
    camera: PlanarPoint,
    yaw: f32,
    /// Camera distance as it began.
    distance: f32,
    /// How far the next two steps go: the client's body starts that much after its key.
    due: [f32; 2],
    /// How far the player went, now and one step ago.
    gone: f32,
    before: f32,
    /// How far the camera went.
    shown: f32,
    held: bool,
}

impl Roll {
    pub(super) const fn new(camera: PlanarPoint, yaw: f32, distance: f32) -> Self {
        Self {
            camera,
            yaw,
            distance,
            due: [0.0; 2],
            gone: 0.0,
            before: 0.0,
            shown: 0.0,
            held: false,
        }
    }

    /// How far the first step of a dodge back goes, and each other one. Nobody recorded one of
    /// a player who carries much.
    pub(super) const fn path(load: EquipLoad) -> Option<(f32, f32)> {
        match load {
            EquipLoad::Fast => Some((0.28, 0.414)),
            EquipLoad::Normal => Some((0.24, 0.358)),
            _ => None,
        }
    }

    /// Take one more step.
    pub(super) fn next(&mut self, camera: PlanarPoint, view: &View, step: f32) {
        self.before = self.gone;
        self.gone += self.due[0];
        self.due = [self.due[1], step];
        self.shown = -dot(minus(camera, self.camera), view.forward);
    }

    /// Whether something holds the camera, asked when it is that of this moment.
    pub(super) fn look(&mut self) {
        self.held |= self.shown + LAGS < self.before;
    }

    /// The camera distance once something holds the camera.
    pub(super) fn distance(&self, view: &View) -> Option<f32> {
        self.held
            .then(|| self.distance - (self.gone - self.shown) / view.flat)
    }

    /// A player who turns the camera no longer dodges towards it.
    pub(super) fn turned(&self, yaw: f32) -> bool {
        const TURNED: f32 = 0.02;
        (yaw - self.yaw).sin().abs() > TURNED
    }

    pub(super) fn is_over(&self) -> bool {
        self.due.iter().sum::<f32>() <= 0.0 && self.gone <= self.before
    }
}
