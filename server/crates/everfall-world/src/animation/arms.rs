//! What the arms do on top of the motion: weapons, guard and inventory.

use core::f32::consts::PI;

use super::sequences::{Cell, SequenceTable};
use super::{Motion, Weapon, weapon_index};
use crate::weapon::WeaponKind;

/// What the arms do on top of the motion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Arms {
    Free,
    Draw(Weapon),
    /// The same in a crouch.
    DrawLow(Weapon),
    /// The same by itself, as a player who lay down rises.
    DrawRising(Weapon),
    Sheathe(Weapon),
    GuardUp(Weapon),
    Guard(Weapon),
    GuardDown(Weapon),
    OpenInventory,
    Inventory,
    CloseInventory,
    OpenInventoryMoving,
    InventoryMoving,
    CloseInventoryMoving,
}

/// How long a standing draw keeps the arms busy.
///
/// Read from the owner's client (`research/findings/2026-12-28-draw-and-sheathe-times.md`).
/// shortcut: a weapon nobody measured takes the time of the slot, which is that of the
/// greatsword or the hatchet; that finding lists them.
const fn draw_ms(weapon: Weapon, kinds: [WeaponKind; 2]) -> u32 {
    match (kinds[weapon_index(weapon)], weapon) {
        (WeaponKind::FireStaff | WeaponKind::LifeStaff, _) => 500,
        (WeaponKind::Bow, _) => 550,
        (WeaponKind::Musket | WeaponKind::Blunderbuss | WeaponKind::Spear, _) => 700,
        (WeaponKind::SwordShield | WeaponKind::Hatchet, _) => 850,
        (WeaponKind::FlailShield, _) => 900,
        (
            WeaponKind::IceGauntlet
            | WeaponKind::VoidGauntlet
            | WeaponKind::Rapier
            | WeaponKind::Warhammer
            | WeaponKind::GreatAxe,
            _,
        ) => 1000,
        (WeaponKind::Greatsword, _) | (_, Weapon::First) => 1500,
        (_, Weapon::Second) => 850,
    }
}

/// The same in a crouch.
const fn draw_low_ms(weapon: Weapon, kinds: [WeaponKind; 2]) -> u32 {
    match (kinds[weapon_index(weapon)], weapon) {
        (WeaponKind::FireStaff, _) => 1250,
        (WeaponKind::Hatchet, _) => 1050,
        (WeaponKind::Greatsword, _) | (_, Weapon::First) => 1500,
        (_, Weapon::Second) => 1050,
    }
}

/// The same for putting a weapon away, standing.
const fn sheathe_ms(weapon: Weapon, kinds: [WeaponKind; 2]) -> u32 {
    match (kinds[weapon_index(weapon)], weapon) {
        (WeaponKind::Flail, _) => 600,
        (WeaponKind::IceGauntlet | WeaponKind::VoidGauntlet, _) => 900,
        (WeaponKind::FireStaff | WeaponKind::LifeStaff, _) => 950,
        (WeaponKind::Bow | WeaponKind::Musket | WeaponKind::Blunderbuss, _) => 1000,
        (WeaponKind::Hatchet, _) => 400,
        (WeaponKind::Greatsword, _) | (_, Weapon::First) => 800,
        (_, Weapon::Second) => 400,
    }
}

impl Arms {
    /// The state and sequence of the client's `player` script, on top of this motion.
    ///
    /// Tries `sequences` first, keyed by the weapon's own kind and the action's
    /// [`Cell`]; with no matching row falls back to the numbers measured for the two
    /// weapons every player spawns with -- shortcut: the greatsword for
    /// [`Weapon::First`], the hatchet for [`Weapon::Second`]. The inventory's own
    /// sequences do not vary by weapon.
    pub(super) fn script(
        self,
        motion: Motion,
        kinds: [WeaponKind; 2],
        sequences: &SequenceTable,
    ) -> (u16, Option<u16>) {
        use Weapon::{First, Second};
        let (state, weapon, cell, legacy): (u16, Option<Weapon>, Option<Cell>, Option<u16>) =
            match self {
                Self::Free => (44, None, None, None),
                Self::Draw(First) => (43, Some(First), Some(Cell::Draw), Some(2466)),
                Self::Draw(Second) => (43, Some(Second), Some(Cell::Draw), Some(3249)),
                Self::DrawLow(First) => (43, Some(First), Some(Cell::DrawLow), Some(3187)),
                Self::DrawRising(First) => (43, Some(First), Some(Cell::DrawRising), Some(3187)),
                Self::DrawLow(Second) => (43, Some(Second), Some(Cell::DrawLow), Some(3233)),
                Self::DrawRising(Second) => (43, Some(Second), Some(Cell::DrawRising), Some(1610)),
                Self::Sheathe(First) => (43, Some(First), Some(Cell::Sheathe), Some(2010)),
                Self::Sheathe(Second) => (43, Some(Second), Some(Cell::Sheathe), Some(2698)),
                Self::GuardUp(First) => (36, Some(First), Some(Cell::ArmsGuardUp), Some(2868)),
                Self::GuardUp(Second) => (36, Some(Second), Some(Cell::ArmsGuardUp), Some(4098)),
                Self::Guard(First) => (36, Some(First), Some(Cell::ArmsGuard), Some(2350)),
                Self::Guard(Second) if motion.is_moving() => {
                    (36, Some(Second), Some(Cell::ArmsGuardWalk), Some(4449))
                }
                Self::Guard(Second) => (36, Some(Second), Some(Cell::ArmsGuard), Some(1048)),
                Self::GuardDown(First) => (44, Some(First), Some(Cell::ArmsGuardDown), Some(3052)),
                Self::GuardDown(Second) => {
                    (44, Some(Second), Some(Cell::ArmsGuardDown), Some(5014))
                }
                Self::OpenInventory => (34, None, None, Some(2773)),
                Self::Inventory => (34, None, None, Some(648)),
                Self::CloseInventory => (34, None, None, Some(2954)),
                Self::OpenInventoryMoving => (34, None, None, Some(1151)),
                Self::InventoryMoving => (34, None, None, Some(614)),
                Self::CloseInventoryMoving => (34, None, None, Some(3698)),
            };
        let sequence = match (weapon, cell) {
            (Some(weapon), Some(cell)) => {
                let kind = kinds[weapon_index(weapon)];
                let measured = matches!(
                    (weapon, kind),
                    (First, WeaponKind::Greatsword) | (Second, WeaponKind::Hatchet)
                );
                if measured {
                    legacy
                } else {
                    sequences.get(kind, cell).or(legacy)
                }
            }
            _ => legacy,
        };
        (state, sequence)
    }

    /// What follows, and after how long.
    pub(super) const fn next(self, kinds: [WeaponKind; 2]) -> Option<(u32, Self)> {
        Some(match self {
            Self::Free | Self::Guard(_) | Self::Inventory | Self::InventoryMoving => return None,
            Self::Draw(weapon) => (draw_ms(weapon, kinds), Self::Free),
            Self::DrawLow(weapon) => (draw_low_ms(weapon, kinds), Self::Free),
            Self::DrawRising(Weapon::First) => (1500, Self::Free),
            Self::Sheathe(weapon) => (sheathe_ms(weapon, kinds), Self::Free),
            Self::GuardUp(weapon) => (150, Self::Guard(weapon)),
            Self::DrawRising(Weapon::Second) | Self::GuardDown(_) => (700, Self::Free),
            Self::OpenInventory => (1500, Self::Inventory),
            Self::CloseInventory => (750, Self::Free),
            Self::OpenInventoryMoving => (800, Self::InventoryMoving),
            Self::CloseInventoryMoving => (50, Self::Free),
        })
    }

    pub(super) const fn is_draw(self) -> bool {
        matches!(self, Self::Draw(_) | Self::DrawLow(_) | Self::DrawRising(_))
    }

    pub(super) const fn is_inventory(self) -> bool {
        matches!(
            self,
            Self::OpenInventory
                | Self::Inventory
                | Self::CloseInventory
                | Self::OpenInventoryMoving
                | Self::InventoryMoving
                | Self::CloseInventoryMoving
        )
    }

    /// The inventory has other sequences on the move. A player who stops opens it again.
    pub(super) const fn with_motion(self, before: Self, motion: Motion) -> Self {
        let standing = matches!(motion, Motion::Idle);
        match self {
            // These take the whole body.
            _ if matches!(motion, Motion::Dodge(_)) && !self.is_inventory() => Self::Free,
            _ if (motion.is_attack() || matches!(motion, Motion::Jump(_))) && self.is_draw() => {
                Self::Free
            }
            Self::OpenInventory if !standing && !before.is_inventory() => Self::OpenInventoryMoving,
            Self::OpenInventory | Self::Inventory if !standing => Self::InventoryMoving,
            Self::CloseInventory if !standing => Self::CloseInventoryMoving,
            Self::OpenInventoryMoving | Self::InventoryMoving if standing => Self::OpenInventory,
            _ => self,
        }
    }

    /// How far a sequence has turned the player, in radians. The inventory shows the player
    /// from the front, and closing it turns them back.
    pub(super) fn turn(self, elapsed_ms: u32) -> f32 {
        let (starts_ms, lasts_ms, turn) = match self {
            Self::OpenInventory => (150, 600, PI),
            Self::CloseInventory => (15, 300, -PI),
            _ => return 0.0,
        };
        let elapsed_ms = u16::try_from(elapsed_ms).unwrap_or(u16::MAX);
        let since = elapsed_ms.saturating_sub(starts_ms).min(lasts_ms);
        let part = f32::from(since) / f32::from(lasts_ms);
        turn * part * part * (3.0 - 2.0 * part)
    }
}
