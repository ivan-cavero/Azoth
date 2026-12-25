//! Join the game tables into catalogue rows and write the JSONL and summary.

use std::collections::{BTreeMap, HashSet};
use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::datasheet::Cell;
use crate::error::{Error, Result};
use crate::pyjson::{self, Json};

use super::icons::{self, IconReport};
use super::model::{
    self, ARMOR_STATS_COLUMNS, Entry, IconRef, MASTER_SOURCE_COLUMNS, WEAPON_STATS_COLUMNS,
    collect_columns, flags, nonempty_row, number_cell, server_slots, str_cell, utc_now,
    weight_class,
};
use super::numbering::{self, ClientNumbers, Numbering};
use super::perks::{self, Perks};
use super::tables::{RowTable, Scan, is_master_table};

/// Tables joined with the master item rows.
#[derive(Debug)]
struct Joined {
    /// Weapon definitions keyed by `WeaponID`.
    weapons: RowTable,
    /// Armour definitions keyed by `WeaponID`.
    armor: RowTable,
    /// Consumable definitions keyed by `ConsumableID`.
    consumables: RowTable,
    /// Ammo definitions keyed by `AmmoID`.
    ammo: RowTable,
    /// Rune definitions keyed by `WeaponID`.
    runes: RowTable,
    /// Armour appearances keyed by `ItemID`.
    armor_appearances: RowTable,
    /// Weapon and instrument appearances keyed by `WeaponAppearanceID`.
    weapon_appearances: RowTable,
    /// English localisation keys.
    loc_english: std::collections::HashMap<String, String>,
    /// Spanish localisation keys.
    loc_spanish: std::collections::HashMap<String, String>,
    /// Raw encumbrance/equip-load rows.
    equip_load: Json,
}

/// Counters for one join, with the ids that did not join.
#[derive(Debug, Default)]
struct JoinStat {
    /// Rows with a non-empty join key.
    attempted: u64,
    /// Rows whose key matched a target row.
    joined: u64,
    /// Rows in the join's categories whose key is empty.
    blank_key: u64,
    /// Ids of rows with a key that did not match.
    missing_ids: Vec<String>,
}

/// Whether a join looked up a row and found it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JoinOutcome {
    /// The target table has a matching row.
    Found,
    /// The target table has no matching row.
    Missing,
}

impl JoinStat {
    fn record(&mut self, id: &str, key: Option<&str>, outcome: JoinOutcome) {
        let Some(_) = key else {
            self.blank_key += 1;
            return;
        };
        self.attempted += 1;
        if outcome == JoinOutcome::Found {
            self.joined += 1;
        } else {
            self.missing_ids.push(id.to_owned());
        }
    }

    fn to_json(&self, rule: &str) -> Json {
        let mut missing = self.missing_ids.clone();
        missing.sort();
        Json::object(vec![
            ("rule", Json::Str(rule.to_owned())),
            ("attempted", Json::from(self.attempted)),
            ("joined", Json::from(self.joined)),
            ("blank_key", Json::from(self.blank_key)),
            ("missing", Json::from(missing.len() as u64)),
            (
                "missing_ids",
                Json::Array(missing.into_iter().map(Json::Str).collect()),
            ),
        ])
    }
}

/// All join counters collected while building rows.
#[derive(Debug, Default)]
struct Joins {
    weapon_definition: JoinStat,
    armor_definition: JoinStat,
    rune_definition: JoinStat,
    consumable_definition: JoinStat,
    ammo_definition: JoinStat,
    armor_appearance_male: JoinStat,
    armor_appearance_female: JoinStat,
    weapon_appearance: JoinStat,
}

impl Joins {
    fn to_json(&self) -> Json {
        Json::object(vec![
            (
                "weapon_definition",
                self.weapon_definition
                    .to_json("ItemStatsRef = weapons.WeaponID"),
            ),
            (
                "armor_definition",
                self.armor_definition
                    .to_json("ItemStatsRef = armor.WeaponID"),
            ),
            (
                "rune_definition",
                self.rune_definition
                    .to_json("ItemID or ItemStatsRef = runes.WeaponID"),
            ),
            (
                "consumable_definition",
                self.consumable_definition
                    .to_json("ItemID = consumables.ConsumableID"),
            ),
            (
                "ammo_definition",
                self.ammo_definition.to_json("ItemID = ammo.AmmoID"),
            ),
            (
                "armor_appearance_male",
                self.armor_appearance_male
                    .to_json("ArmorAppearanceM = itemappearancedefinitions.ItemID"),
            ),
            (
                "armor_appearance_female",
                self.armor_appearance_female
                    .to_json("ArmorAppearanceF = itemappearancedefinitions.ItemID"),
            ),
            (
                "weapon_appearance",
                self.weapon_appearance
                    .to_json("WeaponAppearanceOverride = weaponappearances.WeaponAppearanceID"),
            ),
        ])
    }
}

/// Output paths for one build.
#[derive(Debug, Clone, Copy)]
pub(crate) struct OutputFiles<'a> {
    /// JSONL catalogue path.
    pub(crate) jsonl: &'a Path,
    /// Server item TSV path.
    pub(crate) tsv: &'a Path,
    /// Server perk TSV path.
    pub(crate) perks_tsv: &'a Path,
    /// Summary JSON path.
    pub(crate) summary: &'a Path,
    /// Icon output folder.
    pub(crate) icons_dir: &'a Path,
    /// Optional client-numbers JSON path.
    pub(crate) client_numbers: &'a Path,
}

/// Result returned to the command line after a build.
#[derive(Debug, Clone)]
pub(crate) struct BuildReport {
    /// Total catalogue rows.
    pub(crate) rows: usize,
    /// Totals by category.
    pub(crate) categories: BTreeMap<String, u64>,
    /// Totals by slot word.
    pub(crate) slots: BTreeMap<String, u64>,
    /// Icon extraction report.
    pub(crate) icons: IconReport,
    /// Path of the written JSONL file.
    pub(crate) jsonl: std::path::PathBuf,
    /// Path of the written server TSV file.
    pub(crate) tsv: std::path::PathBuf,
    /// Path of the written server perks TSV file.
    pub(crate) perks_tsv: std::path::PathBuf,
    /// Path of the written summary.
    pub(crate) summary: std::path::PathBuf,
    /// Item-number warnings (empty when measured offsets matched).
    pub(crate) warnings: Vec<String>,
}

fn read_keyed(scan: &Scan, base: &str, key: &str) -> Result<RowTable> {
    let file = scan.required_table(base)?;
    let datasheet = scan.read_table(file)?;
    Ok(RowTable::from_datasheet(datasheet, key))
}

fn merge_tables(scan: &Scan, bases: &[&str], key: &str) -> Result<RowTable> {
    let mut rows = Vec::new();
    for base in bases {
        if let Some(file) = scan.table(base) {
            rows.extend(scan.read_table(file)?.rows);
        }
    }
    if rows.is_empty() {
        return Err(Error::not_found(format!(
            "none of the datasheets were found: {}",
            bases.join(", ")
        )));
    }
    Ok(RowTable::from_rows(rows, key))
}

fn load(scan: &Scan) -> Result<Joined> {
    let weapons = merge_tables(
        scan,
        &[
            "javelindata_itemdefinitions_weapons.datasheet",
            "javelindata_itemdefinitions_weapons_isleofnight.datasheet",
        ],
        "WeaponID",
    )?;
    let armor = read_keyed(
        scan,
        "javelindata_itemdefinitions_armor.datasheet",
        "WeaponID",
    )?;
    let consumables = read_keyed(
        scan,
        "javelindata_itemdefinitions_consumables.datasheet",
        "ConsumableID",
    )?;
    let ammo = merge_tables(
        scan,
        &[
            "javelindata_itemdefinitions_ammo.datasheet",
            "javelindata_itemdefinitions_ammo_isleofnight.datasheet",
        ],
        "AmmoID",
    )?;
    let runes = read_keyed(
        scan,
        "javelindata_itemdefinitions_runes.datasheet",
        "WeaponID",
    )?;
    let armor_appearances = read_keyed(
        scan,
        "javelindata_itemappearancedefinitions.datasheet",
        "ItemID",
    )?;
    let weapon_appearances = merge_tables(
        scan,
        &[
            "javelindata_itemdefinitions_weaponappearances.datasheet",
            "javelindata_itemdefinitions_instrumentsappearances.datasheet",
        ],
        "WeaponAppearanceID",
    )?;
    let loc_english = scan.read_locs(&scan.loc_english)?;
    let loc_spanish = scan.read_locs(&scan.loc_spanish)?;
    let equip_load = match scan.table("javelindata_encumbrancelimits.datasheet") {
        Some(file) => {
            let datasheet = scan.read_table(file)?;
            Json::Array(datasheet.rows.iter().map(nonempty_row).collect())
        }
        None => Json::Array(Vec::new()),
    };
    Ok(Joined {
        weapons,
        armor,
        consumables,
        ammo,
        runes,
        armor_appearances,
        weapon_appearances,
        loc_english,
        loc_spanish,
        equip_load,
    })
}

fn icon_from_candidates(candidates: &[Option<&str>]) -> Option<IconRef> {
    for candidate in candidates {
        if let Some(raw) = candidate
            && let Some(icon) = icons::icon_ref(raw)
        {
            return Some(icon);
        }
    }
    None
}

fn names_for(
    row: &crate::datasheet::Row,
    joined: &Joined,
) -> (Option<String>, Option<String>, Option<String>) {
    let Some(raw_key) = str_cell(row, "Name") else {
        return (None, None, None);
    };
    let key = raw_key.trim_start_matches('@').to_owned();
    let lookup = key.to_lowercase();
    let english = joined.loc_english.get(&lookup).cloned();
    let spanish = joined.loc_spanish.get(&lookup).cloned();
    (Some(key), english, spanish)
}

fn perks_for(row: &crate::datasheet::Row, perks: &Perks) -> Vec<String> {
    ["Perk1", "Perk2", "Perk3", "Perk4", "Perk5"]
        .iter()
        .filter_map(|column| str_cell(row, column))
        .filter_map(|perk| {
            perks
                .by_id
                .get(&perk.to_lowercase())
                .map(|entry| entry.id.clone())
        })
        .collect()
}

fn perk_details_for(ids: &[String], perks: &Perks) -> Json {
    Json::Array(
        ids.iter()
            .filter_map(|id| perks.by_id.get(&id.to_lowercase()))
            .map(perks::PerkEntry::to_detail_json)
            .collect(),
    )
}

fn stats_json(
    stats_ref: Option<&str>,
    weapon: Option<&Json>,
    armor: Option<&Json>,
    consumable: Option<&Json>,
    ammo: Option<&Json>,
    rune: Option<&Json>,
) -> Json {
    let null_or = |value: Option<&Json>| value.cloned().unwrap_or(Json::Null);
    Json::object(vec![
        (
            "item_stats_ref",
            stats_ref.map_or(Json::Null, |value| Json::Str(value.to_owned())),
        ),
        ("weapon", null_or(weapon)),
        ("armor", null_or(armor)),
        ("consumable", null_or(consumable)),
        ("ammo", null_or(ammo)),
        ("rune", null_or(rune)),
    ])
}

struct RowContext<'a> {
    joined: &'a Joined,
    perks: &'a Perks,
    joins: &'a mut Joins,
    table: &'a str,
    item_type: Option<String>,
    item_class: String,
    stats_ref: Option<String>,
}

fn choose_icon(
    row: &crate::datasheet::Row,
    armor_m: Option<&crate::datasheet::Row>,
    armor_f: Option<&crate::datasheet::Row>,
    weapon_app: Option<&crate::datasheet::Row>,
) -> Option<IconRef> {
    let appearance_rows = [armor_m, armor_f, weapon_app];
    let mut candidates = vec![str_cell(row, "IconPath"), str_cell(row, "HiResIconPath")];
    for appearance in appearance_rows.into_iter().flatten() {
        candidates.push(str_cell(appearance, "IconPath"));
        candidates.push(str_cell(appearance, "HiResIconPath"));
    }
    let refs: Vec<Option<&str>> = candidates.iter().map(Option::as_deref).collect();
    icon_from_candidates(&refs)
}

#[expect(
    clippy::too_many_lines,
    reason = "one row builder reads every fixed column and joined stat"
)]
fn build_master_entry(
    id: &str,
    number: Option<(u64, bool)>,
    row: &crate::datasheet::Row,
    mut ctx: RowContext<'_>,
) -> Option<Entry> {
    let rune_def = ctx.joined.runes.get(id).or_else(|| {
        ctx.stats_ref
            .as_deref()
            .and_then(|key| ctx.joined.runes.get(key))
    });
    let rune = if rune_def.is_some() {
        model::RunePresence::Present
    } else {
        model::RunePresence::Absent
    };
    let info = model::categorize(ctx.item_type.as_deref(), &ctx.item_class, rune)?;
    let category = info.category;
    let weapon_def = ctx
        .stats_ref
        .as_deref()
        .and_then(|key| ctx.joined.weapons.get(key));
    let armor_def = ctx
        .stats_ref
        .as_deref()
        .and_then(|key| ctx.joined.armor.get(key));
    let consumable_def = (category == "consumable")
        .then(|| ctx.joined.consumables.get(id))
        .flatten();
    let ammo_def = (category == "ammo")
        .then(|| ctx.joined.ammo.get(id))
        .flatten();
    let hits = JoinHits {
        rune: outcome(rune_def.as_ref()),
        weapon: outcome(weapon_def.as_ref()),
        armor: outcome(armor_def.as_ref()),
        consumable: outcome(consumable_def.as_ref()),
        ammo: outcome(ammo_def.as_ref()),
    };
    record_joins(id, category, &mut ctx, hits);
    let male = str_cell(row, "ArmorAppearanceM");
    let female = str_cell(row, "ArmorAppearanceF");
    let weapon_appearance = str_cell(row, "WeaponAppearanceOverride");
    let armor_m = male
        .as_deref()
        .and_then(|key| ctx.joined.armor_appearances.get(key));
    let armor_f = female
        .as_deref()
        .and_then(|key| ctx.joined.armor_appearances.get(key));
    let weapon_app = weapon_appearance
        .as_deref()
        .and_then(|key| ctx.joined.weapon_appearances.get(key));
    record_appearance_joins(
        id,
        category,
        male.as_deref(),
        female.as_deref(),
        weapon_appearance.as_deref(),
        &mut ctx,
    );
    let (name_key, english, spanish) = names_for(row, ctx.joined);
    let icon = choose_icon(row, armor_m, armor_f, weapon_app);
    let weapon_stats = weapon_def.map(|r| collect_columns(r, WEAPON_STATS_COLUMNS));
    let armor_stats = armor_def.map(|r| collect_columns(r, ARMOR_STATS_COLUMNS));
    let consumable_stats = consumable_def.map(nonempty_row);
    let ammo_stats = ammo_def.map(nonempty_row);
    let rune_stats = rune_def.map(|r| collect_columns(r, WEAPON_STATS_COLUMNS));
    let stats = stats_json(
        ctx.stats_ref.as_deref(),
        weapon_stats.as_ref(),
        armor_stats.as_ref(),
        consumable_stats.as_ref(),
        ammo_stats.as_ref(),
        rune_stats.as_ref(),
    );
    let armor_weight = armor_def.and_then(|r| str_cell(r, "WeightClass"));
    let wc = (category == "armor")
        .then(|| weight_class(&ctx.item_class, armor_weight.as_deref()))
        .flatten();
    let tsv_slots = server_slots(&ctx.item_class);
    let fixed_perks = perks_for(row, ctx.perks);
    let perk_details = perk_details_for(&fixed_perks, ctx.perks);
    let shown_weight_tenths = model::shown_weight_from_tables(
        &ctx.joined.armor,
        &ctx.joined.weapons,
        ctx.stats_ref.as_deref(),
    );
    let weapon_row = ctx
        .stats_ref
        .as_deref()
        .and_then(|key| ctx.joined.weapons.get_ignore_case(key));
    Some(Entry {
        id: id.to_owned(),
        number: number.map(|(value, _)| value),
        number_certain: number.is_some_and(|(_, certain)| certain),
        name_es: spanish,
        name_en: english,
        name_key,
        category,
        item_type: ctx.item_type,
        slots: info.slots,
        server_slots: tsv_slots,
        tier: number_cell(row, "Tier"),
        rarity: number_cell(row, "ForceRarity").filter(|value| *value != 0.0),
        gear_score_min: number_cell(row, "MinGearScore"),
        gear_score_max: number_cell(row, "MaxGearScore"),
        gear_score_fixed: number_cell(row, "GearScoreOverride").filter(|value| *value != 0.0),
        weight: number_cell(row, "Weight"),
        shown_weight_tenths,
        weapon_tag: weapon_row.and_then(|row| str_cell(row, "MannequinTag")),
        takes_shield: weapon_row
            .is_some_and(|row| row.get("IsShieldCompatible") == Some(&Cell::Bool(true))),
        durability: number_cell(row, "Durability"),
        weight_class: wc,
        male,
        female,
        weapon_appearance,
        numeric_ids: Vec::new(),
        stats,
        perks: fixed_perks,
        perk_details,
        icon,
        flags: flags(ctx.table, row),
        table: ctx.table.to_owned(),
        source: collect_columns(row, MASTER_SOURCE_COLUMNS),
    })
}

#[derive(Debug, Clone, Copy)]
struct JoinHits {
    rune: JoinOutcome,
    weapon: JoinOutcome,
    armor: JoinOutcome,
    consumable: JoinOutcome,
    ammo: JoinOutcome,
}

fn outcome<T>(found: Option<&T>) -> JoinOutcome {
    if found.is_some() {
        JoinOutcome::Found
    } else {
        JoinOutcome::Missing
    }
}

fn record_joins(id: &str, category: &str, ctx: &mut RowContext<'_>, hits: JoinHits) {
    let key = ctx.stats_ref.as_deref();
    if matches!(category, "weapon" | "shield" | "tool") {
        ctx.joins.weapon_definition.record(id, key, hits.weapon);
    }
    if matches!(category, "armor" | "jewelry" | "bag" | "mount") {
        ctx.joins.armor_definition.record(id, key, hits.armor);
    }
    if category == "rune" && ctx.table.starts_with("javelindata_itemdefinitions_master") {
        ctx.joins.rune_definition.record(id, key, hits.rune);
    }
    if category == "consumable" {
        ctx.joins
            .consumable_definition
            .record(id, Some(id), hits.consumable);
    }
    if category == "ammo" {
        ctx.joins.ammo_definition.record(id, Some(id), hits.ammo);
    }
}

fn record_appearance_joins(
    id: &str,
    category: &str,
    male: Option<&str>,
    female: Option<&str>,
    weapon: Option<&str>,
    ctx: &mut RowContext<'_>,
) {
    if category == "armor" {
        let male_joined = male.is_some_and(|key| ctx.joined.armor_appearances.get(key).is_some());
        let male_outcome = if male_joined {
            JoinOutcome::Found
        } else {
            JoinOutcome::Missing
        };
        ctx.joins
            .armor_appearance_male
            .record(id, male, male_outcome);
        let female_joined =
            female.is_some_and(|key| ctx.joined.armor_appearances.get(key).is_some());
        let female_outcome = if female_joined {
            JoinOutcome::Found
        } else {
            JoinOutcome::Missing
        };
        ctx.joins
            .armor_appearance_female
            .record(id, female, female_outcome);
    }
    if matches!(category, "weapon" | "shield" | "tool") {
        let joined = weapon.is_some_and(|key| ctx.joined.weapon_appearances.get(key).is_some());
        let weapon_outcome = if joined {
            JoinOutcome::Found
        } else {
            JoinOutcome::Missing
        };
        ctx.joins
            .weapon_appearance
            .record(id, weapon, weapon_outcome);
    }
}

fn standalone_rune_entry(id: &str, row: &crate::datasheet::Row) -> Entry {
    let weapon_stats = collect_columns(row, WEAPON_STATS_COLUMNS);
    let stats = stats_json(None, None, None, None, None, Some(&weapon_stats));
    let appearance = str_cell(row, "Appearance");
    let icon = str_cell(row, "IconPath")
        .as_deref()
        .and_then(icons::icon_ref);
    Entry {
        id: id.to_owned(),
        number: None,
        number_certain: false,
        name_es: None,
        name_en: None,
        name_key: None,
        category: "rune",
        item_type: None,
        slots: Vec::new(),
        server_slots: Vec::new(),
        tier: None,
        rarity: None,
        gear_score_min: None,
        gear_score_max: None,
        gear_score_fixed: None,
        weight: None,
        shown_weight_tenths: None,
        weapon_tag: None,
        takes_shield: false,
        durability: None,
        weight_class: None,
        male: None,
        female: None,
        weapon_appearance: appearance,
        numeric_ids: Vec::new(),
        stats,
        perks: Vec::new(),
        perk_details: Json::Array(Vec::new()),
        icon,
        flags: Vec::new(),
        table: "javelindata_itemdefinitions_runes".to_owned(),
        source: nonempty_row(row),
    }
}

fn build_entries(
    scan: &Scan,
    joined: &Joined,
    client_numbers: Option<&ClientNumbers>,
    perks: &Perks,
    joins: &mut Joins,
) -> Result<(Vec<Entry>, Numbering, Vec<String>)> {
    let mut entries = Vec::new();
    let mut master_ids = HashSet::new();
    let mut client_warnings = Vec::new();
    let mut master_tables: Vec<_> = scan
        .tables
        .iter()
        .filter(|table| is_master_table(&table.stem))
        .collect();
    master_tables.sort_by(|a, b| {
        numbering::numbering_key(&a.stem)
            .cmp(&numbering::numbering_key(&b.stem))
            .then_with(|| a.stem.cmp(&b.stem))
    });
    let mut counts = Vec::with_capacity(master_tables.len());
    for table in &master_tables {
        counts.push((table.stem.clone(), scan.read_table(table)?.rows.len()));
    }
    let numbering = Numbering::compute(&counts);
    for table in master_tables {
        let datasheet = scan.read_table(table)?;
        for (row_index, row) in datasheet.rows.iter().enumerate() {
            let Some(id) = str_cell(row, "ItemID") else {
                continue;
            };
            if !master_ids.insert(id.clone()) {
                continue;
            }
            let number = match client_numbers {
                Some(client) => client
                    .item_number(&id)
                    .map(|value| (value, true))
                    .or_else(|| {
                        client_warnings.push(format!("item id not in client-numbers.json: {id}"));
                        None
                    }),
                None => numbering.number(&table.stem, row_index),
            };
            let ctx = RowContext {
                joined,
                perks,
                joins,
                table: &table.stem,
                item_type: str_cell(row, "ItemType"),
                item_class: str_cell(row, "ItemClass").unwrap_or_default(),
                stats_ref: str_cell(row, "ItemStatsRef"),
            };
            if let Some(entry) = build_master_entry(&id, number, row, ctx) {
                entries.push(entry);
            }
        }
    }
    for row in &joined.runes.rows {
        let Some(id) = str_cell(row, "WeaponID") else {
            continue;
        };
        if !master_ids.contains(&id) {
            entries.push(standalone_rune_entry(&id, row));
        }
    }
    entries.sort_by(|a, b| a.id.cmp(&b.id));
    Ok((entries, numbering, client_warnings))
}

fn write_jsonl(path: &Path, entries: &[Entry], names: &BTreeMap<String, String>) -> Result<()> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_file_name(format!(
        ".{}.tmp",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("equipment")
    ));
    let file = File::create(&tmp)?;
    let mut out = BufWriter::new(file);
    for entry in entries {
        let icon_name = entry
            .icon
            .as_ref()
            .and_then(|icon| names.get(&icon.dds_path))
            .map(String::as_str);
        let json = entry.to_json(icon_name);
        writeln!(out, "{}", pyjson::dumps_compact(&json, false))?;
    }
    out.flush()?;
    drop(out);
    replace_file(&tmp, path)?;
    Ok(())
}

#[derive(Debug, Default)]
struct Totals {
    category: BTreeMap<String, u64>,
    slot: BTreeMap<String, u64>,
    item_type: BTreeMap<String, u64>,
    table: BTreeMap<String, u64>,
}

fn int_text(value: Option<f64>) -> String {
    value.map_or_else(|| "0".to_owned(), |number| format!("{number:.0}"))
}

fn write_server_tsv(path: &Path, entries: &[Entry]) -> Result<()> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_file_name(format!(
        ".{}.tmp",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("server-items")
    ));
    let file = File::create(&tmp)?;
    let mut out = BufWriter::new(file);
    writeln!(
        out,
        "number\tid\tslots\tmax_durability\tweight\ttier\tmin_gear_score\tmax_gear_score\tweight_class\ttwo_handed\tperks\tshown_weight_tenths\tweapon_tag\ttakes_shield"
    )?;
    let mut rows: Vec<&Entry> = entries
        .iter()
        .filter(|entry| entry.number.is_some())
        .collect();
    rows.sort_by_key(|entry| entry.number.unwrap_or(u64::MAX));
    for entry in rows {
        let number = entry.number.unwrap_or(0);
        let slots = entry.server_slots.join(",");
        let two_handed = u8::from(
            entry
                .server_slots
                .iter()
                .any(|slot| slot == "EquippableTwoHand"),
        );
        let shown_weight = entry
            .shown_weight_tenths
            .map_or_else(String::new, |value| value.to_string());
        writeln!(
            out,
            "{number}\t{}\t{slots}\t{}\t{}\t{}\t{}\t{}\t{}\t{two_handed}\t{}\t{shown_weight}\t{}\t{}",
            entry.id,
            int_text(entry.durability),
            int_text(entry.weight),
            int_text(entry.tier),
            int_text(entry.gear_score_min),
            int_text(entry.gear_score_max),
            entry.weight_class.as_deref().unwrap_or("-"),
            entry.perks.join(","),
            entry.weapon_tag.as_deref().unwrap_or(""),
            u8::from(entry.takes_shield),
        )?;
    }
    out.flush()?;
    drop(out);
    replace_file(&tmp, path)?;
    Ok(())
}

fn write_server_perks_tsv(path: &Path, perks: &Perks) -> Result<()> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_file_name(format!(
        ".{}.tmp",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("server-perks")
    ));
    let file = File::create(&tmp)?;
    let mut out = BufWriter::new(file);
    writeln!(out, "number\tid\tname_es\tname_en")?;
    for perk in &perks.entries {
        let Some(number) = perk.number else {
            continue;
        };
        writeln!(
            out,
            "{number}\t{}\t{}\t{}",
            perk.id,
            perk.name_es.as_deref().unwrap_or(""),
            perk.name_en.as_deref().unwrap_or(""),
        )?;
    }
    out.flush()?;
    drop(out);
    replace_file(&tmp, path)?;
    Ok(())
}

fn counts_from_entries(entries: &[Entry]) -> Totals {
    let mut totals = Totals::default();
    for entry in entries {
        *totals
            .category
            .entry(entry.category.to_owned())
            .or_insert(0) += 1;
        for word in &entry.slots {
            *totals.slot.entry(word.clone()).or_insert(0) += 1;
        }
        let type_key = entry
            .item_type
            .clone()
            .unwrap_or_else(|| "(none)".to_owned());
        *totals.item_type.entry(type_key).or_insert(0) += 1;
        *totals.table.entry(entry.table.clone()).or_insert(0) += 1;
    }
    totals
}

fn map_to_json(map: &BTreeMap<String, u64>) -> Json {
    Json::Object(
        map.iter()
            .map(|(key, value)| (key.clone(), Json::from(*value)))
            .collect(),
    )
}

fn icon_report_json(report: &IconReport) -> Json {
    Json::object(vec![
        ("skipped", Json::Bool(report.skipped)),
        ("total", Json::from(report.total as u64)),
        ("written", Json::from(report.written as u64)),
        ("missing", Json::from(report.missing as u64)),
        ("failed", Json::from(report.failed as u64)),
        ("bytes", Json::from(report.bytes)),
        (
            "missing_paths",
            Json::Array(
                report
                    .missing_paths
                    .iter()
                    .cloned()
                    .map(Json::Str)
                    .collect(),
            ),
        ),
        (
            "failed_paths",
            Json::Array(report.failed_paths.iter().cloned().map(Json::Str).collect()),
        ),
    ])
}

struct SummaryInput<'a> {
    client_sha: &'a str,
    total: usize,
    totals: &'a Totals,
    joins: &'a Joins,
    numbering: &'a Numbering,
    client_numbers: Option<&'a ClientNumbers>,
    perks: &'a Perks,
    warnings: &'a [String],
    icon_report: &'a IconReport,
    equip_load: &'a Json,
}

fn summary_json(input: &SummaryInput<'_>) -> Json {
    let totals_json = Json::object(vec![
        ("category", map_to_json(&input.totals.category)),
        ("slot", map_to_json(&input.totals.slot)),
        ("type", map_to_json(&input.totals.item_type)),
        ("table", map_to_json(&input.totals.table)),
    ]);
    let mut numbering_json = input.numbering.to_json();
    numbering_json.set(
        "source",
        Json::Str(
            if input.client_numbers.is_some() {
                "client-numbers.json"
            } else {
                "table-order"
            }
            .to_owned(),
        ),
    );
    numbering_json.set(
        "warnings",
        Json::Array(input.warnings.iter().cloned().map(Json::Str).collect()),
    );
    if let Some(client) = input.client_numbers {
        numbering_json.set("client", client.to_json());
    }
    let perk_count = |value: fn(&perks::PerkEntry) -> bool| {
        input
            .perks
            .entries
            .iter()
            .filter(|entry| value(entry))
            .count() as u64
    };
    let perks_json = Json::object(vec![
        ("rows", Json::from(input.perks.entries.len() as u64)),
        (
            "with_number",
            Json::from(perk_count(|entry| entry.number.is_some())),
        ),
        (
            "with_name_es",
            Json::from(perk_count(|entry| entry.name_es.is_some())),
        ),
        (
            "with_name_en",
            Json::from(perk_count(|entry| entry.name_en.is_some())),
        ),
    ]);
    Json::object(vec![
        ("client_sha256", Json::Str(input.client_sha.to_owned())),
        ("extracted", Json::Str(utc_now())),
        ("total_rows", Json::from(input.total as u64)),
        ("totals", totals_json),
        ("unjoined", input.joins.to_json()),
        ("numbering", numbering_json),
        ("perks", perks_json),
        ("icons", icon_report_json(input.icon_report)),
        ("equip_load", input.equip_load.clone()),
    ])
}

fn load_client_numbers(path: &Path) -> Result<Option<ClientNumbers>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(ClientNumbers::parse(&text)?)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Atomically replace a file after writing its temporary sibling.
pub(crate) fn replace_file(tmp: &Path, path: &Path) -> Result<()> {
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    std::fs::rename(tmp, path)?;
    Ok(())
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut digest = Sha256::new();
    let mut buffer = vec![0_u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        digest.update(&buffer[..read]);
    }
    Ok(crate::util::hex_lower(&digest.finalize()))
}

/// Build the catalogue, write the JSONL first, extract icons, then write the summary.
pub(crate) fn build(
    scan: &Scan,
    exe: &Path,
    files: OutputFiles<'_>,
    icon_mode: icons::IconMode,
) -> Result<BuildReport> {
    let joined = load(scan)?;
    let client_numbers = load_client_numbers(files.client_numbers)?;
    let perks = perks::load(scan, client_numbers.as_ref())?;
    let mut joins = Joins::default();
    let (entries, numbering, client_warnings) =
        build_entries(scan, &joined, client_numbers.as_ref(), &perks, &mut joins)?;
    let mut warnings = numbering.warnings.clone();
    warnings.extend(perks.warnings.iter().cloned());
    warnings.extend(client_warnings);
    let refs: Vec<IconRef> = entries
        .iter()
        .filter_map(|entry| entry.icon.clone())
        .collect();
    let names = icons::assign_names(&refs);
    write_jsonl(files.jsonl, &entries, &names)?;
    write_server_tsv(files.tsv, &entries)?;
    write_server_perks_tsv(files.perks_tsv, &perks)?;
    let icon_report = icons::extract(scan, &names, files.icons_dir, icon_mode);
    let totals = counts_from_entries(&entries);
    let client_sha = sha256_file(exe)?;
    let summary_value = summary_json(&SummaryInput {
        client_sha: &client_sha,
        total: entries.len(),
        totals: &totals,
        joins: &joins,
        numbering: &numbering,
        client_numbers: client_numbers.as_ref(),
        perks: &perks,
        warnings: &warnings,
        icon_report: &icon_report,
        equip_load: &joined.equip_load,
    });
    let text = format!("{}\n", pyjson::dumps_indent(&summary_value, 2, false));
    super::replace_file_atomic(files.summary, text.as_bytes())?;
    let categories = totals.category;
    let slots = totals.slot;
    Ok(BuildReport {
        rows: entries.len(),
        categories,
        slots,
        icons: icon_report,
        jsonl: files.jsonl.to_path_buf(),
        tsv: files.tsv.to_path_buf(),
        perks_tsv: files.perks_tsv.to_path_buf(),
        summary: files.summary.to_path_buf(),
        warnings,
    })
}
