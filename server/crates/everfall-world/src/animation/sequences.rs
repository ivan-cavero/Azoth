//! The server's own table of animation sequence numbers, one per weapon and named
//! point in its motion (a "cell"), read from `.azoth/animations/server-sequences.tsv`.
//!
//! `everfall-pak weapon-anims` writes that file from the game's own files, once the
//! client's mapping from name to number is known: see
//! `research/findings/2026-12-25-slayer-sequence-id-is-a-table-index.md`. Built once at
//! start in `everfall-worldd` ([`SequenceTable::parse`] does no I/O itself) and looked
//! up by reference every tick, so a lookup never allocates.

use std::collections::HashMap;

use crate::weapon::WeaponKind;

/// One named point in a weapon's motion, independent of which weapon plays it. Matches
/// [`crate::animation::stance::Stance::sequence`]'s and
/// [`crate::animation::arms::Arms::script`]'s own cases, and the `cell` column of
/// `server-sequences.tsv`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Cell {
    IdleProne,
    RunProne,
    StrafeProne,
    StopProne,
    IdleLow,
    RunLow,
    StrafeLow,
    StopLow,
    IdleTired,
    Idle,
    RunStart,
    Run,
    RunStop,
    StepStop,
    Strafe,
    StrafeStop,
    ShiftToStandProne,
    ShiftToStand,
    ShiftToCrouchProne,
    ShiftToCrouch,
    ShiftToProneLow,
    ShiftToProne,
    Guard,
    GuardWalk,
    DodgeAhead,
    DodgeBack,
    DodgeLeft,
    DodgeRight,
    DodgeFastAhead,
    DodgeFastBack,
    DodgeFastLeft,
    DodgeFastRight,
    DodgeSlowAhead,
    DodgeSlowBack,
    DodgeSlowLeft,
    DodgeSlowRight,
    JumpNone,
    JumpAhead,
    JumpBack,
    JumpLeft,
    JumpRight,
    JumpAheadLeft,
    JumpAheadRight,
    JumpBackLeft,
    JumpBackRight,
    LandNone,
    LandAhead,
    LandAheadLeft,
    LandAheadRight,
    LandBack,
    LandBackLeft,
    LandBackRight,
    LandLeft,
    LandRight,
    Climb,
    FallNotBack,
    FallBack,
    FallEndBack,
    FallEndNotBack,
    WindUp0,
    WindUp1,
    WindUp2,
    Strike0,
    Strike1,
    Strike2,
    Strike3,
    Heavy0,
    Heavy1,
    /// The arms' own cells, on top of the motion above.
    Draw,
    DrawLow,
    DrawRising,
    Sheathe,
    ArmsGuardUp,
    ArmsGuard,
    ArmsGuardWalk,
    ArmsGuardDown,
}

/// Every cell paired with its `server-sequences.tsv` spelling, the single source for
/// both directions of the name round trip.
const CELLS: &[(Cell, &str)] = &[
    (Cell::IdleProne, "idle_prone"),
    (Cell::RunProne, "run_prone"),
    (Cell::StrafeProne, "strafe_prone"),
    (Cell::StopProne, "stop_prone"),
    (Cell::IdleLow, "idle_low"),
    (Cell::RunLow, "run_low"),
    (Cell::StrafeLow, "strafe_low"),
    (Cell::StopLow, "stop_low"),
    (Cell::IdleTired, "idle_tired"),
    (Cell::Idle, "idle"),
    (Cell::RunStart, "run_start"),
    (Cell::Run, "run"),
    (Cell::RunStop, "run_stop"),
    (Cell::StepStop, "step_stop"),
    (Cell::Strafe, "strafe"),
    (Cell::StrafeStop, "strafe_stop"),
    (Cell::ShiftToStandProne, "shift_to_stand_prone"),
    (Cell::ShiftToStand, "shift_to_stand"),
    (Cell::ShiftToCrouchProne, "shift_to_crouch_prone"),
    (Cell::ShiftToCrouch, "shift_to_crouch"),
    (Cell::ShiftToProneLow, "shift_to_prone_low"),
    (Cell::ShiftToProne, "shift_to_prone"),
    (Cell::Guard, "guard"),
    (Cell::GuardWalk, "guard_walk"),
    (Cell::DodgeAhead, "dodge_ahead"),
    (Cell::DodgeBack, "dodge_back"),
    (Cell::DodgeLeft, "dodge_left"),
    (Cell::DodgeRight, "dodge_right"),
    (Cell::DodgeFastAhead, "dodge_fast_ahead"),
    (Cell::DodgeFastBack, "dodge_fast_back"),
    (Cell::DodgeFastLeft, "dodge_fast_left"),
    (Cell::DodgeFastRight, "dodge_fast_right"),
    (Cell::DodgeSlowAhead, "dodge_slow_ahead"),
    (Cell::DodgeSlowBack, "dodge_slow_back"),
    (Cell::DodgeSlowLeft, "dodge_slow_left"),
    (Cell::DodgeSlowRight, "dodge_slow_right"),
    (Cell::JumpNone, "jump_none"),
    (Cell::JumpAhead, "jump_ahead"),
    (Cell::JumpBack, "jump_back"),
    (Cell::JumpLeft, "jump_left"),
    (Cell::JumpRight, "jump_right"),
    (Cell::JumpAheadLeft, "jump_aheadleft"),
    (Cell::JumpAheadRight, "jump_aheadright"),
    (Cell::JumpBackLeft, "jump_backleft"),
    (Cell::JumpBackRight, "jump_backright"),
    (Cell::LandNone, "land_none"),
    (Cell::LandAhead, "land_ahead"),
    (Cell::LandAheadLeft, "land_aheadleft"),
    (Cell::LandAheadRight, "land_aheadright"),
    (Cell::LandBack, "land_back"),
    (Cell::LandBackLeft, "land_backleft"),
    (Cell::LandBackRight, "land_backright"),
    (Cell::LandLeft, "land_left"),
    (Cell::LandRight, "land_right"),
    (Cell::Climb, "climb"),
    (Cell::FallNotBack, "fall_notback"),
    (Cell::FallBack, "fall_back"),
    (Cell::FallEndBack, "fallend_back"),
    (Cell::FallEndNotBack, "fallend_notback"),
    (Cell::WindUp0, "windup_0"),
    (Cell::WindUp1, "windup_1"),
    (Cell::WindUp2, "windup_2"),
    (Cell::Strike0, "strike_0"),
    (Cell::Strike1, "strike_1"),
    (Cell::Strike2, "strike_2"),
    (Cell::Strike3, "strike_3"),
    (Cell::Heavy0, "heavy_0"),
    (Cell::Heavy1, "heavy_1"),
    (Cell::Draw, "draw"),
    (Cell::DrawLow, "draw_low"),
    (Cell::DrawRising, "draw_rising"),
    (Cell::Sheathe, "sheathe"),
    (Cell::ArmsGuardUp, "arms_guard_up"),
    (Cell::ArmsGuard, "arms_guard"),
    (Cell::ArmsGuardWalk, "arms_guard_walk"),
    (Cell::ArmsGuardDown, "arms_guard_down"),
];

impl Cell {
    /// Whether the number written in the code for this cell may be that of a neighbouring
    /// direction, because the right one was never seen in a measurement.
    pub(crate) const fn is_borrowed(self) -> bool {
        matches!(
            self,
            Self::ShiftToCrouch
                | Self::DodgeRight
                | Self::JumpBackRight
                | Self::LandAhead
                | Self::LandAheadLeft
                | Self::LandAheadRight
                | Self::LandBack
                | Self::LandBackLeft
                | Self::LandBackRight
                | Self::LandLeft
                | Self::LandRight
                | Self::FallNotBack
                | Self::FallEndNotBack
        )
    }

    fn parse(word: &str) -> Option<Self> {
        CELLS
            .iter()
            .find(|(_, name)| *name == word)
            .map(|(cell, _)| *cell)
    }
}

/// The parsed `.azoth/animations/server-sequences.tsv`: `weapon\tcell\tnumber` rows,
/// a header line ignored like every other line that does not parse.
#[derive(Debug, Clone, Default)]
pub struct SequenceTable {
    by_cell: HashMap<(WeaponKind, Cell), u16>,
}

impl SequenceTable {
    /// Parse the table text. Lines that are not `weapon\tcell\tnumber` with a known
    /// weapon and cell are skipped, so the header survives harmlessly.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut by_cell = HashMap::new();
        for line in text.lines() {
            let mut columns = line.split('\t');
            let (Some(weapon_word), Some(cell_word), Some(number_word)) =
                (columns.next(), columns.next(), columns.next())
            else {
                continue;
            };
            let (Some(weapon), Some(cell), Ok(number)) = (
                WeaponKind::parse_name(weapon_word),
                Cell::parse(cell_word),
                number_word.parse(),
            ) else {
                continue;
            };
            by_cell.insert((weapon, cell), number);
        }
        Self { by_cell }
    }

    /// How many cells are filled in.
    #[must_use]
    pub fn len(&self) -> usize {
        self.by_cell.len()
    }

    /// Whether the table has no cell at all, meaning no file was found: callers fall
    /// back to the two built-in weapons.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.by_cell.is_empty()
    }

    /// The sequence number for this weapon's cell, or `None` when the table has no
    /// entry (no file was loaded, or the cell was not resolved for this weapon).
    pub(crate) fn get(&self, weapon: WeaponKind, cell: Cell) -> Option<u16> {
        self.by_cell.get(&(weapon, cell)).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cell_name_parses_back_to_its_own_cell() {
        for &(cell, name) in CELLS {
            assert_eq!(Cell::parse(name), Some(cell), "name {name}");
        }
    }

    #[test]
    fn an_empty_table_answers_none_and_reports_empty() {
        let table = SequenceTable::parse("");
        assert!(table.is_empty());
        assert_eq!(table.get(WeaponKind::Greatsword, Cell::Run), None);
    }

    #[test]
    fn a_parsed_row_is_found_by_its_weapon_and_cell_and_unknown_ones_are_skipped() {
        let text = "weapon\tcell\tnumber\n\
            greatsword\trun\t1843\n\
            hatchet\trun\t1566\n\
            unknown_weapon\trun\t1\n\
            greatsword\tunknown_cell\t1\n";
        let table = SequenceTable::parse(text);
        assert_eq!(table.len(), 2);
        assert_eq!(table.get(WeaponKind::Greatsword, Cell::Run), Some(1843));
        assert_eq!(table.get(WeaponKind::Hatchet, Cell::Run), Some(1566));
        assert_eq!(table.get(WeaponKind::Sword, Cell::Run), None);
    }

    #[test]
    fn the_144_fast_and_slow_dodge_ids_match_the_canonical_names() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let fixture =
            std::fs::read_to_string(root.join("research/fixtures/animations/dodge-load-rows.tsv"))
                .expect("committed dodge load fixture");
        let table = SequenceTable::parse(&fixture);
        let cells = [
            (Cell::DodgeFastAhead, "dodge_fast_ahead"),
            (Cell::DodgeFastBack, "dodge_fast_back"),
            (Cell::DodgeFastLeft, "dodge_fast_left"),
            (Cell::DodgeFastRight, "dodge_fast_right"),
            (Cell::DodgeSlowAhead, "dodge_slow_ahead"),
            (Cell::DodgeSlowBack, "dodge_slow_back"),
            (Cell::DodgeSlowLeft, "dodge_slow_left"),
            (Cell::DodgeSlowRight, "dodge_slow_right"),
        ];
        let expected: [(&str, [u16; 8]); 18] = [
            ("unarmed", [4844, 4821, 2148, 2313, 708, 1858, 4740, 4700]),
            ("sword", [1997, 3604, 4837, 1142, 4766, 4765, 3745, 4764]),
            ("rapier", [1997, 3604, 4837, 1142, 2140, 4773, 4272, 4768]),
            ("flail", [4842, 4841, 4839, 4838, 4778, 4777, 4776, 4774]),
            (
                "sword_shield",
                [4808, 1258, 4804, 4802, 1993, 4720, 1856, 1364],
            ),
            (
                "flail_shield",
                [3413, 4818, 2254, 3956, 4728, 4424, 733, 756],
            ),
            ("hatchet", [1997, 3604, 4837, 1142, 4784, 1053, 4783, 3075]),
            (
                "greatsword",
                [4006, 2099, 4831, 3486, 2039, 4758, 4754, 3387],
            ),
            ("great_axe", [4833, 4832, 4825, 916, 4761, 4760, 2448, 4759]),
            (
                "war_hammer",
                [4833, 4832, 4825, 916, 4751, 4750, 4749, 4748],
            ),
            ("spear", [4833, 4832, 4825, 916, 4752, 1094, 3244, 2950]),
            ("bow", [3519, 4486, 834, 4005, 4742, 3993, 4741, 4241]),
            ("musket", [3238, 3585, 742, 4822, 4747, 1923, 2973, 4743]),
            (
                "blunderbuss",
                [4824, 1455, 681, 4823, 4747, 1923, 2973, 4743],
            ),
            (
                "fire_staff",
                [4820, 4819, 4231, 3672, 4403, 4736, 4114, 4731],
            ),
            (
                "life_staff",
                [4820, 4819, 4231, 3672, 1403, 4734, 4733, 4729],
            ),
            (
                "ice_gauntlet",
                [4844, 4821, 2148, 2313, 4186, 3564, 4260, 704],
            ),
            (
                "void_gauntlet",
                [4844, 4821, 2148, 2313, 4738, 2936, 2158, 3255],
            ),
        ];
        for (weapon, numbers) in expected {
            let kind = WeaponKind::parse_name(weapon).expect("weapon name");
            for ((cell, cell_name), want) in cells.iter().zip(numbers) {
                assert_eq!(table.get(kind, *cell), Some(want), "{weapon} {cell_name}");
            }
        }
    }
}
