//! A character's worn items and backpack, and the two moves between them.
//!
//! Pure of wire, files and the simulation: a database loader will build one of these the
//! same way the ladder does today, by handing every item its backpack place or paperdoll
//! slot, plus the paperdoll slots it fits (an item-table lookup this module does not
//! know). No operation here leaves the inventory half-changed: a refusal returns before
//! any field is written.

use std::collections::{BTreeMap, BTreeSet};

use everfall_sim::ActorId;
use everfall_wire::{Item, ItemStack};

use crate::equip_load::EquipLoad;
use crate::weapon::WeaponKind;

/// The paperdoll slot of the shield.
const SHIELD_SLOT: u32 = 27;
/// The five armour paperdoll slots: head, chest, hands, legs, feet.
const ARMOUR_SLOTS: core::ops::RangeInclusive<u32> = 0..=4;
/// The three off-hand slots (`OFF_HAND_OPTION_1..3`).
const OFF_HAND_SLOTS: core::ops::RangeInclusive<u32> = 27..=29;

/// How many stacks a backpack holds. With this many the client says it is full, and with two more
/// it never enters the world.
pub const BACKPACK_PLACES: u16 = 500;

/// The captured starting change number: the client does not need another on an
/// unmodified spawn, so a live inventory's first real change is one past this.
pub const CAPTURED_CHANGE: u64 = 6;

/// Why an [`Inventory::equip`] or [`Inventory::unequip`] did not happen.
///
/// No variant leaves the inventory mutated: every check that can fail runs before the
/// first write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InventoryError {
    /// The named backpack place is empty, or holds a different instance.
    NoSuchBackpackItem,
    /// The named paperdoll slot is empty.
    EmptySlot,
    /// The item does not fit the requested paperdoll slot.
    DoesNotFit,
    /// The quantity named is not the item's whole stack; only whole-stack moves exist.
    PartialStack,
    /// Every backpack place is taken.
    BackpackFull,
}

/// What an [`Inventory::equip`] or [`Inventory::unequip`] request decided.
///
/// Kept apart from [`everfall_sim::Decision`]: that type's correction and
/// rejection shapes ([`everfall_sim::objectives`]'s `Dropped`/`Rejection`) are the
/// Objectives family's own, and an [`InventoryError`] does not fit either one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InventoryDecision {
    /// Applied exactly as asked.
    Accepted,
    /// Not applied. The player's inventory is unchanged.
    Rejected(InventoryError),
}

/// One decided equip or unequip request: who asked, what it named and what the
/// inventory decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InventoryRecord {
    /// The Atlas card that carried the request.
    pub card: &'static str,
    /// The sending facet's local id, kept so a reply could be addressed to it.
    pub facet_id: u64,
    /// The player the request names.
    pub actor: ActorId,
    /// The paperdoll slot the request named.
    pub slot: u32,
    /// The backpack place the request named, when it named one.
    pub place: Option<u16>,
    /// What the inventory decided.
    pub decision: InventoryDecision,
}

/// One item instance and the paperdoll slots it may be equipped into.
///
/// The fit list is named by whoever loads the inventory (an item-table lookup), not
/// computed here: this module knows nothing about item tables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    /// The item itself.
    pub item: Item,
    /// The paperdoll slots this item fits. Empty means it fits none (it can be carried
    /// but never equipped).
    pub fits: Vec<u32>,
    /// A shield is held together with this weapon.
    pub takes_shield: bool,
    /// What weapon this is, or [`WeaponKind::Unarmed`] when it is not one.
    pub weapon_kind: WeaponKind,
    /// Shown weight in tenths: `floor(WeightOverride)` from the item table.
    pub weight_tenths: i32,
}

/// A character's worn items and backpack.
///
/// Slots are plain paperdoll slot numbers with no built-in coupling: the two main-hand
/// slots (24 and 25) and the shield slot (27) are three independent map entries here,
/// since nothing in the WIRE/WORLD spec ties filling one to clearing another.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Inventory {
    worn: BTreeMap<u32, Stored>,
    backpack: BTreeMap<u16, Stored>,
    /// Slots an item was taken off and that are still empty.
    emptied: BTreeSet<u32>,
    change: u64,
}

impl Inventory {
    /// Build one from its worn-by-slot and backpack-by-place maps and the change number
    /// the next replicated change should start one past.
    #[must_use]
    pub fn new(worn: BTreeMap<u32, Stored>, backpack: BTreeMap<u16, Stored>, change: u64) -> Self {
        Self {
            worn,
            backpack,
            emptied: BTreeSet::new(),
            change,
        }
    }

    /// The replicated-list change number; a successful [`Self::equip`] or
    /// [`Self::unequip`] moves this one higher.
    #[must_use]
    pub const fn change(&self) -> u64 {
        self.change
    }

    /// What is worn right now, one paperdoll slot pairing per entry.
    #[must_use]
    pub fn worn_items(&self) -> Vec<ItemStack> {
        self.worn
            .iter()
            .map(|(&slot, stored)| ItemStack {
                slot,
                item: stored.item.clone(),
            })
            .collect()
    }

    /// What to tell a client is worn. A client keeps the item of a slot that is not in the
    /// list, so a slot that was emptied stays in it, with [`Item::NOTHING`].
    #[must_use]
    pub fn paperdoll(&self) -> Vec<ItemStack> {
        let emptied = self.emptied.iter().map(|&slot| ItemStack {
            slot,
            item: Item::NOTHING,
        });
        self.worn_items().into_iter().chain(emptied).collect()
    }

    /// If the weapon worn in `slot` is held together with a shield.
    #[must_use]
    pub fn takes_shield(&self, slot: u32) -> bool {
        self.worn
            .get(&slot)
            .is_some_and(|stored| stored.takes_shield)
    }

    /// What weapon is worn in `slot`, or [`WeaponKind::Unarmed`] when the slot is empty
    /// or holds something else. A worn shield counts for the weapons that take one.
    #[must_use]
    pub fn weapon_kind(&self, slot: u32) -> WeaponKind {
        let Some(stored) = self.worn.get(&slot) else {
            return WeaponKind::Unarmed;
        };
        if stored.takes_shield && self.worn.contains_key(&SHIELD_SLOT) {
            stored.weapon_kind.with_shield()
        } else {
            stored.weapon_kind
        }
    }

    /// What is carried right now, in ascending place order.
    #[must_use]
    pub fn backpack_items(&self) -> Vec<Item> {
        self.backpack
            .values()
            .map(|stored| stored.item.clone())
            .collect()
    }

    /// The worn weight in tenths: armour and off-hand, each item already truncated.
    ///
    /// `paperdoll.paperdolldb` sets `Counts Toward Equip Load` on slots 0..=4 and
    /// 27..=29 and `Counts Toward Equip Load When Unsheathed` on none, so main weapons
    /// (24/25) never count.
    /// (research/findings/2026-12-25-paperdoll-slot-flags-and-weight-filter.md)
    #[must_use]
    pub fn equip_load_weight_tenths(&self) -> i32 {
        self.worn
            .iter()
            .filter(|(slot, _)| ARMOUR_SLOTS.contains(slot) || OFF_HAND_SLOTS.contains(slot))
            .map(|(_, stored)| stored.weight_tenths)
            .sum()
    }

    /// This inventory's equip load class, with a signed `bonusEquipLoad`.
    #[must_use]
    pub fn equip_load(&self, bonus_equip_load: i16) -> EquipLoad {
        EquipLoad::from_weight(self.equip_load_weight_tenths(), bonus_equip_load)
    }

    /// Move the backpack item at `place` into paperdoll slot `slot`.
    ///
    /// `instance` must name the item already at `place`, the whole stack of `quantity`
    /// must move, and the item must fit `slot`. An item already worn in `slot` is
    /// displaced into the place `equip` just freed.
    ///
    /// # Errors
    /// Returns an [`InventoryError`] and leaves the inventory unchanged when any of the
    /// checks above fails.
    pub fn equip(
        &mut self,
        instance: [u8; 16],
        place: u16,
        slot: u32,
        quantity: u32,
    ) -> Result<(), InventoryError> {
        let carried = self
            .backpack
            .get(&place)
            .filter(|carried| carried.item.instance == instance)
            .ok_or(InventoryError::NoSuchBackpackItem)?;
        if !carried.fits.contains(&slot) {
            return Err(InventoryError::DoesNotFit);
        }
        if carried.item.quantity != quantity {
            return Err(InventoryError::PartialStack);
        }

        let mut incoming = self.backpack.remove(&place).expect("checked above");
        incoming.item.place = None;
        let displaced = self.worn.insert(slot, incoming);
        self.emptied.remove(&slot);
        if let Some(mut displaced) = displaced {
            displaced.item.place = Some(place);
            self.backpack.insert(place, displaced);
        }
        self.change += 1;
        Ok(())
    }

    /// Move the worn item at `slot` into the backpack, at `place` when given and free,
    /// else at the first free place.
    ///
    /// The whole stack of `quantity` must move.
    ///
    /// # Errors
    /// Returns an [`InventoryError`] and leaves the inventory unchanged when `slot` is
    /// empty, `quantity` is not the item's whole stack, or the backpack has no free
    /// place left.
    pub fn unequip(
        &mut self,
        slot: u32,
        place: Option<u16>,
        quantity: u32,
    ) -> Result<(), InventoryError> {
        let worn = self.worn.get(&slot).ok_or(InventoryError::EmptySlot)?;
        if worn.item.quantity != quantity {
            return Err(InventoryError::PartialStack);
        }

        let target = match place {
            Some(place) if !self.backpack.contains_key(&place) => place,
            Some(_) | None => self
                .first_free_place()
                .ok_or(InventoryError::BackpackFull)?,
        };

        let mut leaving = self.worn.remove(&slot).expect("checked above");
        self.emptied.insert(slot);
        leaving.item.place = Some(target);
        self.backpack.insert(target, leaving);
        self.change += 1;
        Ok(())
    }

    fn first_free_place(&self) -> Option<u16> {
        (0..BACKPACK_PLACES).find(|place| !self.backpack.contains_key(place))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_worn_shield_changes_how_a_sword_is_held() {
        let sword = Stored {
            takes_shield: true,
            weapon_kind: WeaponKind::Sword,
            ..stored(1, 1, &[24])
        };
        let mut worn = BTreeMap::from([(24, sword)]);
        let alone = Inventory::new(worn.clone(), BTreeMap::new(), 1);
        assert_eq!(alone.weapon_kind(24), WeaponKind::Sword);
        worn.insert(27, stored(2, 1, &[27]));
        let shielded = Inventory::new(worn, BTreeMap::new(), 1);
        assert_eq!(shielded.weapon_kind(24), WeaponKind::SwordShield);
    }

    use super::{BACKPACK_PLACES, Inventory, InventoryError, Stored};
    use std::collections::BTreeMap;

    use crate::weapon::WeaponKind;

    use everfall_wire::{Item, ItemStack};

    fn item(instance: u8, quantity: u32) -> Item {
        Item {
            number: 100,
            quantity,
            max_durability: 0,
            durability: 0,
            serial: 0,
            gear_score: 0,
            perks: [0; 5],
            instance: [instance; 16],
            flags: 0,
            place: None,
        }
    }

    fn stored(instance: u8, quantity: u32, fits: &[u32]) -> Stored {
        Stored {
            item: item(instance, quantity),
            fits: fits.to_vec(),
            takes_shield: false,
            weapon_kind: WeaponKind::Unarmed,
            weight_tenths: 0,
        }
    }

    fn inventory() -> Inventory {
        let mut worn = BTreeMap::new();
        worn.insert(24, stored(1, 1, &[24, 25]));
        let mut backpack = BTreeMap::new();
        backpack.insert(0, stored(2, 1, &[24, 25]));
        backpack.insert(1, stored(3, 5, &[27]));
        Inventory::new(worn, backpack, 6)
    }

    #[test]
    fn worn_armour_and_off_hand_count_and_the_main_weapons_do_not() {
        let mut worn = BTreeMap::new();
        let mut head = stored(1, 1, &[0]);
        head.weight_tenths = 47;
        let mut weapon = stored(2, 1, &[24]);
        weapon.weight_tenths = 85;
        let mut shield = stored(3, 1, &[27]);
        shield.weight_tenths = 27;
        let mut off_two = stored(4, 1, &[28]);
        off_two.weight_tenths = 11;
        let mut off_three = stored(5, 1, &[29]);
        off_three.weight_tenths = 13;
        worn.insert(0, head);
        worn.insert(24, weapon);
        worn.insert(27, shield);
        worn.insert(28, off_two);
        worn.insert(29, off_three);
        let inv = Inventory::new(worn, BTreeMap::new(), 1);
        assert_eq!(inv.equip_load_weight_tenths(), 98);
        assert_eq!(inv.equip_load(0), crate::equip_load::EquipLoad::Fast);
    }

    #[test]
    fn equip_moves_the_backpack_item_into_an_empty_slot() {
        let mut inv = inventory();
        inv.equip([3; 16], 1, 27, 5)
            .expect("the shield fits 27 and is the whole stack");
        assert_eq!(inv.worn_items().len(), 2);
        assert!(!inv.backpack.contains_key(&1));
        assert_eq!(
            inv.worn.get(&27).map(|stored| stored.item.instance),
            Some([3; 16])
        );
        assert_eq!(inv.change(), 7);
    }

    #[test]
    fn equip_displaces_an_already_worn_item_into_the_freed_place() {
        let mut inv = inventory();
        inv.equip([2; 16], 0, 24, 1)
            .expect("the worn item swaps with the backpack one");
        assert_eq!(
            inv.worn.get(&24).map(|stored| stored.item.instance),
            Some([2; 16])
        );
        let displaced = inv
            .backpack
            .get(&0)
            .expect("the displaced item lands at the freed place");
        assert_eq!(displaced.item.instance, [1; 16]);
        assert_eq!(displaced.item.place, Some(0));
        assert_eq!(inv.worn_items().len(), 1);
        assert_eq!(inv.backpack_items().len(), 2);
    }

    #[test]
    fn equip_refuses_the_wrong_instance_without_mutation() {
        let mut inv = inventory();
        let before = inv.clone();
        let err = inv
            .equip([9; 16], 0, 24, 1)
            .expect_err("instance 2 sits at place 0, not 9");
        assert_eq!(err, InventoryError::NoSuchBackpackItem);
        assert_eq!(inv, before);
    }

    #[test]
    fn equip_refuses_a_slot_the_item_does_not_fit_without_mutation() {
        let mut inv = inventory();
        let before = inv.clone();
        let err = inv
            .equip([3; 16], 1, 24, 5)
            .expect_err("place 1 only fits slot 27");
        assert_eq!(err, InventoryError::DoesNotFit);
        assert_eq!(inv, before);
    }

    #[test]
    fn equip_refuses_a_partial_stack_without_mutation() {
        let mut inv = inventory();
        let before = inv.clone();
        let err = inv
            .equip([3; 16], 1, 27, 3)
            .expect_err("the stack at place 1 is 5, not 3");
        assert_eq!(err, InventoryError::PartialStack);
        assert_eq!(inv, before);
    }

    #[test]
    fn unequip_moves_the_worn_item_to_the_requested_place_when_free() {
        let mut inv = inventory();
        inv.unequip(24, Some(5), 1).expect("place 5 is free");
        assert!(!inv.worn.contains_key(&24));
        let moved = inv.backpack.get(&5).expect("the item lands at place 5");
        assert_eq!(moved.item.instance, [1; 16]);
        assert_eq!(moved.item.place, Some(5));
        assert_eq!(inv.change(), 7);
        let nothing = ItemStack {
            slot: 24,
            item: Item::NOTHING,
        };
        assert_eq!(inv.paperdoll(), [nothing], "the client must empty the slot");
        inv.equip([1; 16], 5, 24, 1).expect("back on");
        assert_eq!(inv.paperdoll(), inv.worn_items());
    }

    #[test]
    fn unequip_falls_back_to_the_first_free_place_when_the_requested_one_is_taken() {
        let mut inv = inventory();
        inv.unequip(24, Some(0), 1)
            .expect("place 0 is taken, so the first free one is used");
        assert!(
            inv.backpack.contains_key(&0),
            "place 0 still holds its own item"
        );
        let moved = inv.backpack.get(&2).expect("place 2 is the first free one");
        assert_eq!(moved.item.instance, [1; 16]);
    }

    #[test]
    fn unequip_with_no_requested_place_uses_the_first_free_one() {
        let mut inv = inventory();
        inv.unequip(24, None, 1).expect("any free place");
        assert_eq!(
            inv.backpack.get(&2).map(|stored| stored.item.instance),
            Some([1; 16])
        );
    }

    #[test]
    fn unequip_refuses_an_empty_slot_without_mutation() {
        let mut inv = inventory();
        let before = inv.clone();
        let err = inv.unequip(99, None, 1).expect_err("slot 99 is empty");
        assert_eq!(err, InventoryError::EmptySlot);
        assert_eq!(inv, before);
    }

    #[test]
    fn unequip_refuses_a_partial_stack_without_mutation() {
        let mut inv = inventory();
        let before = inv.clone();
        let err = inv
            .unequip(24, None, 2)
            .expect_err("the worn item's stack is 1, not 2");
        assert_eq!(err, InventoryError::PartialStack);
        assert_eq!(inv, before);
    }

    #[test]
    fn unequip_refuses_a_full_backpack_without_mutation() {
        let mut worn = BTreeMap::new();
        worn.insert(24, stored(1, 1, &[24]));
        let mut backpack = BTreeMap::new();
        for place in 0..BACKPACK_PLACES {
            backpack.insert(place, stored(2, 1, &[]));
        }
        let mut inv = Inventory::new(worn, backpack, 6);
        let before = inv.clone();
        let err = inv.unequip(24, None, 1).expect_err("every place is taken");
        assert_eq!(err, InventoryError::BackpackFull);
        assert_eq!(inv, before);
    }

    #[test]
    fn no_sequence_of_equips_and_unequips_loses_or_duplicates_an_item() {
        let mut inv = inventory();
        let instances_before: Vec<[u8; 16]> = all_instances(&inv);

        inv.equip([2; 16], 0, 24, 1).expect("swap into slot 24");
        inv.unequip(27, None, 0)
            .expect_err("slot 27 is empty before the next step");
        inv.equip([3; 16], 1, 27, 5)
            .expect("the shield into slot 27");
        inv.unequip(24, Some(0), 1)
            .expect("place 0 is taken, so this lands at the next free one");
        inv.unequip(27, None, 5)
            .expect("the shield back to the backpack");

        let instances_after: Vec<[u8; 16]> = all_instances(&inv);
        let mut before_sorted = instances_before.clone();
        let mut after_sorted = instances_after.clone();
        before_sorted.sort_unstable();
        after_sorted.sort_unstable();
        assert_eq!(
            before_sorted, after_sorted,
            "the same instances exist, none lost or duplicated"
        );
        assert_eq!(
            inv.change(),
            10,
            "four accepted moves; the refused one did not count"
        );
    }

    fn all_instances(inv: &Inventory) -> Vec<[u8; 16]> {
        inv.worn_items()
            .iter()
            .map(|stack| stack.item.instance)
            .chain(inv.backpack_items().iter().map(|item| item.instance))
            .collect()
    }
}
