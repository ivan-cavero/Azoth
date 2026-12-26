//! Item numbers: 1-based rows over all declaration rows of the item tables.
//!
//! Tables are concatenated in file-name order (the common prefix removed and
//! `master_` dropped from master tables, which puts the mtx tables between
//! makegoods and named). Offsets come from the row counts read at run time.

use std::collections::HashMap;

use serde_json::Value;

use crate::crc32;
use crate::error::{Error, Result};
use crate::pyjson::Json;

/// Measured 1-based first row of the tables the live client confirmed.
pub(crate) const MEASURED_OFFSETS: &[(&str, u64)] = &[
    ("javelindata_itemdefinitions_master_crafting", 2941),
    ("javelindata_itemdefinitions_master_faction", 10532),
    ("javelindata_itemdefinitions_master_loot", 14653),
    ("javelindata_itemdefinitions_master_named", 21750),
];

fn is_measured_table(stem: &str) -> bool {
    MEASURED_OFFSETS
        .iter()
        .any(|(measured, _)| *measured == stem)
}

/// Sort key from the table file name: drop the common prefix and `master_`.
pub(crate) fn numbering_key(stem: &str) -> String {
    stem.strip_prefix("javelindata_itemdefinitions_master_")
        .or_else(|| stem.strip_prefix("javelindata_itemdefinitions_"))
        .unwrap_or(stem)
        .to_owned()
}

/// Numbering of one item definition table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TableRange {
    /// Table stem (file name without `.datasheet`).
    pub(crate) stem: String,
    /// File-name order key.
    pub(crate) key: String,
    /// 1-based number of the table's first row.
    pub(crate) first: u64,
    /// All rows in the table, including non-equippable and empty rows.
    pub(crate) rows: usize,
    /// Whether numbers in this table are measured.
    pub(crate) certain: bool,
}

/// The complete numbering plan for the current client.
#[derive(Debug, Clone)]
pub(crate) struct Numbering {
    /// Ranges in concatenation order.
    pub(crate) tables: Vec<TableRange>,
    /// Warnings when measured offsets do not match the constants.
    pub(crate) warnings: Vec<String>,
    /// Stem to (0-based table offset, certain).
    offsets: HashMap<String, (u64, bool)>,
}

impl Numbering {
    /// Compute 1-based table ranges from the row counts of every item table.
    pub(crate) fn compute(counts: &[(String, usize)]) -> Self {
        let mut ordered: Vec<(String, String, usize)> = counts
            .iter()
            .map(|(stem, rows)| (numbering_key(stem), stem.clone(), *rows))
            .collect();
        ordered.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        let mut offset = 0_u64;
        let mut tables = Vec::with_capacity(ordered.len());
        let mut offsets = HashMap::new();
        let mut certain_by_stem = HashMap::new();
        for (key, stem, rows) in ordered {
            let first = offset + 1;
            let certain = is_measured_table(&stem);
            tables.push(TableRange {
                stem: stem.clone(),
                key,
                first,
                rows,
                certain,
            });
            offsets.insert(stem.clone(), (offset, certain));
            certain_by_stem.insert(stem, certain);
            offset = offset.saturating_add(rows as u64);
        }
        let mut warnings = Vec::new();
        for (stem, expected) in MEASURED_OFFSETS {
            match offsets.get(*stem).map(|(offset, _)| offset + 1) {
                Some(first) if first == *expected => {}
                Some(first) => warnings.push(format!(
                    "measured item-number offset for {stem} is {first}, expected {expected}"
                )),
                None => warnings.push(format!("measured item table {stem} is missing")),
            }
        }
        if !warnings.is_empty() {
            for table in &mut tables {
                table.certain = false;
            }
            for value in offsets.values_mut() {
                value.1 = false;
            }
        }
        Self {
            tables,
            warnings,
            offsets,
        }
    }

    /// 1-based item number and certainty for a row index in one table.
    pub(crate) fn number(&self, stem: &str, row_index: usize) -> Option<(u64, bool)> {
        let (offset, certain) = self.offsets.get(stem).copied()?;
        Some((offset + row_index as u64 + 1, certain))
    }

    /// JSON description for `summary.json`.
    pub(crate) fn to_json(&self) -> Json {
        let tables = self
            .tables
            .iter()
            .map(|table| {
                Json::object(vec![
                    ("table", Json::Str(table.stem.clone())),
                    ("key", Json::Str(table.key.clone())),
                    ("first", Json::from(table.first)),
                    ("rows", Json::from(table.rows as u64)),
                    ("certain", Json::Bool(table.certain)),
                ])
            })
            .collect();
        Json::object(vec![
            (
                "rule",
                Json::Str(
                    "1-based row over all rows of the item definition tables concatenated in file-name order"
                        .to_owned(),
                ),
            ),
            ("tables", Json::Array(tables)),
            (
                "warnings",
                Json::Array(self.warnings.iter().cloned().map(Json::Str).collect()),
            ),
        ])
    }
}

/// The client's own item and perk key lists from `client-numbers.json`.
#[derive(Debug, Clone)]
pub(crate) struct ClientNumbers {
    /// Build string recorded by the file.
    pub(crate) build: Option<String>,
    /// Read time recorded by the file.
    pub(crate) read: Option<String>,
    /// Key mode recorded by the file.
    pub(crate) key: Option<String>,
    /// CRC32 key to place in `items`.
    items: HashMap<u32, u64>,
    /// CRC32 key to place in `perks`.
    perks: HashMap<u32, u64>,
    /// Number of places in `items`.
    pub(crate) items_places: usize,
    /// Number of places in `perks`.
    pub(crate) perks_places: usize,
}

impl ClientNumbers {
    /// Parse `client-numbers.json` without writing to it.
    pub(crate) fn parse(text: &str) -> Result<Self> {
        let value: Value = serde_json::from_str(text)
            .map_err(|error| Error::invalid(format!("client-numbers.json: {error}")))?;
        let items_array = value
            .get("items")
            .and_then(Value::as_array)
            .ok_or_else(|| Error::invalid("client-numbers.json: missing items array"))?;
        let perks_array = value
            .get("perks")
            .and_then(Value::as_array)
            .ok_or_else(|| Error::invalid("client-numbers.json: missing perks array"))?;
        let items = index_places(items_array, "items")?;
        let perks = index_places(perks_array, "perks")?;
        let text_field = |name: &str| value.get(name).and_then(Value::as_str).map(str::to_owned);
        Ok(Self {
            build: text_field("build"),
            read: text_field("read"),
            key: text_field("key"),
            items,
            perks,
            items_places: items_array.len(),
            perks_places: perks_array.len(),
        })
    }

    /// Item number from the place of CRC32(lowercase id) in `items`.
    pub(crate) fn item_number(&self, id: &str) -> Option<u64> {
        let key = crc32::checksum(id.to_lowercase().as_bytes());
        self.items.get(&key).copied()
    }

    /// Perk number from the place of CRC32(lowercase id) in `perks`.
    pub(crate) fn perk_number(&self, id: &str) -> Option<u64> {
        let key = crc32::checksum(id.to_lowercase().as_bytes());
        self.perks.get(&key).copied()
    }

    /// Metadata for `summary.json`.
    pub(crate) fn to_json(&self) -> Json {
        let optional = |value: &Option<String>| {
            value
                .as_deref()
                .map_or(Json::Null, |text| Json::Str(text.to_owned()))
        };
        Json::object(vec![
            ("build", optional(&self.build)),
            ("read", optional(&self.read)),
            ("key", optional(&self.key)),
            ("items_places", Json::from(self.items_places as u64)),
            ("perks_places", Json::from(self.perks_places as u64)),
        ])
    }
}

fn index_places(array: &[Value], label: &str) -> Result<HashMap<u32, u64>> {
    let mut out = HashMap::with_capacity(array.len());
    for (index, value) in array.iter().enumerate() {
        let raw = value.as_u64().ok_or_else(|| {
            Error::invalid(format!(
                "client-numbers.json: {label} place {index} is not a number"
            ))
        })?;
        let key = u32::try_from(raw).map_err(|_| {
            Error::invalid(format!(
                "client-numbers.json: {label} place {index} does not fit u32"
            ))
        })?;
        out.entry(key).or_insert(index as u64);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts() -> Vec<(String, usize)> {
        vec![
            (
                "javelindata_itemdefinitions_master_makegoods".to_owned(),
                23,
            ),
            ("javelindata_itemdefinitions_master_named".to_owned(), 4241),
            ("javelindata_itemdefinitions_master_loot".to_owned(), 6603),
            (
                "javelindata_itemdefinitions_master_faction".to_owned(),
                4121,
            ),
            (
                "javelindata_itemdefinitions_master_crafting".to_owned(),
                7591,
            ),
            ("javelindata_itemdefinitions_master_ai".to_owned(), 2940),
            ("javelindata_itemdefinitions_mtx_invented".to_owned(), 471),
            (
                "javelindata_itemdefinitions_master_named_depricated".to_owned(),
                3070,
            ),
        ]
    }

    #[test]
    fn measured_offsets_come_out_of_the_row_counts() {
        let numbering = Numbering::compute(&counts());
        assert!(numbering.warnings.is_empty(), "{:?}", numbering.warnings);
        let first = |stem: &str| {
            numbering
                .tables
                .iter()
                .find(|table| table.stem == stem)
                .map(|table| table.first)
        };
        assert_eq!(
            first("javelindata_itemdefinitions_master_crafting"),
            Some(2941)
        );
        assert_eq!(
            first("javelindata_itemdefinitions_master_faction"),
            Some(10532)
        );
        assert_eq!(
            first("javelindata_itemdefinitions_master_loot"),
            Some(14653)
        );
        assert_eq!(
            first("javelindata_itemdefinitions_master_named"),
            Some(21750)
        );
    }

    #[test]
    fn numbers_are_one_based_and_certainty_follows_the_table() {
        let numbering = Numbering::compute(&counts());
        let crafted = numbering
            .tables
            .iter()
            .find(|table| table.key == "crafting")
            .expect("crafting table");
        assert!(crafted.certain);
        assert_eq!(numbering.number(&crafted.stem, 0), Some((2941, true)));
        assert_eq!(
            numbering.number("javelindata_itemdefinitions_master_ai", 8),
            Some((9, false))
        );
        assert_eq!(
            numbering.number("javelindata_itemdefinitions_mtx_invented", 0),
            Some((21279, false))
        );
    }

    #[test]
    fn changed_row_counts_warn_and_clear_certainty() {
        let mut changed = counts();
        for (stem, rows) in &mut changed {
            if stem.ends_with("mtx_invented") {
                *rows += 6;
            }
        }
        let numbering = Numbering::compute(&changed);
        assert_eq!(numbering.warnings.len(), 1);
        assert!(numbering.warnings[0].contains("master_named"));
        assert!(numbering.tables.iter().all(|table| !table.certain));
        assert!(
            numbering
                .number("javelindata_itemdefinitions_master_crafting", 0)
                .is_some_and(|(_, certain)| !certain)
        );
    }

    #[test]
    fn client_numbers_lookup_by_lowercase_crc_place() {
        let sword = crate::crc32::checksum(b"swordt1");
        let other = crate::crc32::checksum(b"otheritem");
        let perk = crate::crc32::checksum(b"perkid_testperk");
        let json = format!(
            "{{\"build\":\"invented\",\"read\":\"now\",\"key\":\"crc32\",\"items\":[0,{other},{sword}],\"perks\":[0,{perk}]}}"
        );
        let client = ClientNumbers::parse(&json).expect("parse");
        assert_eq!(client.item_number("SwordT1"), Some(2));
        assert_eq!(client.item_number("SWORDT1"), Some(2));
        assert_eq!(client.item_number("Missing"), None);
        assert_eq!(client.perk_number("PerkID_TestPerk"), Some(1));
        assert_eq!(client.perk_number("PerkID_Missing"), None);
    }

    #[test]
    fn key_puts_mtx_between_makegoods_and_named() {
        let mut keys = [
            "javelindata_itemdefinitions_master_named",
            "javelindata_itemdefinitions_mtx_generic",
            "javelindata_itemdefinitions_master_makegoods",
            "javelindata_itemdefinitions_master_ai",
        ]
        .map(numbering_key);
        keys.sort();
        assert_eq!(keys, ["ai", "makegoods", "mtx_generic", "named"]);
    }
}
