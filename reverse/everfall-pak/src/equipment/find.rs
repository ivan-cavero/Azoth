//! Search the written JSONL catalogue without touching the game tables.

use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use serde_json::Value;

use crate::error::{Error, Result};

const USAGE: &str = "Usage:
    everfall-pak equipment find FILE [--number N] [--slot S] [--type T] [--text WORDS]
                                     [--weight-below N] [--weight-above N]";

#[derive(Debug, Default)]
struct Filters {
    number: Option<u64>,
    slot: Option<String>,
    type_query: Option<String>,
    text: Option<String>,
    weight_below: Option<f64>,
    weight_above: Option<f64>,
}

fn parse_filters(args: &[String]) -> Result<(String, Filters)> {
    let Some(file) = args.first() else {
        return Err(Error::invalid(USAGE));
    };
    let mut filters = Filters::default();
    let mut index = 1;
    while index < args.len() {
        let key = args[index].as_str();
        let value = args
            .get(index + 1)
            .ok_or_else(|| Error::invalid(format!("missing value for {key}")))?;
        match key {
            "--number" => {
                filters.number = Some(
                    value
                        .parse::<u64>()
                        .map_err(|_| Error::invalid(format!("not a number: {value}")))?,
                );
            }
            "--slot" => filters.slot = Some(normalise(value)),
            "--type" => filters.type_query = Some(normalise(value)),
            "--text" => filters.text = Some(value.to_lowercase()),
            "--weight-below" => {
                filters.weight_below = Some(
                    value
                        .parse::<f64>()
                        .map_err(|_| Error::invalid(format!("not a number: {value}")))?,
                );
            }
            "--weight-above" => {
                filters.weight_above = Some(
                    value
                        .parse::<f64>()
                        .map_err(|_| Error::invalid(format!("not a number: {value}")))?,
                );
            }
            other => return Err(Error::invalid(format!("unknown option: {other}"))),
        }
        index += 2;
    }
    Ok((file.clone(), filters))
}

fn normalise(text: &str) -> String {
    text.to_lowercase().replace(['_', '-', ' '], "")
}

fn strings_in(row: &Value, key: &str) -> Vec<String> {
    let Some(items) = row.get(key).and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn nested_join(row: &Value, path: &[&str]) -> String {
    let mut value = row;
    for key in path {
        let Some(next) = value.get(*key) else {
            return String::new();
        };
        value = next;
    }
    match value {
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Array(items) => items
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" "),
        _ => String::new(),
    }
}

fn searchable(row: &Value) -> String {
    let mut parts = Vec::new();
    for key in [
        "id",
        "name_en",
        "name_es",
        "name_key",
        "category",
        "type",
        "weight_class",
        "icon",
        "table",
    ] {
        if let Some(text) = row.get(key).and_then(Value::as_str) {
            parts.push(text.to_owned());
        }
    }
    if let Some(number) = row.get("number").and_then(Value::as_u64) {
        parts.push(number.to_string());
    }
    parts.extend(strings_in(row, "slots"));
    parts.extend(strings_in(row, "flags"));
    for path in [
        &["source", "ItemClass"][..],
        &["source", "ItemTypeDisplayName"][..],
        &["source", "TradingCategory"][..],
        &["source", "TradingFamily"][..],
        &["source", "TradingGroup"][..],
        &["source", "Description"][..],
    ] {
        parts.push(nested_join(row, path));
    }
    for key in [
        "PrimaryUse",
        "WeaponMasteryCategoryId",
        "EquipType",
        "EquipmentCategories",
        "GatheringTypes",
        "Primary Hand",
        "EquipAbility",
        "WeaponID",
        "WeightClass",
    ] {
        parts.push(nested_join(row, &["stats", "weapon", key]));
        parts.push(nested_join(row, &["stats", "armor", key]));
        parts.push(nested_join(row, &["stats", "rune", key]));
    }
    parts.join(" ").to_lowercase()
}

fn matches(row: &Value, filters: &Filters, haystack: &str) -> bool {
    if let Some(number) = filters.number
        && row.get("number").and_then(Value::as_u64) != Some(number)
    {
        return false;
    }
    if let Some(slot) = &filters.slot {
        let hit = strings_in(row, "slots")
            .iter()
            .any(|word| normalise(word).contains(slot.as_str()));
        if !hit {
            return false;
        }
    }
    if let Some(type_query) = &filters.type_query {
        let words: Vec<String> = [
            row.get("category")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            row.get("type")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            row.get("weight_class")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            strings_in(row, "slots").join(" "),
            nested_join(row, &["source", "ItemClass"]),
            nested_join(row, &["source", "ItemTypeDisplayName"]),
            nested_join(row, &["source", "TradingFamily"]),
            nested_join(row, &["stats", "weapon", "PrimaryUse"]),
            nested_join(row, &["stats", "weapon", "WeaponMasteryCategoryId"]),
            nested_join(row, &["stats", "weapon", "EquipType"]),
            nested_join(row, &["stats", "weapon", "EquipmentCategories"]),
            nested_join(row, &["stats", "rune", "PrimaryUse"]),
        ]
        .into_iter()
        .map(|word| normalise(&word))
        .collect();
        if !words.iter().any(|word| word.contains(type_query.as_str())) {
            return false;
        }
    }
    if let Some(text) = &filters.text {
        for word in text.split_whitespace() {
            if !haystack.contains(word) {
                return false;
            }
        }
    }
    let weight = row.get("weight").and_then(Value::as_f64);
    if let Some(limit) = filters.weight_below
        && !weight.is_some_and(|value| value < limit)
    {
        return false;
    }
    if let Some(limit) = filters.weight_above
        && !weight.is_some_and(|value| value > limit)
    {
        return false;
    }
    true
}

fn show(row: &Value) {
    let id = row.get("id").and_then(Value::as_str).unwrap_or("");
    let number = row
        .get("number")
        .and_then(Value::as_u64)
        .map_or_else(|| "null".to_owned(), |value| value.to_string());
    let certain = row
        .get("number_certain")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let name_english = row.get("name_en").and_then(Value::as_str).unwrap_or("");
    let name_spanish = row.get("name_es").and_then(Value::as_str).unwrap_or("");
    let category = row.get("category").and_then(Value::as_str).unwrap_or("");
    let item_type = row.get("type").and_then(Value::as_str).unwrap_or("");
    let slots = strings_in(row, "slots").join(",");
    let weight = row
        .get("weight")
        .and_then(Value::as_f64)
        .map_or_else(|| "null".to_owned(), |value| format!("{value}"));
    let tier = row
        .get("tier")
        .and_then(Value::as_f64)
        .map_or_else(|| "null".to_owned(), |value| format!("{value}"));
    println!(
        "{id} | number={number} certain={certain} | {name_english} / {name_spanish} | category={category} type={item_type} slots=[{slots}] tier={tier} weight={weight}"
    );
    let weight_class = row
        .get("weight_class")
        .and_then(Value::as_str)
        .unwrap_or("null");
    let male = nested_join(row, &["appearance", "male"]);
    let female = nested_join(row, &["appearance", "female"]);
    let weapon = nested_join(row, &["appearance", "weapon"]);
    let icon = row.get("icon").and_then(Value::as_str).unwrap_or("null");
    let table = row.get("table").and_then(Value::as_str).unwrap_or("");
    println!(
        "  weight_class={weight_class} male={male} female={female} weapon={weapon} icon={icon} table={table}"
    );
    let flags = strings_in(row, "flags").join(",");
    let stats_ref = nested_join(row, &["stats", "item_stats_ref"]);
    let item_class = nested_join(row, &["source", "ItemClass"]);
    println!("  flags=[{flags}] stats_ref={stats_ref} class={item_class}");
}

/// Run the `find` mode against a written JSONL file.
pub(crate) fn run(args: &[String]) -> Result<i32> {
    let (file, filters) = parse_filters(args)?;
    let reader = BufReader::new(File::open(Path::new(&file))?);
    let mut hits = 0_u64;
    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let row: Value = serde_json::from_str(&line)
            .map_err(|error| Error::invalid(format!("bad JSONL line: {error}")))?;
        let haystack = searchable(&row);
        if matches(&row, &filters, &haystack) {
            show(&row);
            hits += 1;
        }
    }
    println!("{hits} matches");
    Ok(0)
}
