//! What each character wears and carries when it enters.

use std::collections::HashMap;

use everfall_wire::ItemStack;

use crate::equip_load::EquipLoad;
use crate::inventory::Inventory;
use crate::weapon::WeaponKind;

/// What one character wears.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outfit {
    /// [`Inventory::paperdoll`]: the items, with the slot each is in.
    pub items: Vec<ItemStack>,
    /// [`Inventory::change`] of the inventory it is from.
    pub change: u64,
    /// If the first and the second weapon are held together with the shield.
    pub takes_shield: [bool; 2],
    /// What the first and the second weapon are.
    pub weapon_kinds: [WeaponKind; 2],
    /// Equip load class of the worn items.
    pub equip_load: EquipLoad,
}

impl From<&Inventory> for Outfit {
    fn from(inventory: &Inventory) -> Self {
        Self {
            items: inventory.paperdoll(),
            change: inventory.change(),
            takes_shield: [24, 25].map(|slot| inventory.takes_shield(slot)),
            weapon_kinds: [24, 25].map(|slot| inventory.weapon_kind(slot)),
            // shortcut: the server has no non-zero bonusEquipLoad source yet; the
            // captured paperdoll state carries 0.
            equip_load: inventory.equip_load(0),
        }
    }
}

/// The captured session is of a game version with this many fewer items than ours before
/// [`FIRST_MOVED`] and all that follow, so its numbers name other items here. Measured with the
/// inventory's own names: `research/findings/2026-12-24-paperdoll-private-group-and-worn-items.md`.
const MOVED_BY: u32 = 5;
/// The extra items are somewhere between the Azoth staff, 140, and the first bag, 1475.
const FIRST_MOVED: u32 = 1000;

/// The captured items under the numbers our client gives them.
pub(crate) fn with_our_numbers(mut captured: Vec<ItemStack>) -> Vec<ItemStack> {
    for worn in &mut captured {
        if worn.item.number >= FIRST_MOVED {
            worn.item.number += MOVED_BY;
        }
    }
    captured
}

/// The inventories of the characters that may enter.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wardrobe {
    inventories: HashMap<[u8; 16], Inventory>,
}

impl Wardrobe {
    /// Give a character this inventory.
    pub fn insert(&mut self, character_id: [u8; 16], inventory: Inventory) {
        self.inventories.insert(character_id, inventory);
    }

    /// This character's worn items and backpack, or `None` for the captured ones.
    #[must_use]
    pub fn inventory(&self, character_id: [u8; 16]) -> Option<&Inventory> {
        self.inventories.get(&character_id)
    }

    /// What this character wears, or `None` for the captured clothes.
    #[must_use]
    pub fn outfit(&self, character_id: [u8; 16]) -> Option<Outfit> {
        self.inventories.get(&character_id).map(Outfit::from)
    }
}
