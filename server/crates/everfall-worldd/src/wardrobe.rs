//! What each local character wears and carries, from one text file per character.
//!
//! `.azoth/wardrobe/<character name>.txt` has one change per line over the captured
//! worn items and an EMPTY backpack:
//!
//! * `<slot> <item id> [gear score] [perks=Id,Id]` puts the item in a paperdoll slot,
//!   `-` instead of an item id empties the slot;
//! * `bag <item id> [gear score] [xN] [perks=Id,Id]` adds the item to the backpack, at
//!   the next free place.
//!
//! `.azoth/wardrobe/default.txt` applies to every local character before its own file.
//! The files are read again each time a player connects.
//!
//! shortcut: this is for tests. An inventory in the database replaces it.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::str::SplitWhitespace;
use std::sync::Arc;
use std::{env, fs};

use everfall_world::{
    BACKPACK_PLACES, CAPTURED_CHANGE, Inventory, Item, ItemStack, Stored, Wardrobe, WeaponKind,
};

use crate::items::{ItemDefinition, Items};
use crate::log;
use crate::perks::Perks;

const FOLDER_ENV: &str = "EVERFALL_WARDROBE_DIR";
const DEFAULT_FOLDER: &str = ".azoth/wardrobe";
const DEFAULT_FILE_NAME: &str = "default.txt";
/// Above every serial number of the captured items.
const FIRST_SERIAL: u32 = 1_000_000;
/// Above every worn item's serial (one per slot, at most a few dozen): where a
/// bag line's own serial numbers start.
const FIRST_BAG_SERIAL: u32 = FIRST_SERIAL + 10_000;
/// How many perks an item can carry; the same width as [`everfall_world::Item::perks`].
const MAX_PERKS: usize = 5;

/// The slots a line can name: the name, the number, and the words of the items that fit.
const SLOTS: [(&str, u32, &[&str]); 16] = [
    ("head", 0, &["EquippableHead"]),
    ("chest", 1, &["EquippableChest"]),
    ("hands", 2, &["EquippableHands"]),
    ("legs", 3, &["EquippableLegs"]),
    ("feet", 4, &["EquippableFeet"]),
    ("amulet", 5, &["EquippableAmulet"]),
    ("earring", 6, &["EquippableToken"]),
    ("ring", 7, &["EquippableRing"]),
    ("arrows", 12, &["Ammo"]),
    ("cartridges", 13, &["Ammo"]),
    ("weapon1", 24, &["EquippableMainHand", "EquippableTwoHand"]),
    ("weapon2", 25, &["EquippableMainHand", "EquippableTwoHand"]),
    ("shield", 27, &["EquippableOffHand"]),
    ("bag1", 30, &["Bag"]),
    ("bag2", 31, &["Bag"]),
    ("bag3", 32, &["Bag"]),
];

/// Where the inventories are, and the items and perks they are made of.
#[derive(Debug, Default)]
pub(crate) struct Outfits {
    folder: PathBuf,
    items: Items,
    perks: Perks,
}

impl Outfits {
    pub(crate) fn from_env() -> Self {
        let perks = Perks::from_env();
        Self {
            folder: env::var_os(FOLDER_ENV).map_or_else(|| DEFAULT_FOLDER.into(), PathBuf::from),
            items: Items::from_env(&perks),
            perks,
        }
    }

    pub(crate) fn known_items(&self) -> usize {
        self.items.len()
    }

    /// The inventory of every local character, as their files are now.
    ///
    /// The backpack always starts empty: the captured 341 stacks are not the local
    /// characters' own, so only `bag` lines (`default.txt` first, then the
    /// character's own file) fill it.
    pub(crate) fn wardrobe(&self, captured: &[ItemStack]) -> Arc<Wardrobe> {
        let default_text =
            fs::read_to_string(self.folder.join(DEFAULT_FILE_NAME)).unwrap_or_default();
        let mut wardrobe = Wardrobe::default();
        for (character_id, name) in everfall_identity::local_characters() {
            let mut worn = captured.to_vec();
            let mut bag: Vec<Item> = Vec::new();
            let own_text =
                fs::read_to_string(self.folder.join(format!("{name}.txt"))).unwrap_or_default();
            for (source, text) in [
                ("default", default_text.as_str()),
                (name.as_str(), own_text.as_str()),
            ] {
                for line in text.lines() {
                    if let Err(reason) = change(
                        &mut worn,
                        &mut bag,
                        line,
                        &self.items,
                        &self.perks,
                        character_id,
                    ) {
                        log::log(format_args!(
                            "wardrobe of {name} ({source}): '{line}': {reason}"
                        ));
                    }
                }
            }
            wardrobe.insert(character_id, self.build_inventory(worn, bag));
        }
        Arc::new(wardrobe)
    }

    fn build_inventory(&self, worn: Vec<ItemStack>, bag: Vec<Item>) -> Inventory {
        let worn_map: BTreeMap<u32, Stored> = worn
            .into_iter()
            .map(|stack| {
                let fits = self.fits_or(stack.item.number, || vec![stack.slot]);
                (
                    stack.slot,
                    Stored {
                        takes_shield: self.takes_shield(stack.item.number),
                        weapon_kind: self.weapon_kind(stack.item.number),
                        weight_tenths: self.weight_tenths(stack.item.number),
                        item: stack.item,
                        fits,
                    },
                )
            })
            .collect();
        let capped = bag.len().min(BACKPACK_PLACES as usize);
        if capped < bag.len() {
            log::log(format_args!(
                "wardrobe backpack: {} bag lines, keeping the first {capped}",
                bag.len()
            ));
        }
        let backpack_map: BTreeMap<u16, Stored> = bag
            .into_iter()
            .take(capped)
            .enumerate()
            .map(|(index, mut item)| {
                let place = index as u16;
                item.place = Some(place);
                let fits = self.fits_or(item.number, Vec::new);
                let takes_shield = self.takes_shield(item.number);
                let weapon_kind = self.weapon_kind(item.number);
                let weight_tenths = self.weight_tenths(item.number);
                (
                    place,
                    Stored {
                        item,
                        fits,
                        takes_shield,
                        weapon_kind,
                        weight_tenths,
                    },
                )
            })
            .collect();
        Inventory::new(worn_map, backpack_map, CAPTURED_CHANGE)
    }

    fn takes_shield(&self, number: u32) -> bool {
        self.items
            .get_by_number(number)
            .is_some_and(|definition| definition.takes_shield)
    }

    fn weapon_kind(&self, number: u32) -> WeaponKind {
        self.items
            .get_by_number(number)
            .map_or(WeaponKind::Unarmed, |definition| definition.weapon_kind)
    }

    fn weight_tenths(&self, number: u32) -> i32 {
        self.items
            .get_by_number(number)
            .map_or(0, |definition| definition.weight_tenths)
    }

    fn fits_or(&self, number: u32, fallback: impl FnOnce() -> Vec<u32>) -> Vec<u32> {
        self.items
            .get_by_number(number)
            .map_or_else(fallback, fitting_slots)
    }
}

fn fitting_slots(definition: &ItemDefinition) -> Vec<u32> {
    SLOTS
        .iter()
        .filter(|(_, _, fitting)| {
            definition
                .slots
                .iter()
                .any(|word| fitting.contains(&word.as_str()))
        })
        .map(|&(_, slot, _)| slot)
        .collect()
}

fn change(
    worn: &mut Vec<ItemStack>,
    bag: &mut Vec<Item>,
    line: &str,
    items: &Items,
    perks: &Perks,
    character_id: [u8; 16],
) -> Result<(), &'static str> {
    let mut words = line.split_whitespace();
    let Some(first) = words.next().filter(|word| !word.starts_with('#')) else {
        return Ok(());
    };
    if first == "bag" {
        return bag_change(bag, words, items, perks, character_id);
    }
    slot_change(worn, first, words, items, perks, character_id)
}

fn slot_change(
    worn: &mut Vec<ItemStack>,
    slot_name: &str,
    mut words: SplitWhitespace<'_>,
    items: &Items,
    perks: &Perks,
    character_id: [u8; 16],
) -> Result<(), &'static str> {
    let &(_, slot, fitting) = SLOTS
        .iter()
        .find(|(name, ..)| *name == slot_name)
        .ok_or("no such slot")?;
    let id = words.next().ok_or("no item")?;
    let item = if id == "-" {
        None
    } else {
        let definition = fitting_definition(id, fitting, items)?;
        let (gear_score, perk_numbers) = parse_slot_tail(words, definition, perks)?;
        Some(Item {
            number: definition.number,
            quantity: 1,
            max_durability: definition.max_durability,
            durability: definition.max_durability.into(),
            serial: FIRST_SERIAL + slot,
            gear_score,
            perks: perk_numbers,
            instance: instance(character_id, slot),
            flags: 1,
            place: None,
        })
    };
    worn.retain(|worn| worn.slot != slot);
    worn.extend(item.map(|item| ItemStack { slot, item }));
    Ok(())
}

fn bag_change(
    bag: &mut Vec<Item>,
    mut words: SplitWhitespace<'_>,
    items: &Items,
    perks: &Perks,
    character_id: [u8; 16],
) -> Result<(), &'static str> {
    let id = words.next().ok_or("no item")?;
    let definition = items.get(id).ok_or("no such item")?;
    let (gear_score, quantity, perk_numbers) = parse_bag_tail(words, definition, perks)?;
    let line_index = u32::try_from(bag.len()).map_err(|_| "too many bag lines")?;
    bag.push(Item {
        number: definition.number,
        quantity,
        max_durability: definition.max_durability,
        durability: definition.max_durability.into(),
        serial: FIRST_BAG_SERIAL + line_index,
        gear_score,
        perks: perk_numbers,
        instance: bag_instance(character_id, line_index),
        flags: u8::from(definition.max_durability != 0),
        // Overwritten with the backpack place once every line is read.
        place: Some(0),
    });
    Ok(())
}

/// The item's definition, when it both exists and fits one of these words.
fn fitting_definition<'a>(
    id: &str,
    fitting: &[&str],
    items: &'a Items,
) -> Result<&'a ItemDefinition, &'static str> {
    let definition = items.get(id).ok_or("no such item")?;
    if !definition
        .slots
        .iter()
        .any(|word| fitting.contains(&word.as_str()))
    {
        return Err("the item does not go in this slot");
    }
    Ok(definition)
}

/// A worn item's trailing tokens: an optional gear score, then an optional
/// `perks=Id,Id`.
fn parse_slot_tail(
    words: SplitWhitespace<'_>,
    definition: &ItemDefinition,
    perks: &Perks,
) -> Result<(u16, [u16; MAX_PERKS]), &'static str> {
    let mut gear_score = definition.max_gear_score;
    let mut perk_numbers = definition.perks;
    for word in words {
        if let Some(names) = word.strip_prefix("perks=") {
            perk_numbers = parse_perks(names, perks)?;
        } else {
            gear_score = word.parse().map_err(|_| "not a gear score")?;
        }
    }
    Ok((gear_score, perk_numbers))
}

/// A bag item's trailing tokens: an optional gear score, an optional `xN`
/// quantity, then an optional `perks=Id,Id`, in any order.
fn parse_bag_tail(
    words: SplitWhitespace<'_>,
    definition: &ItemDefinition,
    perks: &Perks,
) -> Result<(u16, u32, [u16; MAX_PERKS]), &'static str> {
    let mut gear_score = definition.max_gear_score;
    let mut quantity = 1_u32;
    let mut perk_numbers = definition.perks;
    for word in words {
        if let Some(names) = word.strip_prefix("perks=") {
            perk_numbers = parse_perks(names, perks)?;
        } else if let Some(count) = word.strip_prefix('x') {
            quantity = count.parse().map_err(|_| "not a quantity")?;
        } else {
            gear_score = word.parse().map_err(|_| "not a gear score")?;
        }
    }
    Ok((gear_score, quantity, perk_numbers))
}

fn parse_perks(names: &str, perks: &Perks) -> Result<[u16; MAX_PERKS], &'static str> {
    let listed: Vec<&str> = names.split(',').collect();
    if listed.len() > MAX_PERKS {
        return Err("too many perks");
    }
    let mut out = [0_u16; MAX_PERKS];
    for (slot, name) in out.iter_mut().zip(listed) {
        *slot = perks.get(name);
    }
    Ok(out)
}

/// The id of what a character wears in a slot at the start.
fn instance(character_id: [u8; 16], slot: u32) -> [u8; 16] {
    item_id(character_id, "worn", slot)
}

/// The id of what a bag line puts in the backpack.
fn bag_instance(character_id: [u8; 16], line_index: u32) -> [u8; 16] {
    item_id(character_id, "bag", line_index)
}

/// A UUID that differs in every part from those of the other items. With ids that differ only
/// in the last byte the client takes several worn pieces for one and does not add up their armour.
fn item_id(character_id: [u8; 16], from: &str, index: u32) -> [u8; 16] {
    let half = |part: u8| {
        let mut hasher = DefaultHasher::new();
        (character_id, from, index, part).hash(&mut hasher);
        hasher.finish().to_be_bytes()
    };
    let mut id = [0; 16];
    id[..8].copy_from_slice(&half(0));
    id[8..].copy_from_slice(&half(1));
    // Version 4, RFC 9562 variant.
    id[6] = id[6] & 0x0f | 0x40;
    id[8] = id[8] & 0x3f | 0x80;
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "number\tid\tslots\tdurability\tweight\ttier\tmin\tmax\tclass\ttwo\tperks\n\
        17893\tMediumHead\tEquippableHead\t750\t40\t5\t625\t650\tMedium\t0\t\n\
        25729\tMusket\tEquippableTwoHand\t3000\t106\t5\t650\t700\t-\t1\t\n\
        4890\tPotionHealthT5\tConsumable\t0\t1\t5\t0\t0\t-\t0\tPerkID_A\n";

    const PERKS: &str = "number\tid\tname_es\tname_en\n1\tPerkID_A\tA\tA\n2\tPerkID_B\tB\tB\n";

    fn parts(lines: &[&str]) -> (Vec<ItemStack>, Vec<Item>, Vec<Result<(), &'static str>>) {
        let items = Items::parse(TABLE, &Perks::parse(PERKS));
        let perks = Perks::parse(PERKS);
        let mut worn = Vec::new();
        let mut bag = Vec::new();
        let results = lines
            .iter()
            .map(|line| change(&mut worn, &mut bag, line, &items, &perks, [7; 16]))
            .collect();
        (worn, bag, results)
    }

    #[test]
    fn a_line_puts_an_item_in_a_slot_and_a_dash_takes_it_off() {
        let (worn, _bag, results) = parts(&[
            "head mediumhead 640",
            "weapon1 Musket",
            "head -",
            "# note",
            "",
        ]);
        assert!(results.iter().all(Result::is_ok));
        assert_eq!(worn.len(), 1);
        assert_eq!((worn[0].slot, worn[0].item.number), (24, 25729));
        assert_eq!(worn[0].item.gear_score, 700);
    }

    #[test]
    fn an_item_goes_only_where_it_fits() {
        let (worn, _bag, results) = parts(&["chest Musket", "head Unknown", "hat Musket"]);
        assert!(worn.is_empty());
        assert!(results.iter().all(Result::is_err));
    }

    #[test]
    fn a_slot_line_takes_an_optional_perks_override() {
        let (worn, _bag, results) = parts(&["head MediumHead perks=PerkID_B"]);
        assert!(results.iter().all(Result::is_ok));
        assert_eq!(worn[0].item.perks, [2, 0, 0, 0, 0]);
    }

    #[test]
    fn a_bag_line_adds_a_stack_with_the_items_default_perks() {
        let (_worn, bag, results) = parts(&["bag PotionHealthT5 x20"]);
        assert!(results.iter().all(Result::is_ok), "{results:?}");
        assert_eq!(bag.len(), 1);
        assert_eq!(bag[0].number, 4890);
        assert_eq!(bag[0].quantity, 20);
        assert_eq!(
            bag[0].perks,
            [1, 0, 0, 0, 0],
            "the item table's own default"
        );
        assert_eq!(bag[0].flags, 0, "no durability");
    }

    #[test]
    fn a_bag_line_can_override_perks_and_two_bag_lines_get_distinct_instances() {
        let (_worn, bag, results) = parts(&["bag Musket perks=PerkID_B", "bag Musket"]);
        assert!(results.iter().all(Result::is_ok), "{results:?}");
        assert_eq!(bag.len(), 2);
        assert_eq!(bag[0].perks, [2, 0, 0, 0, 0]);
        assert_eq!(bag[1].perks, [0; 5], "no table default and no override");
        assert_ne!(bag[0].instance, bag[1].instance);
        assert_eq!(bag[0].flags, 1, "has durability");
    }

    #[test]
    fn an_unknown_bag_item_is_refused() {
        let (_worn, bag, results) = parts(&["bag NoSuchItem"]);
        assert!(bag.is_empty());
        assert!(results.iter().all(Result::is_err));
    }
}
