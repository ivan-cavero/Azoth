//! Which weapon a remote player holds: three maps of the paperdoll state.
//!
//! Slots and the meaning of a bit: `codec.remote-player-paperdoll`.

use crate::generated::CodecRemotePlayerPaperdoll;

/// The two weapons a player changes between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponSlot {
    /// The one of the first weapon key.
    First,
    /// The one of the second weapon key.
    Second,
}

impl WeaponSlot {
    const fn main_hand(self) -> u8 {
        match self {
            Self::First => 24,
            Self::Second => 25,
        }
    }

    const fn off_hand(self) -> u8 {
        self.main_hand() + 3
    }
}

/// The chosen weapon and where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeaponInHand {
    /// The chosen weapon.
    pub slot: WeaponSlot,
    /// The player has drawn it, or is about to have it in the hand.
    pub drawn: bool,
    /// It is in the hand and not on the body.
    pub in_hand: bool,
    /// It is a weapon that is held together with the shield.
    pub with_shield: bool,
}

/// Every slot that can be put away: the tool in 9, three main hands and three off hands.
const PUT_AWAY: u64 = 1 << 9 | 0b11_1111 << 24;

/// Where the one shield of a player is, whichever weapon it goes with.
const SHIELD: u64 = 1 << 27;

impl CodecRemotePlayerPaperdoll {
    /// Show this weapon as the chosen one, and the shield where the weapon is if they go together.
    pub const fn set_weapon(&mut self, weapon: WeaponInHand) {
        let main_hand = 1 << weapon.slot.main_hand();
        let held = if weapon.with_shield {
            main_hand | SHIELD
        } else {
            main_hand
        };
        self.sheathe_map = if weapon.drawn {
            PUT_AWAY & !held
        } else {
            PUT_AWAY
        };
        self.item_slots_attachment_status = if weapon.in_hand { held } else { 0 };
        self.active_map = held | 1 << weapon.slot.off_hand();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The three maps as they go out.
    fn maps(weapon: WeaponInHand) -> Vec<u8> {
        let mut body = vec![0x04, 0x1f];
        body.resize(23, 0);
        // Two empty compact lists (deltaCount 0, no delta, zero elements) for
        // visible_paperdoll_slots and visible_item_visual_data.
        body.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
        let mut paperdoll = CodecRemotePlayerPaperdoll::decode(&body).expect("a decodable body");
        paperdoll.set_weapon(weapon);
        let mut out = Vec::new();
        paperdoll
            .encode(&mut out)
            .expect("the maps have a fixed width");
        out[2..23].to_vec()
    }

    #[test]
    fn a_weapon_put_away_gives_the_captured_maps() {
        let weapon = WeaponInHand {
            slot: WeaponSlot::First,
            drawn: false,
            in_hand: false,
            with_shield: false,
        };
        let captured = [[0, 2, 0, 0x3f, 0, 0, 0], [0; 7], [0, 0, 0, 0x09, 0, 0, 0]];
        assert_eq!(maps(weapon), captured.concat());
    }

    #[test]
    fn the_second_weapon_in_the_hand_is_slot_25() {
        let weapon = WeaponInHand {
            slot: WeaponSlot::Second,
            drawn: true,
            in_hand: true,
            with_shield: false,
        };
        let expected = [
            [0, 2, 0, 0x3d, 0, 0, 0],
            [0, 0, 0, 0x02, 0, 0, 0],
            [0, 0, 0, 0x12, 0, 0, 0],
        ];
        assert_eq!(maps(weapon), expected.concat());
    }

    #[test]
    fn the_shield_is_in_the_hand_with_a_weapon_that_takes_it() {
        let weapon = WeaponInHand {
            slot: WeaponSlot::Second,
            drawn: true,
            in_hand: true,
            with_shield: true,
        };
        let expected = [
            [0, 2, 0, 0x35, 0, 0, 0],
            [0, 0, 0, 0x0a, 0, 0, 0],
            [0, 0, 0, 0x1a, 0, 0, 0],
        ];
        assert_eq!(maps(weapon), expected.concat());
    }
}
