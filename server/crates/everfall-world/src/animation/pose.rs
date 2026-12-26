//! What others are told about a player's body.

use everfall_wire::WeaponInHand;

use super::arms::Arms;
use super::hands::weapon_in_hand;
use super::sequences::SequenceTable;
use super::stance::START;
use super::{Motion, Posture};
use crate::equip_load::EquipLoad;
use crate::weapon::WeaponKind;

/// Where a player's camera points, in radians: yaw from +Y, pitch positive downwards.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// Turn around the vertical axis.
    pub yaw: f32,
    /// Tilt.
    pub pitch: f32,
}

impl Look {
    /// The unit vector of this look.
    #[must_use]
    pub fn direction(self) -> [f32; 3] {
        let flat = self.pitch.cos();
        [
            -self.yaw.sin() * flat,
            self.yaw.cos() * flat,
            -self.pitch.sin(),
        ]
    }
}

/// What one layer of the client's `player` script plays. Times are server milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Playing {
    /// The script state.
    pub state: u16,
    /// When the state began, maybe with an earlier sequence.
    pub state_since_ms: u32,
    /// The sequence, if the state plays one.
    pub sequence: Option<u16>,
    /// When the sequence began.
    pub sequence_since_ms: u32,
}

impl Playing {
    pub(super) fn play(&mut self, state: u16, sequence: Option<u16>, now_ms: u32) {
        if self.state != state {
            self.state = state;
            self.state_since_ms = now_ms;
        }
        self.sequence = sequence;
        self.sequence_since_ms = now_ms;
    }
}

/// What a player's body does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// The motion of the whole body, for the rules and the log.
    pub motion: Motion,
    /// How high the player holds their body.
    pub posture: Posture,
    /// The layer that plays `motion`.
    pub full_body: Playing,
    /// The layer for the arms, on top of it.
    pub upper_body: Playing,
    /// The chosen weapon, and whether it is in the hand.
    pub weapon: WeaponInHand,
    /// Where the body points, in radians from +Y.
    pub yaw: f32,
    /// Where the head points.
    pub look: Look,
}

impl Pose {
    /// A player who stands, facing where the camera looks. Sheathed, so no weapon kind
    /// or sequence table changes what this plays.
    #[must_use]
    pub fn standing(look: Look, now_ms: u32) -> Self {
        let sequences = SequenceTable::default();
        let kinds = [WeaponKind::Unarmed; 2];
        let (state, sequence) = Arms::Free.script(Motion::Idle, kinds, &sequences);
        Self {
            motion: Motion::Idle,
            posture: Posture::Stand,
            full_body: Playing {
                state: Motion::Idle.state(),
                state_since_ms: now_ms,
                sequence: Some(START.sequence(Motion::Idle, kinds, &sequences, EquipLoad::Fast)),
                sequence_since_ms: now_ms,
            },
            upper_body: Playing {
                state,
                state_since_ms: now_ms,
                sequence,
                sequence_since_ms: now_ms,
            },
            weapon: weapon_in_hand(START, Arms::Free, 0, [false; 2]),
            yaw: look.yaw,
            look,
        }
    }
}
