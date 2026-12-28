//! Which sequence a motion plays, by weapon and posture, and how long it lasts.

use super::sequences::{Cell, SequenceTable};
use super::{Motion, Posture, Way, Weapon, weapon_index};
use crate::equip_load::EquipLoad;
use crate::weapon::WeaponKind;

const RUN_START_MS: u32 = 1350;
const SHORT_STOP_MS: u32 = 550;
const LOW_STOP_MS: u32 = 350;
/// Between standing and one of the low postures, and between those two.
const SHIFT_MS: u32 = 550;
const LOW_SHIFT_MS: u32 = 900;
const CLIMB_MS: u32 = 1000;
const FALL_END_MS: u32 = 100;
/// The button held this long makes a heavy attack.
pub(super) const CHARGE_MS: u32 = 650;
const DODGE_MS: u32 = 500;
/// A jump from standing, landing included, and from where on a movement key ends it.
const STANDING_JUMP_MS: u32 = 1750;
/// Landing on the run, and landing to stand.
pub(super) const LAND_MS: u32 = 150;
const LAND_STILL_MS: u32 = 850;

/// How a player holds themselves, which picks the variant of a motion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Stance {
    pub(super) weapon: Weapon,
    pub(super) drawn: bool,
    /// A drawn weapon is put away while the player lies down.
    pub(super) stowed: bool,
    pub(super) posture: Posture,
    /// Out of stamina. Not seen with the first weapon.
    pub(super) tired: bool,
}

impl Stance {
    const fn is_low(self) -> bool {
        !matches!(self.posture, Posture::Stand)
    }

    pub(super) const fn is_prone(self) -> bool {
        matches!(self.posture, Posture::Prone)
    }

    /// The weapon kind drawn right now, or [`WeaponKind::Unarmed`] while sheathed.
    pub(super) const fn kind(self, kinds: [WeaponKind; 2]) -> WeaponKind {
        if self.drawn && !self.stowed {
            kinds[weapon_index(self.weapon)]
        } else {
            WeaponKind::Unarmed
        }
    }

    /// The sequence of the client's `player` script for a motion.
    ///
    /// The unarmed, greatsword and hatchet numbers were measured and win. For the rest it
    /// tries `sequences`, keyed by the drawn weapon's own kind (or
    /// [`WeaponKind::Unarmed`] while sheathed) and the motion's [`Cell`]; with no
    /// matching row (no file loaded, or this weapon's cell was not resolved) falls back
    /// to the numbers measured for the two weapons every player spawns with --
    /// shortcut: the greatsword for [`Weapon::First`], the hatchet for
    /// [`Weapon::Second`].
    pub(super) fn sequence(
        self,
        motion: Motion,
        kinds: [WeaponKind; 2],
        sequences: &SequenceTable,
        load: EquipLoad,
    ) -> u16 {
        let (cell, legacy) = self.cell_and_legacy(motion, load);
        let kind = self.kind(kinds);
        // What the owner's client was seen to play comes before what the files suggest.
        let measured = match kind {
            _ if cell.is_borrowed() => None,
            WeaponKind::Unarmed => Some(legacy[0]),
            WeaponKind::Greatsword => Some(legacy[1]),
            WeaponKind::Hatchet => Some(legacy[2]),
            _ => None,
        };
        measured
            .or_else(|| sequences.get(kind, cell))
            .unwrap_or_else(|| self.legacy_sequence(legacy))
    }

    const fn legacy_sequence(self, legacy: [u16; 3]) -> u16 {
        match (self.drawn && !self.stowed, self.weapon) {
            (false, _) => legacy[0],
            (true, Weapon::First) => legacy[1],
            (true, Weapon::Second) => legacy[2],
        }
    }

    /// The named cell a motion falls into, and the numbers measured for it: in each
    /// row, sheathed, the greatsword (every player's first weapon), the hatchet (every
    /// player's second weapon) -- `research/findings/2026-12-25-weapon-mannequin-fragments-and-tags.md`.
    const fn cell_and_legacy(self, motion: Motion, load: EquipLoad) -> (Cell, [u16; 3]) {
        match motion {
            Motion::Idle if self.is_prone() => (Cell::IdleProne, [3835; 3]),
            Motion::RunStart | Motion::Run if self.is_prone() => (Cell::RunProne, [1814; 3]),
            Motion::Strafe if self.is_prone() => (Cell::StrafeProne, [2304; 3]),
            Motion::RunStop | Motion::StepStop | Motion::StrafeStop if self.is_prone() => {
                (Cell::StopProne, [1355; 3])
            }
            Motion::Idle if self.is_low() => (Cell::IdleLow, [3997, 1398, 4073]),
            Motion::RunStart | Motion::Run if self.is_low() => (Cell::RunLow, [1845, 1581, 2255]),
            Motion::Strafe if self.is_low() => (Cell::StrafeLow, [1092, 1431, 1721]),
            Motion::RunStop | Motion::StepStop | Motion::StrafeStop if self.is_low() => {
                (Cell::StopLow, [3115, 1901, 3466])
            }
            Motion::Idle if self.tired => (Cell::IdleTired, [1296, 1135, 4075]),
            Motion::Idle => (Cell::Idle, [1080, 1135, 4077]),
            Motion::RunStart => (Cell::RunStart, [2793, 2204, 2553]),
            Motion::Run => (Cell::Run, [3049, 1843, 1566]),
            Motion::RunStop => (Cell::RunStop, [1404, 2253, 2505]),
            Motion::StepStop => (Cell::StepStop, [1369, 1199, 1139]),
            Motion::Strafe => (Cell::Strafe, [2421, 1064, 1393]),
            Motion::StrafeStop => (Cell::StrafeStop, [1373, 3050, 1141]),
            Motion::Shift(Posture::Stand) if self.is_prone() => {
                (Cell::ShiftToStandProne, [3518; 3])
            }
            Motion::Shift(Posture::Stand) => (Cell::ShiftToStand, [1224, 3927, 3009]),
            Motion::Shift(Posture::Crouch) if self.is_prone() => {
                (Cell::ShiftToCrouchProne, [3024; 3])
            }
            // Up from a crouch was not seen when sheathed.
            Motion::Shift(Posture::Crouch) => (Cell::ShiftToCrouch, [3925, 3925, 2914]),
            Motion::Shift(Posture::Prone) if self.is_low() => (Cell::ShiftToProneLow, [3896; 3]),
            Motion::Shift(Posture::Prone) => (Cell::ShiftToProne, [3871; 3]),
            Motion::Guard => (Cell::Guard, [1672, 1672, 1248]),
            Motion::GuardWalk => (Cell::GuardWalk, [1250, 1250, 1037]),
            Motion::Dodge(Way::Ahead | Way::AheadLeft | Way::AheadRight) => match load {
                EquipLoad::Fast => (Cell::DodgeFastAhead, [4844, 4006, 1997]),
                EquipLoad::Slow => (Cell::DodgeSlowAhead, [708, 2039, 4784]),
                _ => (Cell::DodgeAhead, [4840, 1789, 2654]),
            },
            Motion::Dodge(Way::Back | Way::BackLeft | Way::BackRight) => match load {
                EquipLoad::Fast => (Cell::DodgeFastBack, [4821, 2099, 3604]),
                EquipLoad::Slow => (Cell::DodgeSlowBack, [1858, 4758, 1053]),
                _ => (Cell::DodgeBack, [4876, 4886, 1396]),
            },
            Motion::Dodge(Way::Left) => match load {
                EquipLoad::Fast => (Cell::DodgeFastLeft, [2148, 4831, 4837]),
                EquipLoad::Slow => (Cell::DodgeSlowLeft, [4740, 4754, 4783]),
                _ => (Cell::DodgeLeft, [4037, 1309, 3262]),
            },
            // To the right with the first weapon was not seen.
            Motion::Dodge(Way::Right) => match load {
                EquipLoad::Fast => (Cell::DodgeFastRight, [2313, 3486, 1142]),
                EquipLoad::Slow => (Cell::DodgeSlowRight, [4700, 3387, 3075]),
                _ => (Cell::DodgeRight, [1549, 1549, 4895]),
            },
            Motion::Jump(None) => (Cell::JumpNone, [685, 1586, 1842]),
            Motion::Jump(Some(Way::Ahead)) => (Cell::JumpAhead, [1207, 1560, 3674]),
            Motion::Jump(Some(Way::Back)) => (Cell::JumpBack, [1040, 813, 776]),
            Motion::Jump(Some(Way::Left)) => (Cell::JumpLeft, [862, 829, 792]),
            Motion::Jump(Some(Way::Right)) => (Cell::JumpRight, [963, 2715, 793]),
            Motion::Jump(Some(Way::AheadLeft)) => (Cell::JumpAheadLeft, [935, 819, 789]),
            Motion::Jump(Some(Way::AheadRight)) => (Cell::JumpAheadRight, [1134, 1809, 3251]),
            Motion::Jump(Some(Way::BackLeft)) => (Cell::JumpBackLeft, [3427, 809, 775]),
            // Sheathed this way was not seen.
            Motion::Jump(Some(Way::BackRight)) => (Cell::JumpBackRight, [3427, 3130, 3601]),
            // Landings not seen take that of the nearest way: with the first weapon to the
            // left and straight back, with the second straight back and to the right.
            Motion::Land(None) | Motion::FallEnd(None) => (Cell::LandNone, [2375, 4541, 1769]),
            Motion::Land(Some(Way::Ahead)) => (Cell::LandAhead, [788, 2487, 4068]),
            Motion::Land(Some(Way::AheadLeft)) => (Cell::LandAheadLeft, [4349, 4380, 2657]),
            Motion::Land(Some(Way::AheadRight)) => (Cell::LandAheadRight, [4349, 4372, 4390]),
            Motion::Land(Some(Way::Back)) => (Cell::LandBack, [4359, 2487, 2962]),
            Motion::Land(Some(Way::BackLeft)) => (Cell::LandBackLeft, [4360, 2398, 2962]),
            Motion::Land(Some(Way::BackRight)) => (Cell::LandBackRight, [4360, 1212, 1027]),
            Motion::Land(Some(Way::Left)) => (Cell::LandLeft, [4348, 2487, 4389]),
            Motion::Land(Some(Way::Right)) => (Cell::LandRight, [4338, 910, 4389]),
            Motion::Climb => (Cell::Climb, [2901; 3]),
            // Seen backwards with all three, and ahead with the first weapon only.
            Motion::Fall(Some(way)) if !way.is_back() => (Cell::FallNotBack, [2582, 4585, 3868]),
            Motion::Fall(_) => (Cell::FallBack, [2582, 4586, 3868]),
            Motion::FallEnd(Some(way)) if way.is_back() => (Cell::FallEndBack, [2668, 3789, 4463]),
            Motion::FallEnd(Some(_)) => (Cell::FallEndNotBack, [2668, 4422, 4463]),
            Motion::WindUp(0) => (Cell::WindUp0, [4119, 4119, 598]),
            Motion::WindUp(1) => (Cell::WindUp1, [1658, 1658, 598]),
            Motion::WindUp(_) => (Cell::WindUp2, [3046, 3046, 598]),
            Motion::Strike(0) => (Cell::Strike0, [4509, 4509, 457]),
            Motion::Strike(1) => (Cell::Strike1, [485, 485, 478]),
            Motion::Strike(2) => (Cell::Strike2, [493, 493, 800]),
            Motion::Strike(_) => (Cell::Strike3, [493, 493, 496]),
            Motion::Heavy(0) => (Cell::Heavy0, [56, 56, 580]),
            Motion::Heavy(_) => (Cell::Heavy1, [3994, 3994, 580]),
        }
    }

    /// How long a motion lasts by itself, or `None` if only a key ends it.
    ///
    /// shortcut: measured only for the greatsword and the hatchet, and the attacks of the great
    /// axe and the spear; every other two-handed melee weapon borrows the greatsword's, every
    /// other weapon the hatchet's --
    /// [`WeaponKind::is_two_handed_melee`].
    pub(super) const fn duration_ms(self, motion: Motion, kinds: [WeaponKind; 2]) -> Option<u32> {
        let kind = kinds[weapon_index(self.weapon)];
        let two_handed = kind.is_two_handed_melee();
        Some(match motion {
            Motion::Idle
            | Motion::Run
            | Motion::Strafe
            | Motion::Guard
            | Motion::GuardWalk
            | Motion::Jump(Some(_))
            | Motion::Fall(_) => return None,
            Motion::RunStart => RUN_START_MS,
            Motion::RunStop | Motion::StepStop | Motion::StrafeStop if self.is_low() => LOW_STOP_MS,
            Motion::RunStop if self.drawn && two_handed => 650,
            Motion::RunStop => 1350,
            Motion::StepStop => SHORT_STOP_MS,
            Motion::StrafeStop if self.drawn => 550,
            Motion::StrafeStop => 350,
            Motion::Shift(Posture::Stand) => SHIFT_MS,
            Motion::Shift(_) if self.is_low() => LOW_SHIFT_MS,
            Motion::Shift(_) => SHIFT_MS,
            Motion::Climb => CLIMB_MS,
            Motion::FallEnd(Some(_)) => FALL_END_MS,
            Motion::Dodge(_) => DODGE_MS,
            Motion::Jump(None) => STANDING_JUMP_MS,
            Motion::Land(Some(_)) => LAND_MS,
            Motion::Land(None) | Motion::FallEnd(None) => LAND_STILL_MS,
            Motion::WindUp(_) => CHARGE_MS,
            Motion::Strike(0) if matches!(kind, WeaponKind::GreatAxe) => 1650,
            Motion::Strike(0) if matches!(kind, WeaponKind::Spear) => 1150,
            Motion::Heavy(_) if matches!(kind, WeaponKind::Spear) => 1800,
            Motion::Heavy(1) if matches!(kind, WeaponKind::GreatAxe) => 2250,
            Motion::Strike(0) if two_handed => 2000,
            Motion::Strike(1) if two_handed => 2050,
            Motion::Strike(_) if two_handed => 1750,
            Motion::Strike(_) => 1600,
            Motion::Heavy(0) if two_handed => 2750,
            Motion::Heavy(_) if two_handed => 2200,
            Motion::Heavy(_) => 2000,
        })
    }

    /// When a light attack gives way to other keys.
    ///
    /// From the owner's presses in `run-20261228-weapon-observer-live` and the two after it, each
    /// good to one step. The first press that did not start a dodge at once was 300 ms into a swing
    /// of the greatsword and of the spear, and 200 into one of the great axe.
    ///
    /// shortcut: with one hand only the hatchet was tried, and the other two-handed weapons take the
    /// numbers of the greatsword. Record them to tell.
    pub(super) const fn strike_leaves(self, place: u8, kinds: [WeaponKind; 2]) -> StrikeLeaves {
        let kind = kinds[weapon_index(self.weapon)];
        let (dodge_until, dodge, weapon) = match kind {
            // Nobody pressed a key earlier in the second swing.
            WeaponKind::Greatsword if place == 1 => (Some(250), 850, 1_050),
            WeaponKind::Greatsword => (Some(250), 850, 1_200),
            WeaponKind::GreatAxe => (Some(150), 550, 1_050),
            WeaponKind::Spear => (Some(200), 500, 700),
            _ if kind.is_two_handed_melee() => (None, 850, 1_200),
            _ => (None, 450, 650),
        };
        // The clips' own `CanTransition`, which the walks of the greatsword and the spear confirm.
        let walk = match (kind, place) {
            (WeaponKind::GreatAxe, _) => 1_200,
            (WeaponKind::Spear, 0) => 800,
            (WeaponKind::Spear, _) => 900,
            _ => 1_250,
        };
        StrikeLeaves {
            dodge_until,
            dodge,
            weapon,
            walk,
        }
    }

    /// How long after the player starts to rise the hands take the weapon again.
    pub(super) const fn redraw_after_ms(self, motion: Motion) -> u32 {
        match motion {
            Motion::Shift(_) if self.is_low() => 600,
            Motion::Shift(_) => 300,
            _ => 0,
        }
    }

    /// What follows a light attack if the button is pressed again in time.
    pub(super) const fn chain(self, place: u8, kinds: [WeaponKind; 2]) -> Option<Chain> {
        let kind = kinds[weapon_index(self.weapon)];
        // Seen once: a second swing of the spear did not take a press 550 ms in.
        let press_until_ms = match (kind, place) {
            (WeaponKind::Spear, 1) => 500,
            _ => u32::MAX,
        };
        let (press_from_ms, starts_ms, next) = match (kind, place) {
            // These two swing one way and the other, and begin again.
            (WeaponKind::GreatAxe, 0) => (350, 550, 1),
            (WeaponKind::GreatAxe, _) => (350, 1_100, 0),
            (WeaponKind::Spear, 0) => (350, 500, 1),
            (WeaponKind::Spear, _) => (350, 850, 0),
            (_, 0 | 1) if kind.is_two_handed_melee() => (350, 650, place + 1),
            _ if kind.is_two_handed_melee() => return None,
            (_, 0) => (100, 450, 1),
            (_, 1) => (100, 250, 2),
            (_, 2) => (100, 350, 3),
            _ => (100, 500, 0),
        };
        Some(Chain {
            press_from_ms,
            press_until_ms,
            starts_ms,
            next,
        })
    }
}

/// When a light attack ends for another key, from its start.
pub(super) struct StrikeLeaves {
    /// A dodge asked for until here starts at once.
    pub(super) dodge_until: Option<u32>,
    /// A later one waits for this.
    pub(super) dodge: u32,
    /// The keys of the other weapon and to put this one away wait for this.
    pub(super) weapon: u32,
    /// So does walking.
    pub(super) walk: u32,
}

/// How one light attack leads to the next.
pub(super) struct Chain {
    /// A press before this does not count.
    pub(super) press_from_ms: u32,
    /// Nor does one after this.
    pub(super) press_until_ms: u32,
    /// The next attack does not start before this.
    pub(super) starts_ms: u32,
    /// Its place in the chain.
    pub(super) next: u8,
}

/// How every player enters the world.
pub(super) const START: Stance = Stance {
    weapon: Weapon::First,
    drawn: false,
    stowed: false,
    posture: Posture::Stand,
    tired: false,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_measured_number_wins_and_other_weapons_take_the_table() {
        let table =
            SequenceTable::parse("greatsword\trun\t1\nsword\trun\t2\ngreatsword\tdodge_right\t3\n");
        let drawn = Stance {
            drawn: true,
            ..START
        };
        let run = |kind| drawn.sequence(Motion::Run, [kind; 2], &table, EquipLoad::Normal);
        assert_eq!(run(WeaponKind::Greatsword), 1843);
        assert_eq!(run(WeaponKind::Sword), 2);
        let dodge = drawn.sequence(
            Motion::Dodge(Way::Right),
            [WeaponKind::Greatsword; 2],
            &table,
            EquipLoad::Normal,
        );
        assert_eq!(dodge, 3, "never measured, so the table knows better");
    }

    #[test]
    fn the_load_class_picks_the_dodge_cell() {
        let table = SequenceTable::parse(
            "sword\tdodge_ahead\t11\nsword\tdodge_left\t15\nsword\tdodge_fast_ahead\t12\nsword\tdodge_fast_left\t14\nsword\tdodge_slow_ahead\t13\nsword\tdodge_slow_left\t16\n",
        );
        let drawn = Stance {
            drawn: true,
            ..START
        };
        let pick =
            |way, load| drawn.sequence(Motion::Dodge(way), [WeaponKind::Sword; 2], &table, load);
        assert_eq!(pick(Way::Ahead, EquipLoad::Fast), 12);
        assert_eq!(pick(Way::Ahead, EquipLoad::Normal), 11);
        assert_eq!(pick(Way::Ahead, EquipLoad::Slow), 13);
        assert_eq!(pick(Way::Left, EquipLoad::Fast), 14);
        assert_eq!(pick(Way::Left, EquipLoad::Normal), 15);
        assert_eq!(pick(Way::Left, EquipLoad::Slow), 16);
    }
}
