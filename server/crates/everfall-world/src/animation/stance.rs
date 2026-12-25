//! Which sequence a motion plays, by weapon and posture, and how long it lasts.

use super::{Motion, Posture, Way, Weapon};

const RUN_START_MS: u32 = 1350;
const SHORT_STOP_MS: u32 = 550;
const LOW_STOP_MS: u32 = 350;
/// Between standing and one of the low postures, and between those two.
const SHIFT_MS: u32 = 550;
const LOW_SHIFT_MS: u32 = 900;
const CLIMB_MS: u32 = 1000;
const FALL_END_MS: u32 = 100;
/// The button held this long makes a heavy attack.
const CHARGE_MS: u32 = 650;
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

    /// The sequence of the client's `player` script for a motion.
    pub(super) const fn sequence(self, motion: Motion) -> u16 {
        // In each row: sheathed, first weapon, second weapon.
        let row: [u16; 3] = match motion {
            Motion::Idle if self.is_prone() => [3835; 3],
            Motion::RunStart | Motion::Run if self.is_prone() => [1814; 3],
            Motion::Strafe if self.is_prone() => [2304; 3],
            Motion::RunStop | Motion::StepStop | Motion::StrafeStop if self.is_prone() => [1355; 3],
            Motion::Idle if self.is_low() => [3997, 1398, 4073],
            Motion::RunStart | Motion::Run if self.is_low() => [1845, 1581, 2255],
            Motion::Strafe if self.is_low() => [1092, 1431, 1721],
            Motion::RunStop | Motion::StepStop | Motion::StrafeStop if self.is_low() => {
                [3115, 1901, 3466]
            }
            Motion::Idle if self.tired => [1296, 1135, 4075],
            Motion::Idle => [1080, 1135, 4077],
            Motion::RunStart => [2793, 2204, 2553],
            Motion::Run => [3049, 1843, 1566],
            Motion::RunStop => [1404, 2253, 2505],
            Motion::StepStop => [1369, 1199, 1139],
            Motion::Strafe => [2421, 1064, 1393],
            Motion::StrafeStop => [1373, 3050, 1141],
            Motion::Shift(Posture::Stand) if self.is_prone() => [3518; 3],
            Motion::Shift(Posture::Stand) => [1224, 3927, 3009],
            Motion::Shift(Posture::Crouch) if self.is_prone() => [3024; 3],
            // Up from a crouch was not seen when sheathed.
            Motion::Shift(Posture::Crouch) => [3925, 3925, 2914],
            Motion::Shift(Posture::Prone) if self.is_low() => [3896; 3],
            Motion::Shift(Posture::Prone) => [3871; 3],
            Motion::Guard => [1672, 1672, 1248],
            Motion::GuardWalk => [1250, 1250, 1037],
            Motion::Dodge(Way::Ahead | Way::AheadLeft | Way::AheadRight) => [4840, 1789, 2654],
            Motion::Dodge(Way::Back | Way::BackLeft | Way::BackRight) => [4876, 4886, 1396],
            Motion::Dodge(Way::Left) => [4037, 1309, 3262],
            // To the right with the first weapon was not seen.
            Motion::Dodge(Way::Right) => [1549, 1549, 4895],
            Motion::Jump(None) => [685, 1586, 1842],
            Motion::Jump(Some(Way::Ahead)) => [1207, 1560, 3674],
            Motion::Jump(Some(Way::Back)) => [1040, 813, 776],
            Motion::Jump(Some(Way::Left)) => [862, 829, 792],
            Motion::Jump(Some(Way::Right)) => [963, 2715, 793],
            Motion::Jump(Some(Way::AheadLeft)) => [935, 819, 789],
            Motion::Jump(Some(Way::AheadRight)) => [1134, 1809, 3251],
            Motion::Jump(Some(Way::BackLeft)) => [3427, 809, 775],
            // Sheathed this way was not seen.
            Motion::Jump(Some(Way::BackRight)) => [3427, 3130, 3601],
            // Landings not seen take that of the nearest way: with the first weapon to the
            // left and straight back, with the second straight back and to the right.
            Motion::Land(None) | Motion::FallEnd(None) => [2375, 4541, 1769],
            Motion::Land(Some(Way::Ahead)) => [788, 2487, 4068],
            Motion::Land(Some(Way::AheadLeft)) => [4349, 4380, 2657],
            Motion::Land(Some(Way::AheadRight)) => [4349, 4372, 4390],
            Motion::Land(Some(Way::Back)) => [4359, 2487, 2962],
            Motion::Land(Some(Way::BackLeft)) => [4360, 2398, 2962],
            Motion::Land(Some(Way::BackRight)) => [4360, 1212, 1027],
            Motion::Land(Some(Way::Left)) => [4348, 2487, 4389],
            Motion::Land(Some(Way::Right)) => [4338, 910, 4389],
            Motion::Climb => [2901; 3],
            // Seen backwards with all three, and ahead with the first weapon only.
            Motion::Fall(Some(way)) if !way.is_back() => [2582, 4585, 3868],
            Motion::Fall(_) => [2582, 4586, 3868],
            Motion::FallEnd(Some(way)) if way.is_back() => [2668, 3789, 4463],
            Motion::FallEnd(Some(_)) => [2668, 4422, 4463],
            Motion::WindUp(0) => [4119, 4119, 598],
            Motion::WindUp(1) => [1658, 1658, 598],
            Motion::WindUp(_) => [3046, 3046, 598],
            Motion::Strike(0) => [4509, 4509, 457],
            Motion::Strike(1) => [485, 485, 478],
            Motion::Strike(2) => [493, 493, 800],
            Motion::Strike(_) => [493, 493, 496],
            Motion::Heavy(0) => [56, 56, 580],
            Motion::Heavy(_) => [3994, 3994, 580],
        };
        match (self.drawn && !self.stowed, self.weapon) {
            (false, _) => row[0],
            (true, Weapon::First) => row[1],
            (true, Weapon::Second) => row[2],
        }
    }

    /// How long a motion lasts by itself, or `None` if only a key ends it.
    pub(super) const fn duration_ms(self, motion: Motion) -> Option<u32> {
        let first = matches!(self.weapon, Weapon::First);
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
            Motion::RunStop if self.drawn && first => 650,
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
            Motion::Strike(0) if first => 2000,
            Motion::Strike(1) if first => 2050,
            Motion::Strike(_) if first => 1750,
            Motion::Strike(_) => 1600,
            Motion::Heavy(0) if first => 2750,
            Motion::Heavy(_) if first => 2200,
            Motion::Heavy(_) => 2000,
        })
    }

    /// From when a light attack gives way to a dodge asked for during it.
    pub(super) const fn dodge_from_ms(self) -> u32 {
        match self.weapon {
            Weapon::First => 850,
            Weapon::Second => 450,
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
    pub(super) const fn chain(self, place: u8) -> Option<Chain> {
        let (press_from_ms, starts_ms, next) = match (self.weapon, place) {
            (Weapon::First, 0 | 1) => (350, 650, place + 1),
            (Weapon::First, _) => return None,
            (Weapon::Second, 0) => (100, 450, 1),
            (Weapon::Second, 1) => (100, 250, 2),
            (Weapon::Second, 2) => (100, 350, 3),
            (Weapon::Second, _) => (100, 500, 0),
        };
        Some(Chain {
            press_from_ms,
            starts_ms,
            next,
        })
    }
}

/// How one light attack leads to the next.
pub(super) struct Chain {
    /// A press before this does not count.
    pub(super) press_from_ms: u32,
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
