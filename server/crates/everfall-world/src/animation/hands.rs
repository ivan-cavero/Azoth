//! Which weapon is in the hands, and when it gets there.
//!
//! With the key the old weapon goes to the body at once. The new one is taken at the marker
//! `Unsheathe_Weapon` of its draw animation (`animations/mannequin/adb/player`).

use everfall_wire::WeaponInHand;

use super::Weapon::{First, Second};
use super::arms::Arms;
use super::stance::Stance;

/// The weapon in the hands of a player whose arms do `arms` for `elapsed_ms`.
pub(super) const fn weapon_in_hand(stance: Stance, arms: Arms, elapsed_ms: u32) -> WeaponInHand {
    let drawn = stance.drawn && !stance.stowed;
    let in_hand = match arms {
        Arms::Draw(First) => elapsed_ms >= 533,
        Arms::Draw(Second) | Arms::DrawRising(Second) => elapsed_ms >= 167,
        Arms::DrawLow(First) | Arms::DrawRising(First) => elapsed_ms >= 267,
        Arms::DrawLow(Second) => elapsed_ms >= 233,
        // Both animations end before their own marker, at 833 and 733 ms.
        Arms::Sheathe(_) => true,
        _ => drawn,
    };
    WeaponInHand {
        slot: stance.weapon,
        drawn,
        in_hand,
        with_shield: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::Animator;
    use crate::animation::{Look, Support};
    use everfall_wire::{InputAction, InputActions};

    #[test]
    fn a_change_of_weapon_empties_the_hands_first() {
        let look = Look {
            yaw: 0.0,
            pitch: 0.0,
        };
        let mut animator = Animator::new(look, 0);
        let mut seen = Vec::new();
        for now_ms in (50..4000).step_by(50) {
            let keys: &[InputAction] = match now_ms {
                50 => &[InputAction::FirstWeapon],
                2000 => &[InputAction::SecondWeapon],
                _ => &[],
            };
            animator.step(&InputActions::of(keys), look, Support::Ground, now_ms);
            let weapon = animator.pose().weapon;
            let hands = weapon.in_hand.then_some(weapon.slot);
            if seen.last().is_none_or(|&(_, last)| last != hands) {
                seen.push((now_ms, hands));
            }
        }
        assert_eq!(
            seen,
            [
                (50, None),
                (600, Some(First)),
                (2000, None),
                (2200, Some(Second))
            ]
        );
    }
}
