//! The items of the game, from the table `everfall-pak equipment` writes.

use std::collections::HashMap;
use std::{env, fs};

use everfall_world::WeaponKind;

use crate::perks::Perks;

const FILE_ENV: &str = "EVERFALL_ITEMS_FILE";
const DEFAULT_FILE: &str = ".azoth/items/server-items.tsv";

/// What the server knows of an item definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ItemDefinition {
    /// How the client knows it.
    pub(crate) number: u32,
    /// The slots it goes in, in the game's words.
    pub(crate) slots: Vec<String>,
    pub(crate) max_durability: u16,
    pub(crate) max_gear_score: u16,
    /// Default perk numbers, 0 for none: the item table's own `perks` column,
    /// resolved through the perks table. [`everfall_world::Item::perks`] is the
    /// same five-wide array.
    pub(crate) perks: [u16; 5],
    /// A shield is held together with this weapon.
    pub(crate) takes_shield: bool,
    /// What weapon this is, or [`WeaponKind::Unarmed`] when it is not one.
    pub(crate) weapon_kind: WeaponKind,
    /// Shown weight in tenths: `floor(WeightOverride)`.
    pub(crate) weight_tenths: i32,
}

/// Every item that can be worn or carried, by its id in lower case and by its number.
#[derive(Debug, Default)]
pub(crate) struct Items {
    by_id: HashMap<String, ItemDefinition>,
    by_number: HashMap<u32, String>,
}

impl Items {
    pub(crate) fn from_env(perks: &Perks) -> Self {
        let file = env::var(FILE_ENV).unwrap_or_else(|_| DEFAULT_FILE.to_owned());
        Self::parse(&fs::read_to_string(file).unwrap_or_default(), perks)
    }

    /// Lines that are not an item are left out: the first one is the header.
    pub(crate) fn parse(table: &str, perks: &Perks) -> Self {
        let mut by_id = HashMap::new();
        let mut by_number = HashMap::new();
        for line in table.lines() {
            if let Some((id, item)) = definition(line, perks) {
                by_number.insert(item.number, id.clone());
                by_id.insert(id, item);
            }
        }
        Self { by_id, by_number }
    }

    pub(crate) fn len(&self) -> usize {
        self.by_id.len()
    }

    pub(crate) fn get(&self, id: &str) -> Option<&ItemDefinition> {
        self.by_id.get(&id.to_ascii_lowercase())
    }

    /// The item's definition from its wire number, when the number is in the table.
    pub(crate) fn get_by_number(&self, number: u32) -> Option<&ItemDefinition> {
        self.by_number
            .get(&number)
            .and_then(|id| self.by_id.get(id))
    }
}

fn definition(line: &str, perks: &Perks) -> Option<(String, ItemDefinition)> {
    let mut columns = line.split('\t');
    let number = columns.next()?.parse().ok()?;
    let id = columns.next()?.to_ascii_lowercase();
    let slots = columns.next()?.split(',').map(str::to_owned).collect();
    let max_durability = columns.next()?.parse().ok()?;
    let [_weight, _tier, _min_gear_score] = [columns.next()?, columns.next()?, columns.next()?];
    let max_gear_score = columns.next()?.parse().ok()?;
    let [_weight_class, _two_handed] = [columns.next()?, columns.next()?];
    // These columns are newer than the rest and may be absent on an older table.
    let perk_names = columns.next().unwrap_or("");
    let weight_tenths = columns
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let weapon_kind = columns
        .next()
        .map_or(WeaponKind::Unarmed, WeaponKind::from_tag);
    let takes_shield = columns.next() == Some("1");
    let item = ItemDefinition {
        number,
        slots,
        max_durability,
        max_gear_score,
        perks: perk_numbers(perk_names, perks),
        takes_shield,
        weapon_kind,
        weight_tenths,
    };
    Some((id, item))
}

fn perk_numbers(names: &str, perks: &Perks) -> [u16; 5] {
    let mut out = [0_u16; 5];
    let listed = names.split(',').filter(|name| !name.is_empty());
    for (slot, name) in out.iter_mut().zip(listed) {
        *slot = perks.get(name);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "number\tid\tslots\tdurability\tweight\ttier\tmin\tmax\tclass\ttwo\tperks\n\
        17893\tMediumHead\tEquippableHead\t750\t40\t5\t625\t650\tMedium\t0\tPerkID_A,PerkID_B\n\
        25729\tMusket\tEquippableTwoHand\t3000\t106\t5\t650\t700\t-\t1\t\n";

    fn perks() -> Perks {
        Perks::parse("number\tid\tname_es\tname_en\n1\tPerkID_A\tA\tA\n2\tPerkID_B\tB\tB\n")
    }

    #[test]
    fn perks_resolve_and_absence_is_tolerated() {
        let items = Items::parse(TABLE, &perks());
        assert_eq!(
            items.get("mediumhead").expect("head").perks,
            [1, 2, 0, 0, 0]
        );
        assert_eq!(items.get("musket").expect("musket").perks, [0; 5]);
    }

    #[test]
    fn the_shown_weight_tenths_column_is_read_and_absence_is_zero() {
        let with = "number\tid\tslots\tdurability\tweight\ttier\tmin\tmax\tclass\ttwo\tperks\tshown\tweapon_tag\ttakes_shield\n\
            17893\tMediumHead\tEquippableHead\t750\t40\t5\t625\t650\tMedium\t0\t\t47\tUnarmed\t0\n";
        let items = Items::parse(with, &perks());
        assert_eq!(items.get("mediumhead").expect("head").weight_tenths, 47);
        let items = Items::parse(TABLE, &perks());
        assert_eq!(items.get("mediumhead").expect("head").weight_tenths, 0);
    }

    #[test]
    fn an_older_table_without_the_perks_column_still_parses() {
        let old = "number\tid\tslots\tdurability\tweight\ttier\tmin\tmax\tclass\ttwo\n\
            17893\tMediumHead\tEquippableHead\t750\t40\t5\t625\t650\tMedium\t0\n";
        let items = Items::parse(old, &perks());
        assert_eq!(items.get("mediumhead").expect("head").perks, [0; 5]);
    }

    #[test]
    fn a_number_looks_up_the_same_definition_as_its_id() {
        let items = Items::parse(TABLE, &perks());
        assert_eq!(items.get_by_number(17893), items.get("mediumhead"));
        assert_eq!(items.get_by_number(999), None);
    }
}
