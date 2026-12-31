//! Which actions of the player a client's input frame reports.
//!
//! A frame carries one bit per action. The bits named here were found by pressing one
//! key at a time in `run-20261224-input-timeline`; the other bits stay unnamed.

use crate::framing::{Reader, WireError};

/// An action with a known bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
#[repr(u16)]
pub enum InputAction {
    /// The forward key is down.
    Forward = 542,
    /// The back key is down.
    Back = 250,
    /// The left key is down.
    Left = 288,
    /// The right key is down.
    Right = 540,
    /// The attack button went down in this step.
    AttackPressed = 168,
    /// The attack button is still down.
    AttackHeld = 191,
    /// The block button is down.
    Block = 126,
    /// The crouch key was pressed. It toggles.
    Crouch = 56,
    /// The prone key was pressed. It toggles.
    Prone = 182,
    /// The walk key is down.
    Walk = 313,
    /// The jump key was pressed. The player jumps in the next step.
    Jump = 184,
    /// The dodge key was pressed. The player dodges in the next step, if they can.
    Dodge = 322,
    /// The inventory key was pressed. It toggles.
    Inventory = 371,
    /// The key that draws or sheathes the weapon was pressed.
    Sheathe = 428,
    /// The key of the first weapon was pressed.
    FirstWeapon = 456,
    /// The key of the second weapon was pressed.
    SecondWeapon = 205,
    /// The wheel brought the camera closer.
    ZoomIn = 237,
    /// The wheel moved the camera away.
    ZoomOut = 219,
    /// Ability slot 1 (key q) pressed. Measured bit 402
    /// (`research/findings/2026-12-26-ability-input-bits-live.md`).
    Ability1 = 402,
    /// Ability slot 2 (key r) pressed. Measured bit 115 (also the `reload/attack_special3` key).
    Ability2 = 115,
    /// Ability slot 3 (key f) pressed. Measured bit 139.
    Ability3 = 139,
    /// Rune ability (key g) pressed. Measured bit 450.
    RuneAbility = 450,
}

const WORDS: usize = 19;

/// The set of actions one input frame reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputActions([u32; WORDS]);

impl InputActions {
    /// No action.
    pub const NONE: Self = Self([0; WORDS]);

    /// The set with these actions and no other.
    #[must_use]
    pub fn of(actions: &[InputAction]) -> Self {
        let mut set = Self::NONE;
        for &action in actions {
            let (word, bit) = Self::place(action);
            set.0[word] |= bit;
        }
        set
    }

    /// Whether `action` is in the set.
    #[must_use]
    pub const fn contains(&self, action: InputAction) -> bool {
        let (word, bit) = Self::place(action);
        self.0[word] & bit != 0
    }

    const fn place(action: InputAction) -> (usize, u32) {
        let bit = action as usize;
        (bit / 32, 1 << (bit % 32))
    }

    /// Two words travel as one 64-bit varint, low word first; an odd last one alone.
    pub(crate) fn read_from(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let count = usize::from(reader.u8("action_words")?);
        if count > WORDS {
            return Err(WireError::OutOfRange {
                field: "action_words",
                max: WORDS as u64,
                value: count as u64,
            });
        }
        let mut words = [0; WORDS];
        for pair in words[..count].chunks_mut(2) {
            let value = reader.prefix_varint64("action_words")?;
            pair[0] = value as u32;
            let high = (value >> 32) as u32;
            match pair.get_mut(1) {
                Some(word) => *word = high,
                None if high != 0 => {
                    return Err(WireError::Unexpected {
                        field: "action_words",
                    });
                }
                None => {}
            }
        }
        Ok(Self(words))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_measured_ability_bits_are_in_the_action_words() {
        let actions = InputActions::of(&[
            InputAction::Ability1,
            InputAction::Ability2,
            InputAction::Ability3,
            InputAction::RuneAbility,
        ]);
        assert!(actions.contains(InputAction::Ability1));
        assert!(actions.contains(InputAction::Ability2));
        assert!(actions.contains(InputAction::Ability3));
        assert!(actions.contains(InputAction::RuneAbility));
        assert!(!actions.contains(InputAction::Block));
    }
}
