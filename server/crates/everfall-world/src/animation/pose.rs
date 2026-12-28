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
    /// The third layer (`AimPose`, state 45) while aiming, or `None` when unused.
    pub aim: Option<Playing>,
    /// The chosen weapon, and whether it is in the hand.
    pub weapon: WeaponInHand,
    /// Where the body points, in radians from +Y.
    pub yaw: f32,
    /// Where the head points.
    pub look: Look,
}

impl Pose {
    /// The pose with its weapon action cleared: upper body Free (state 44), no
    /// `AimPose` layer. Full body keeps its motion when its state is a known one.
    #[must_use]
    fn neutral_action(self) -> Self {
        let upper = self.upper_body;
        let full = self.full_body;
        let full_known = matches!(full.state, 6 | 9 | 10 | 11 | 12 | 13 | 25 | 26 | 30);
        let full_body = if full_known {
            full
        } else {
            Playing {
                state: 30,
                state_since_ms: full.state_since_ms,
                sequence: None,
                sequence_since_ms: full.sequence_since_ms,
            }
        };
        let motion = if full_known {
            self.motion
        } else {
            Motion::Idle
        };
        Self {
            motion,
            full_body,
            upper_body: Playing {
                state: 44,
                state_since_ms: upper.state_since_ms,
                sequence: None,
                sequence_since_ms: upper.sequence_since_ms,
            },
            aim: None,
            ..self
        }
    }

    /// Validate the action ids of the three layers against the states known
    /// today; returns the neutral pose and true when any was unknown/invalid.
    #[must_use]
    pub fn checked_action(self) -> (Self, bool) {
        // Script states in use today: full body motions (6, 9..13, 25, 26, 30);
        // arms/action states (32 shoot, 34 inventory, 35 aim, 36 guard, 38
        // reload, 43 draw/sheathe, 44 free) and AimPose state 45.
        let full_ok = matches!(
            self.full_body.state,
            6 | 9 | 10 | 11 | 12 | 13 | 25 | 26 | 30
        );
        let upper_ok = matches!(self.upper_body.state, 32 | 34 | 35 | 36 | 38 | 43 | 44)
            && (!matches!(self.upper_body.state, 32 | 35 | 38)
                || self
                    .upper_body
                    .sequence
                    .is_some_and(|sequence| sequence != 0));
        let aim_ok = self.aim.is_none_or(|playing| {
            playing.state == 45 && playing.sequence.is_some_and(|sequence| sequence != 0)
        });
        if full_ok && upper_ok && aim_ok {
            (self, false)
        } else {
            (self.neutral_action(), true)
        }
    }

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
            aim: None,
            weapon: weapon_in_hand(START, Arms::Free, 0, [false; 2]),
            yaw: look.yaw,
            look,
        }
    }
}
