//! Load the seven perk tables, their names and their client numbers.

use std::collections::HashMap;

use crate::datasheet::Row;
use crate::error::Result;
use crate::pyjson::Json;

use super::model::str_cell;
use super::numbering::ClientNumbers;
use super::tables::Scan;

/// One perk with its client number and localised names.
#[derive(Debug, Clone)]
pub(crate) struct PerkEntry {
    /// Client number, or None when the client list lacks this id.
    pub(crate) number: Option<u64>,
    /// Perk id from `PerkID`.
    pub(crate) id: String,
    /// Spanish name, empty when no localisation key or value exists.
    pub(crate) name_es: Option<String>,
    /// English name, empty when no localisation key or value exists.
    pub(crate) name_en: Option<String>,
}

impl PerkEntry {
    /// JSON object used in an item's `perk_details`.
    pub(crate) fn to_detail_json(&self) -> Json {
        let optional = |value: &Option<String>| {
            value
                .as_deref()
                .map_or(Json::Null, |text| Json::Str(text.to_owned()))
        };
        Json::object(vec![
            ("number", self.number.map_or(Json::Null, Json::from)),
            ("id", Json::Str(self.id.clone())),
            ("name_es", optional(&self.name_es)),
            ("name_en", optional(&self.name_en)),
        ])
    }
}

/// All perks read from the seven `javelindata_perks*` tables.
#[derive(Debug)]
pub(crate) struct Perks {
    /// Perks sorted by number (missing numbers last).
    pub(crate) entries: Vec<PerkEntry>,
    /// Lowercase perk id to entry (real perks, no buckets).
    pub(crate) by_id: HashMap<String, PerkEntry>,
    /// Ids missing from `client-numbers.json`.
    pub(crate) warnings: Vec<String>,
}

fn name_key(row: &Row) -> Option<String> {
    str_cell(row, "DisplayName")
        .or_else(|| str_cell(row, "SecondaryEffectDisplayName"))
        .map(|key| key.trim_start_matches('@').to_owned())
}

fn names(
    row: &Row,
    loc_english: &HashMap<String, String>,
    loc_spanish: &HashMap<String, String>,
) -> (Option<String>, Option<String>) {
    let Some(key) = name_key(row) else {
        return (None, None);
    };
    let lookup = key.to_lowercase();
    (
        loc_spanish.get(&lookup).cloned(),
        loc_english.get(&lookup).cloned(),
    )
}

fn number_for(
    id: &str,
    index: usize,
    offset: u64,
    client: Option<&ClientNumbers>,
    warnings: &mut Vec<String>,
) -> Option<u64> {
    match client {
        Some(client) => client.perk_number(id).or_else(|| {
            warnings.push(format!("perk id not in client-numbers.json: {id}"));
            None
        }),
        None => Some(offset + index as u64 + 1),
    }
}

/// Load all perk tables and their English/Spanish localisation.
pub(crate) fn load(scan: &Scan, client: Option<&ClientNumbers>) -> Result<Perks> {
    let loc_english = scan.read_locs(&scan.loc_perks_english)?;
    let loc_spanish = scan.read_locs(&scan.loc_perks_spanish)?;
    let mut tables: Vec<_> = scan
        .tables
        .iter()
        .filter(|table| table.stem.starts_with("javelindata_perks"))
        .collect();
    tables.sort_by(|a, b| a.stem.cmp(&b.stem));
    let mut offset = 0_u64;
    let mut entries = Vec::new();
    let mut by_id = HashMap::new();
    let mut warnings = Vec::new();
    for table in tables {
        let datasheet = scan.read_table(table)?;
        for (index, row) in datasheet.rows.iter().enumerate() {
            let Some(id) = str_cell(row, "PerkID") else {
                continue;
            };
            let number = number_for(&id, index, offset, client, &mut warnings);
            let (spanish_name, english_name) = names(row, &loc_english, &loc_spanish);
            let entry = PerkEntry {
                number,
                id: id.clone(),
                name_es: spanish_name,
                name_en: english_name,
            };
            by_id.insert(id.to_lowercase(), entry.clone());
            entries.push(entry);
        }
        offset = offset.saturating_add(datasheet.rows.len() as u64);
    }
    entries.sort_by(|a, b| {
        a.number
            .unwrap_or(u64::MAX)
            .cmp(&b.number.unwrap_or(u64::MAX))
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(Perks {
        entries,
        by_id,
        warnings,
    })
}
