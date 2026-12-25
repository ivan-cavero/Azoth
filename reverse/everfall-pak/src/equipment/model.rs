//! Row shape, equipment categories, slot words and JSON helpers.
//!
//! The game's own words stay in `type`, `slots` and the raw `source`
//! object. Normalised categories are the fixed list the catalogue promises.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::datasheet::{Cell, Row};
use crate::pyjson::Json;

/// Icon DDS path in the PAK and its PNG file name inside `icons/`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct IconRef {
    /// Lowercase PAK entry path ending in `.dds`.
    pub(crate) dds_path: String,
    /// Original icon file name with a `.png` extension.
    pub(crate) file_name: String,
}

/// One catalogue row before the icon file name is assigned.
#[derive(Debug, Clone)]
pub(crate) struct Entry {
    /// Item id exactly as in `ItemID` (or `WeaponID` for runes alone).
    pub(crate) id: String,
    /// 1-based row over all item definition rows, or None without a number.
    pub(crate) number: Option<u64>,
    /// Whether the table's measured offset confirms this number.
    pub(crate) number_certain: bool,
    /// Spanish display name.
    pub(crate) name_es: Option<String>,
    /// English display name.
    pub(crate) name_en: Option<String>,
    /// Localisation key from the master table's `Name` column.
    pub(crate) name_key: Option<String>,
    /// Normalised category.
    pub(crate) category: &'static str,
    /// Master `ItemType` word.
    pub(crate) item_type: Option<String>,
    /// Slot words from `ItemClass` for the catalogue.
    pub(crate) slots: Vec<String>,
    /// Slot words for the server TSV: Equippable*, Bag, Ammo, Consumable.
    pub(crate) server_slots: Vec<String>,
    /// Master `Tier`.
    pub(crate) tier: Option<f64>,
    /// Master `ForceRarity` when non-zero.
    pub(crate) rarity: Option<f64>,
    /// Master `MinGearScore`.
    pub(crate) gear_score_min: Option<f64>,
    /// Master `MaxGearScore`.
    pub(crate) gear_score_max: Option<f64>,
    /// Master `GearScoreOverride` when non-zero.
    pub(crate) gear_score_fixed: Option<f64>,
    /// Master `Weight`.
    pub(crate) weight: Option<f64>,
    /// Shown weight in tenths: floor of the definition row's `WeightOverride`.
    pub(crate) shown_weight_tenths: Option<i32>,
    /// `MannequinTag` of its weapon row: which animations it plays.
    pub(crate) weapon_tag: Option<String>,
    /// `IsShieldCompatible` of its weapon row: a shield is held with it.
    pub(crate) takes_shield: bool,
    /// Master `Durability`.
    pub(crate) durability: Option<f64>,
    /// Light, Medium or Heavy when the data says it.
    pub(crate) weight_class: Option<String>,
    /// Master `ArmorAppearanceM`.
    pub(crate) male: Option<String>,
    /// Master `ArmorAppearanceF`.
    pub(crate) female: Option<String>,
    /// Master `WeaponAppearanceOverride`.
    pub(crate) weapon_appearance: Option<String>,
    /// Numeric id columns found in joined rows.
    pub(crate) numeric_ids: Vec<(String, Json)>,
    /// Stats reference and joined raw stats rows.
    pub(crate) stats: Json,
    /// Master `Perk1`..`Perk5` fixed perk ids that are real perks.
    pub(crate) perks: Vec<String>,
    /// Perk details beside `perks`: number, id and localised names.
    pub(crate) perk_details: Json,
    /// Source icon texture.
    pub(crate) icon: Option<IconRef>,
    /// Deprecated, test or not-obtainable markers.
    pub(crate) flags: Vec<String>,
    /// Source datasheet stem.
    pub(crate) table: String,
    /// Selected raw master columns and their values.
    pub(crate) source: Json,
}

impl Entry {
    /// Convert one row to the fixed JSON object layout.
    pub(crate) fn to_json(&self, icon_name: Option<&str>) -> Json {
        let gear_score = Json::object(vec![
            ("min", opt_number(self.gear_score_min)),
            ("max", opt_number(self.gear_score_max)),
            ("fixed", opt_number(self.gear_score_fixed)),
        ]);
        let appearance = Json::object(vec![
            ("male", opt_string(self.male.as_deref())),
            ("female", opt_string(self.female.as_deref())),
            ("weapon", opt_string(self.weapon_appearance.as_deref())),
        ]);
        let slots = self
            .slots
            .iter()
            .map(|slot| Json::Str(slot.clone()))
            .collect();
        let perks = self
            .perks
            .iter()
            .map(|perk| Json::Str(perk.clone()))
            .collect();
        let flags = self
            .flags
            .iter()
            .map(|flag| Json::Str(flag.clone()))
            .collect();
        Json::object(vec![
            ("id", Json::Str(self.id.clone())),
            ("number", self.number.map_or(Json::Null, Json::from)),
            ("number_certain", Json::Bool(self.number_certain)),
            ("name_es", opt_string(self.name_es.as_deref())),
            ("name_en", opt_string(self.name_en.as_deref())),
            ("name_key", opt_string(self.name_key.as_deref())),
            ("category", Json::Str(self.category.to_owned())),
            ("type", opt_string(self.item_type.as_deref())),
            ("slots", Json::Array(slots)),
            ("tier", opt_number(self.tier)),
            ("rarity", opt_number(self.rarity)),
            ("gear_score", gear_score),
            ("weight", opt_number(self.weight)),
            (
                "shown_weight",
                self.shown_weight_tenths
                    .map_or(Json::Null, |tenths| Json::Float(f64::from(tenths) / 10.0)),
            ),
            ("durability", opt_number(self.durability)),
            ("weight_class", opt_string(self.weight_class.as_deref())),
            ("appearance", appearance),
            ("numeric_ids", Json::Object(self.numeric_ids.clone())),
            ("stats", self.stats.clone()),
            ("perks", Json::Array(perks)),
            ("perk_details", self.perk_details.clone()),
            ("icon", opt_string(icon_name)),
            ("flags", Json::Array(flags)),
            ("table", Json::Str(self.table.clone())),
            ("source", self.source.clone()),
        ])
    }
}

/// Category and slot words derived from `ItemType` and `ItemClass`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CategoryInfo {
    /// One of the fixed category names.
    pub(crate) category: &'static str,
    /// Slot words from `ItemClass`, in the table's order.
    pub(crate) slots: Vec<String>,
}

/// String value of a cell, treating an empty string as absent.
pub(crate) fn str_cell(row: &Row, column: &str) -> Option<String> {
    match row.get(column) {
        Some(Cell::Str(value)) if !value.is_empty() => Some(value.clone()),
        _ => None,
    }
}

/// Numeric value of a cell, accepting a numeric string if that is how the table stores it.
pub(crate) fn number_cell(row: &Row, column: &str) -> Option<f64> {
    match row.get(column) {
        Some(Cell::Float(value)) if value.is_finite() => Some(*value),
        Some(Cell::Str(value)) => value
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|number| number.is_finite()),
        _ => None,
    }
}

/// Shown weight in tenths: floor of `WeightOverride`, never rounded.
pub(crate) fn shown_weight_tenths(weight_override: f64) -> i32 {
    weight_override.floor() as i32
}

/// Look up `ItemStatsRef` case-insensitively in armour then weapon definitions.
pub(crate) fn shown_weight_from_tables(
    armor: &crate::equipment::tables::RowTable,
    weapons: &crate::equipment::tables::RowTable,
    stats_ref: Option<&str>,
) -> Option<i32> {
    let key = stats_ref?;
    let row = armor
        .get_ignore_case(key)
        .or_else(|| weapons.get_ignore_case(key))?;
    number_cell(row, "WeightOverride").map(shown_weight_tenths)
}

/// Convert one typed cell to JSON.
pub(crate) fn cell_json(cell: &Cell) -> Json {
    match cell {
        Cell::Str(value) => Json::Str(value.clone()),
        Cell::Float(value) => Json::Float(*value),
        Cell::Bool(value) => Json::Bool(*value),
    }
}

/// Collect selected raw columns that hold a value, keeping table column names.
pub(crate) fn collect_columns(row: &Row, columns: &[&str]) -> Json {
    let mut entries = Vec::new();
    for &column in columns {
        let Some(cell) = row.get(column) else {
            continue;
        };
        match cell {
            Cell::Str(value) if value.is_empty() => {}
            _ => entries.push((column.to_owned(), cell_json(cell))),
        }
    }
    Json::Object(entries)
}

/// Collect every non-empty cell of a row in column order.
pub(crate) fn nonempty_row(row: &Row) -> Json {
    let entries = row
        .cells()
        .iter()
        .filter_map(|(name, cell)| match cell {
            Cell::Str(value) if value.is_empty() => None,
            _ => Some((name.clone(), cell_json(cell))),
        })
        .collect();
    Json::Object(entries)
}

fn opt_string(value: Option<&str>) -> Json {
    value.map_or(Json::Null, |text| Json::Str(text.to_owned()))
}

fn opt_number(value: Option<f64>) -> Json {
    value.map_or(Json::Null, Json::Float)
}

fn slot_token(token: &str) -> bool {
    token.starts_with("Equippable")
        || matches!(token, "Bag" | "Ammo" | "HeartGem" | "Throwable_Object")
}

fn has_token(tokens: &[&str], wanted: &str) -> bool {
    tokens.contains(&wanted)
}

/// Whether a runes definition row matched this item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunePresence {
    /// The runes table has a row for this item.
    Present,
    /// No runes definition row matches.
    Absent,
}

/// Derive the fixed category and slot words from the master item's columns.
pub(crate) fn categorize(
    item_type: Option<&str>,
    item_class: &str,
    rune: RunePresence,
) -> Option<CategoryInfo> {
    let tokens: Vec<&str> = item_class.split('+').collect();
    let has = |wanted: &str| has_token(&tokens, wanted);
    let armor_slot = [
        "EquippableHead",
        "EquippableChest",
        "EquippableHands",
        "EquippableLegs",
        "EquippableFeet",
    ]
    .iter()
    .any(|slot| has(slot));
    let jewelry = ["EquippableAmulet", "EquippableRing", "EquippableToken"]
        .iter()
        .any(|slot| has(slot));
    let category = if has("EquippableTool") {
        "tool"
    } else if has("EquippableMount") {
        "mount"
    } else if has("EquippableOffHand") && has("Shield") {
        "shield"
    } else if armor_slot {
        "armor"
    } else if jewelry {
        "jewelry"
    } else if has("Bag") {
        "bag"
    } else if rune == RunePresence::Present || has("HeartGem") {
        "rune"
    } else if item_type == Some("Ammo") || has("Ammo") {
        "ammo"
    } else if item_type == Some("Consumable") || has("Consumable") {
        "consumable"
    } else if item_type == Some("ThrowableItem") || has("Throwable_Object") {
        "other"
    } else if item_type == Some("Weapon")
        || has("Weapon")
        || has("EquippableMainHand")
        || has("EquippableTwoHand")
        || has("EquippableOffHand")
        || has("EquippableMouth")
    {
        "weapon"
    } else if has("Equippable") {
        "other"
    } else {
        return None;
    };
    let mut slots: Vec<String> = Vec::new();
    for token in tokens {
        if slot_token(token) && !slots.iter().any(|slot| slot == token) {
            slots.push(token.to_owned());
        }
    }
    Some(CategoryInfo { category, slots })
}

/// Slot words kept for the server TSV: Equippable*, Bag, Ammo and Consumable.
pub(crate) fn server_slots(item_class: &str) -> Vec<String> {
    let mut slots: Vec<String> = Vec::new();
    for token in item_class.split('+') {
        let keep =
            token.starts_with("Equippable") || matches!(token, "Bag" | "Ammo" | "Consumable");
        if keep && !slots.iter().any(|slot| slot == token) {
            slots.push(token.to_owned());
        }
    }
    slots
}

/// Armour weight class from the master `ItemClass` token, else the armour row.
pub(crate) fn weight_class(item_class: &str, armor_weight: Option<&str>) -> Option<String> {
    let tokens: Vec<&str> = item_class.split('+').collect();
    for wanted in ["Light", "Medium", "Heavy"] {
        if tokens.contains(&wanted) {
            return Some(wanted.to_owned());
        }
    }
    armor_weight
        .filter(|weight| !weight.is_empty())
        .map(str::to_owned)
}

/// Markers that the table name or its own columns say the row is not normal.
pub(crate) fn flags(table_stem: &str, row: &Row) -> Vec<String> {
    let mut out = Vec::new();
    let table = table_stem.to_lowercase();
    let id = str_cell(row, "ItemID").unwrap_or_default().to_lowercase();
    let name = str_cell(row, "Name").unwrap_or_default().to_lowercase();
    let notes = str_cell(row, "Notes").unwrap_or_default();
    let notes_lower = notes.to_lowercase();
    let retired = str_cell(row, "RetiredInReleaseVersion").unwrap_or_default();
    let obtainable = str_cell(row, "ObtainableReleaseVersion").unwrap_or_default();
    if table.contains("depricated") || table.contains("deprecated") || !retired.is_empty() {
        out.push("deprecated".to_owned());
    }
    if table.contains("playtest")
        || id.contains("debug")
        || name.contains("debug")
        || notes_lower.contains("debug")
        || id.contains("_test")
        || name.contains("_test")
    {
        out.push("test".to_owned());
    }
    if notes_lower.contains("no item source")
        || notes_lower.contains("not obtainable")
        || notes_lower.contains("unobtainable")
        || notes_lower.contains("not implemented")
        || obtainable.to_lowercase().contains("never")
    {
        out.push("not_obtainable".to_owned());
    }
    out
}

/// Current UTC time as `YYYY-MM-DDTHH:MM:SSZ`.
pub(crate) fn utc_now() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs());
    let days = (seconds / 86_400).cast_signed();
    let day_seconds = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    let hour = day_seconds / 3_600;
    let minute = (day_seconds % 3_600) / 60;
    let second = day_seconds % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    (year, m as u32, d as u32)
}

/// Raw master columns kept in every row's `source` object.
pub(crate) const MASTER_SOURCE_COLUMNS: &[&str] = &[
    "ItemID",
    "EquipmentSetId",
    "Name",
    "ItemType",
    "ItemTypeDisplayName",
    "Description",
    "ItemClass",
    "TradingCategory",
    "TradingFamily",
    "TradingGroup",
    "BindOnPickup",
    "BindOnEquip",
    "GearScoreOverride",
    "MinGearScore",
    "MaxGearScore",
    "Tier",
    "ItemStatsRef",
    "CanHavePerks",
    "CanReplaceGem",
    "PerkSlot1",
    "PerkSlot2",
    "PerkSlot3",
    "PerkSlot4",
    "PerkSlot5",
    "Perk1",
    "Perk2",
    "Perk3",
    "Perk4",
    "Perk5",
    "ForceRarity",
    "RequiredLevel",
    "UseTypeAffix",
    "UseMaterialAffix",
    "UseMagicAffix",
    "UiItemClass",
    "ArmorAppearanceM",
    "ArmorAppearanceF",
    "WeaponAppearanceOverride",
    "WeaponAccessory",
    "MaxStackSize",
    "Nonremovable",
    "IsMissionItem",
    "IsUniqueItem",
    "IsRequiredItem",
    "Durability",
    "DurabilityDmgOnDeath",
    "DestroyOnBreak",
    "Weight",
    "MannequinTag",
    "SoundTableID",
    "Notes",
    "ObtainableReleaseVersion",
    "RetiredInReleaseVersion",
    "MountItemAppearance",
    "RequiredExpansionId",
    "NotDroppable",
    "ScheduleId",
    "FFAConvertedItemId",
    "RequiredWorldTags",
    "GrantMasteries",
];

/// Raw weapon/runes definition columns kept in `stats`.
pub(crate) const WEAPON_STATS_COLUMNS: &[&str] = &[
    "WeaponID",
    "BaseWeaponID",
    "PrimaryUse",
    "EquipType",
    "WeaponMasteryCategoryId",
    "TierNumber",
    "BaseDamage",
    "CritChance",
    "CritDamageMultiplier",
    "BaseStaggerDamage",
    "CritStaggerDamageMultiplier",
    "DamageStatMultiplier",
    "DamageTableRow",
    "Primary Hand",
    "EquipmentCategories",
    "RequiredStrength",
    "RequiredDexterity",
    "RequiredIntelligence",
    "RequiredFocus",
    "ScalingStrength",
    "ScalingDexterity",
    "ScalingIntelligence",
    "ScalingFocus",
    "WeightOverride",
    "AmmoType",
    "MaxLoadedAmmo",
    "GatheringTypes",
    "GatheringMultiplier",
    "GatheringEfficiency",
    "EquipAbility",
    "Appearance",
    "FemaleAppearance",
    "MannequinTag",
    "OffHandMannequinTag",
    "WeaponEffectId",
    "BlockStaminaDamage",
    "CanBlockRanged",
    "IsShieldCompatible",
    "MaxStackSize",
];

/// Raw armour definition columns kept in `stats`.
pub(crate) const ARMOR_STATS_COLUMNS: &[&str] = &[
    "WeaponID",
    "Grit",
    "PhysicalArmorSetScaleFactor",
    "ElementalArmorSetScaleFactor",
    "ArmorRatingScaleFactor",
    "WeightOverride",
    "Encumbrance",
    "EncumbrancePerGS",
    "TrinketBonus",
    "ScaleHealthPerGS",
    "ScaleDamagePerGS",
    "ScaleCDRPerGS",
    "WeightClass",
    "EquipLoad",
    "MaxHealthMod",
    "HealthRate",
    "MaxStaminaMod",
    "StaminaRate",
    "MaxManaMod",
    "ManaRate",
    "MaxFoodMod",
    "FoodBurn",
    "MaxDrinkMod",
    "DrinkBurn",
    "DEFStandard",
    "DEFSiege",
    "DEFStrike",
    "DEFSlash",
    "DEFThrust",
    "DEFMagic",
    "DEFFire",
    "DEFLightning",
    "DEFCorruption",
    "ABSStandard",
    "ABSSiege",
    "ABSStrike",
    "ABSSlash",
    "ABSThrust",
    "ABSMagic",
    "ABSFire",
    "ABSLightning",
    "ABSCorruption",
    "RESPoison",
    "RESDisease",
    "RESBleed",
    "RESFrostbite",
    "RESCurse",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn row(cells: &[(&str, Cell)]) -> Row {
        Row::from_cells(
            cells
                .iter()
                .map(|(name, cell)| ((*name).to_owned(), cell.clone()))
                .collect(),
        )
    }

    #[test]
    fn categories_cover_every_equipment_family() {
        let cases = [
            (
                "Weapon",
                "Weapon+EquippableMainHand+Hatchet+Melee",
                false,
                "weapon",
            ),
            (
                "Weapon",
                "Weapon+EquippableOffHand+Shield+RoundShield",
                false,
                "shield",
            ),
            ("Armor", "EquippableChest+Armor+Light", false, "armor"),
            ("Armor", "EquippableRing+Jewelry", false, "jewelry"),
            ("Armor", "Bag", false, "bag"),
            ("Weapon", "EquippableTool+Axe+LoggingAxe", false, "tool"),
            ("Weapon", "EquippableMount+MountAttachment", false, "mount"),
            ("Ammo", "Ammo", false, "ammo"),
            ("Consumable", "Consumable+Potion", false, "consumable"),
            ("Weapon", "HeartGem", false, "rune"),
            ("ThrowableItem", "Throwable_Object", false, "other"),
            ("Resource", "Resource", false, ""),
        ];
        for (item_type, class, is_rune, want) in cases {
            let rune = if is_rune {
                RunePresence::Present
            } else {
                RunePresence::Absent
            };
            let got = categorize(Some(item_type), class, rune);
            let got_category = got.as_ref().map_or("", |info| info.category);
            assert_eq!(got_category, want, "class {class}");
        }
    }

    #[test]
    fn slots_keep_the_tables_own_words_and_order() {
        let info = categorize(
            Some("Weapon"),
            "Weapon+EquippableOffHand+Shield+RoundShield",
            RunePresence::Absent,
        )
        .expect("shield category");
        assert_eq!(info.slots, ["EquippableOffHand"]);
        let info = categorize(
            Some("Armor"),
            "EquippableToken+Jewelry",
            RunePresence::Absent,
        )
        .expect("jewelry category");
        assert_eq!(info.slots, ["EquippableToken"]);
    }

    #[test]
    fn weight_class_reads_class_then_armour_row() {
        assert_eq!(
            weight_class("EquippableChest+Armor+Light", Some("Heavy")),
            Some("Light".to_owned())
        );
        assert_eq!(
            weight_class("EquippableChest", Some("Medium")),
            Some("Medium".to_owned())
        );
        assert_eq!(weight_class("EquippableChest", None), None);
    }

    #[test]
    fn row_to_json_has_every_fixed_key_and_nulls_for_unknowns() {
        let entry = Entry {
            id: "TestHatchet".to_owned(),
            number: Some(42),
            number_certain: true,
            name_es: None,
            name_en: Some("Test Hatchet".to_owned()),
            name_key: Some("@TestHatchet_Name".to_owned()),
            category: "weapon",
            item_type: Some("Weapon".to_owned()),
            slots: vec!["EquippableMainHand".to_owned()],
            server_slots: vec!["EquippableMainHand".to_owned()],
            tier: Some(1.0),
            rarity: None,
            gear_score_min: Some(100.0),
            gear_score_max: Some(200.0),
            gear_score_fixed: None,
            weight: Some(3.0),
            shown_weight_tenths: Some(47),
            weapon_tag: None,
            takes_shield: false,
            durability: Some(500.0),
            weight_class: None,
            male: None,
            female: None,
            weapon_appearance: Some("TestHatchetApp".to_owned()),
            numeric_ids: Vec::new(),
            stats: Json::object(vec![("item_stats_ref", Json::Str("HatchetT1".to_owned()))]),
            perks: vec!["PerkID_Test".to_owned()],
            perk_details: Json::Array(Vec::new()),
            icon: None,
            flags: vec!["test".to_owned()],
            table: "javelindata_itemdefinitions_master_playtest".to_owned(),
            source: collect_columns(
                &row(&[
                    ("ItemID", Cell::Str("TestHatchet".to_owned())),
                    ("ItemType", Cell::Str("Weapon".to_owned())),
                    ("Tier", Cell::Float(1.0)),
                ]),
                MASTER_SOURCE_COLUMNS,
            ),
        };
        let json = entry.to_json(Some("TestHatchet.png"));
        let text = crate::pyjson::dumps_compact(&json, false);
        for key in [
            "\"id\": \"TestHatchet\"",
            "\"number\": 42",
            "\"number_certain\": true",
            "\"name_es\": null",
            "\"rarity\": null",
            "\"weight_class\": null",
            "\"shown_weight\": 4.7",
            "\"icon\": \"TestHatchet.png\"",
            "\"fixed\": null",
            "\"male\": null",
            "\"slots\": [\"EquippableMainHand\"]",
            "\"perk_details\": []",
        ] {
            assert!(text.contains(key), "missing {key} in {text}");
        }
    }

    #[test]
    fn flags_read_table_name_and_source_columns() {
        let test_row = row(&[
            ("ItemID", Cell::Str("DebugSword".to_owned())),
            ("Name", Cell::Str("@DebugSword_Name".to_owned())),
            ("RetiredInReleaseVersion", Cell::Str("Season 1".to_owned())),
            ("Notes", Cell::Str("No item source at rev #1".to_owned())),
        ]);
        let got = flags(
            "javelindata_itemdefinitions_master_named_depricated",
            &test_row,
        );
        assert!(got.contains(&"deprecated".to_owned()));
        assert!(got.contains(&"test".to_owned()));
        assert!(got.contains(&"not_obtainable".to_owned()));
        let normal = row(&[("ItemID", Cell::Str("SwordT1".to_owned()))]);
        assert!(flags("javelindata_itemdefinitions_master_common", &normal).is_empty());
    }

    #[test]
    fn server_slots_keep_equippable_and_the_three_extra_words() {
        assert_eq!(
            server_slots("Weapon+EquippableTwoHand+Musket+Ranged"),
            ["EquippableTwoHand"]
        );
        assert_eq!(server_slots("Consumable+Potion"), ["Consumable"]);
        assert_eq!(
            server_slots("Weapon+EquippableTool+Axe+AzothStaff"),
            ["EquippableTool"]
        );
        assert_eq!(server_slots("HeartGem"), Vec::<String>::new());
    }

    #[test]
    fn shown_weight_cuts_tenths_without_rounding() {
        for (value, want) in [
            (47.381_061_553_955_1, 47),
            (110.555_809_020_996, 110),
            (63.174_747_467_041, 63),
            (27.225_000_381_469_7, 27),
            (0.0, 0),
            (4.999, 4),
        ] {
            assert_eq!(shown_weight_tenths(value), want, "value {value}");
        }
    }

    #[test]
    fn shown_weight_lookup_ignores_case_and_misses_cleanly() {
        let row = |id: &str, weight: Option<f64>| {
            let mut cells = vec![("WeaponID".to_owned(), Cell::Str(id.to_owned()))];
            if let Some(value) = weight {
                cells.push(("WeightOverride".to_owned(), Cell::Float(value)));
            }
            Row::from_cells(cells)
        };
        let armor = crate::equipment::tables::RowTable::from_rows(
            vec![
                row("HeavyHead_Balanced", Some(47.381_061_553_955_1)),
                row("Blank_Weight", None),
            ],
            "WeaponID",
        );
        let weapons = crate::equipment::tables::RowTable::from_rows(
            vec![row("2hGreatSwordT5", Some(85.0))],
            "WeaponID",
        );
        assert_eq!(
            shown_weight_from_tables(&armor, &weapons, Some("heavyhead_balanced")),
            Some(47)
        );
        assert_eq!(
            shown_weight_from_tables(&armor, &weapons, Some("2HGREATSWORDT5")),
            Some(85)
        );
        assert_eq!(
            shown_weight_from_tables(&armor, &weapons, Some("NoSuchRow")),
            None
        );
        assert_eq!(shown_weight_from_tables(&armor, &weapons, None), None);
        assert_eq!(
            shown_weight_from_tables(&armor, &weapons, Some("blank_weight")),
            None
        );
    }

    #[test]
    fn cell_helpers_accept_numbers_and_ignore_empty_strings() {
        let r = row(&[
            ("Weight", Cell::Float(12.5)),
            ("MinGearScore", Cell::Str("100".to_owned())),
            ("Name", Cell::Str(String::new())),
        ]);
        assert_eq!(str_cell(&r, "Name"), None);
        assert_eq!(number_cell(&r, "Weight"), Some(12.5));
        assert_eq!(number_cell(&r, "MinGearScore"), Some(100.0));
        assert_eq!(number_cell(&r, "Missing"), None);
    }
}
