//! The small header at the top of a Markdown record.

use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

/// Splits a record into its typed header and its body.
///
/// Values are plain text or `[a, b]`. An empty value counts as absent.
pub(crate) fn parse<T: DeserializeOwned>(text: &str) -> Result<(T, String), String> {
    let text = text.replace("\r\n", "\n");
    let rest = text.strip_prefix("---\n").ok_or("no front matter")?;
    let (header, body) = rest
        .split_once("\n---\n")
        .ok_or("front matter is not closed")?;

    let mut fields = Map::new();
    for line in header.lines() {
        let (key, value) = line
            .split_once(':')
            .ok_or_else(|| format!("bad front matter line: {line}"))?;
        let key = key.trim();
        if fields.insert(key.to_owned(), read(value.trim())).is_some() {
            return Err(format!("{key} appears twice"));
        }
    }
    let record =
        serde_json::from_value(Value::Object(fields)).map_err(|error| error.to_string())?;
    Ok((record, body.to_owned()))
}

fn read(value: &str) -> Value {
    if value.is_empty() {
        return Value::Null;
    }
    let list = value
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'));
    match list {
        Some(items) => items
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .collect(),
        None => Value::from(value),
    }
}
