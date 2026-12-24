//! JSON values written exactly like Python's `json.dumps`.
//!
//! The Python kit wrote `indent=2` files with CRLF and one-line JSONL with
//! `", "` / `": "` separators. Ordered objects keep the Python dict field order so
//! existing sessions and golden diffs stay readable.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use crate::error::{Error, Result};

/// A JSON value whose object fields keep insertion order.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PyJson {
    Null,
    Bool(bool),
    Int(i64),
    UInt(u64),
    Float(f64),
    Str(String),
    Array(Vec<PyJson>),
    Object(Vec<(String, PyJson)>),
}

/// Build an ordered JSON object.
macro_rules! object {
    ($($k:expr => $v:expr),* $(,)?) => {
        $crate::json::PyJson::Object(vec![$(($k.to_string(), $v.into())),*])
    };
}
pub(crate) use object;

impl From<&str> for PyJson {
    fn from(value: &str) -> Self {
        Self::Str(value.to_string())
    }
}

impl From<String> for PyJson {
    fn from(value: String) -> Self {
        Self::Str(value)
    }
}

impl From<bool> for PyJson {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i64> for PyJson {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<u64> for PyJson {
    fn from(value: u64) -> Self {
        Self::UInt(value)
    }
}

impl From<usize> for PyJson {
    fn from(value: usize) -> Self {
        Self::UInt(value as u64)
    }
}

impl From<u32> for PyJson {
    fn from(value: u32) -> Self {
        Self::UInt(u64::from(value))
    }
}

impl From<f64> for PyJson {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}

impl From<Option<String>> for PyJson {
    fn from(value: Option<String>) -> Self {
        value.map_or(Self::Null, Self::Str)
    }
}

impl PyJson {
    /// Convert a parsed input value; only used for config scalars and channelName.
    #[must_use]
    pub(crate) fn from_value(value: &serde_json::Value) -> Self {
        match value {
            serde_json::Value::Null => Self::Null,
            serde_json::Value::Bool(b) => Self::Bool(*b),
            serde_json::Value::Number(n) => {
                if let Some(v) = n.as_i64() {
                    Self::Int(v)
                } else if let Some(v) = n.as_u64() {
                    Self::UInt(v)
                } else {
                    Self::Float(n.as_f64().unwrap_or_default())
                }
            }
            serde_json::Value::String(s) => Self::Str(s.clone()),
            serde_json::Value::Array(a) => Self::Array(a.iter().map(Self::from_value).collect()),
            serde_json::Value::Object(o) => Self::Object(
                o.iter()
                    .map(|(k, v)| (k.clone(), Self::from_value(v)))
                    .collect(),
            ),
        }
    }

    /// Python `json.dumps(obj, ensure_ascii=False)`.
    #[must_use]
    pub(crate) fn to_compact(&self) -> String {
        let mut out = String::new();
        self.write_compact(&mut out);
        out
    }

    /// Python `json.dumps(obj, indent=2, ensure_ascii=False)`.
    #[must_use]
    pub(crate) fn to_pretty(&self) -> String {
        let mut out = String::new();
        self.write_pretty(&mut out, 0);
        out
    }

    fn write_compact(&self, out: &mut String) {
        use std::fmt::Write as _;
        match self {
            Self::Null => out.push_str("null"),
            Self::Bool(true) => out.push_str("true"),
            Self::Bool(false) => out.push_str("false"),
            Self::Int(v) => {
                let _ = write!(out, "{v}");
            }
            Self::UInt(v) => {
                let _ = write!(out, "{v}");
            }
            Self::Float(v) => out.push_str(&format_float(*v)),
            Self::Str(s) => write_json_string(s, out),
            Self::Array(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    item.write_compact(out);
                }
                out.push(']');
            }
            Self::Object(pairs) => {
                out.push('{');
                for (i, (key, value)) in pairs.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    write_json_string(key, out);
                    out.push_str(": ");
                    value.write_compact(out);
                }
                out.push('}');
            }
        }
    }

    fn write_pretty(&self, out: &mut String, indent: usize) {
        match self {
            Self::Null
            | Self::Bool(_)
            | Self::Int(_)
            | Self::UInt(_)
            | Self::Float(_)
            | Self::Str(_) => self.write_compact(out),
            Self::Array(items) => {
                if items.is_empty() {
                    out.push_str("[]");
                    return;
                }
                out.push_str("[\n");
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push_str(",\n");
                    }
                    push_spaces(out, indent + 2);
                    item.write_pretty(out, indent + 2);
                }
                out.push('\n');
                push_spaces(out, indent);
                out.push(']');
            }
            Self::Object(pairs) => {
                if pairs.is_empty() {
                    out.push_str("{}");
                    return;
                }
                out.push_str("{\n");
                for (i, (key, value)) in pairs.iter().enumerate() {
                    if i > 0 {
                        out.push_str(",\n");
                    }
                    push_spaces(out, indent + 2);
                    write_json_string(key, out);
                    out.push_str(": ");
                    value.write_pretty(out, indent + 2);
                }
                out.push('\n');
                push_spaces(out, indent);
                out.push('}');
            }
        }
    }
}

fn push_spaces(out: &mut String, count: usize) {
    out.extend(std::iter::repeat_n(' ', count));
}

fn format_float(value: f64) -> String {
    let mut s = format!("{value}");
    if !s.contains(['.', 'e', 'E', 'n', 'N']) {
        s.push_str(".0");
    }
    s
}

fn write_json_string(value: &str, out: &mut String) {
    use std::fmt::Write as _;
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn ensure_parent(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    Ok(())
}

/// Write a JSON file with Python `write_json` formatting (indent 2, CRLF, final newline).
pub(crate) fn write_json(path: &Path, value: &PyJson) -> Result<()> {
    write_text_py(path, &format!("{}\n", value.to_pretty()))
}

/// Append one compact JSON object line with Python `json.dumps` separators (CRLF).
pub(crate) fn append_jsonl(path: &Path, value: &PyJson) -> Result<()> {
    append_line(path, &value.to_compact())
}

/// Append one text line ending in CRLF, creating parent folders.
pub(crate) fn append_line(path: &Path, line: &str) -> Result<()> {
    ensure_parent(path)?;
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    file.write_all(line.as_bytes())?;
    file.write_all(b"\r\n")?;
    file.flush()?;
    Ok(())
}

/// Write text the way Python `Path.write_text` did on Windows (LF becomes CRLF).
pub(crate) fn write_text_py(path: &Path, text: &str) -> Result<()> {
    ensure_parent(path)?;
    let mut bytes = Vec::with_capacity(text.len() + text.len() / 16);
    for byte in text.bytes() {
        if byte == b'\n' {
            bytes.push(b'\r');
        }
        bytes.push(byte);
    }
    fs::write(path, bytes)?;
    Ok(())
}

/// Read a text file as UTF-8 with replacement, like Python `errors="replace"`.
pub(crate) fn read_text_lossy(path: &Path) -> Result<String> {
    let bytes = fs::read(path)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Parse a JSON file.
pub(crate) fn read_json(path: &Path) -> Result<serde_json::Value> {
    let text = read_text_lossy(path)?;
    serde_json::from_str(&text).map_err(Error::from)
}

/// Python `str.splitlines()` for the line endings a log can contain.
#[must_use]
pub(crate) fn split_lines_py(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                lines.push(std::mem::take(&mut current));
            }
            '\n' => lines.push(std::mem::take(&mut current)),
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_and_pretty_match_python_spacing() {
        let value = object! {
            "kind" => "state",
            "from" => "InGame",
            "to" => "Disconnected",
            "n" => 2u64,
            "ok" => true,
            "none" => PyJson::Null,
            "list" => PyJson::Array(vec!["a".into(), "b".into()]),
        };
        assert_eq!(
            value.to_compact(),
            r#"{"kind": "state", "from": "InGame", "to": "Disconnected", "n": 2, "ok": true, "none": null, "list": ["a", "b"]}"#
        );
        assert_eq!(
            value.to_pretty(),
            "{\n  \"kind\": \"state\",\n  \"from\": \"InGame\",\n  \"to\": \"Disconnected\",\n  \"n\": 2,\n  \"ok\": true,\n  \"none\": null,\n  \"list\": [\n    \"a\",\n    \"b\"\n  ]\n}"
        );
    }

    #[test]
    fn strings_escape_like_python() {
        let value = PyJson::Str("a\"b\\c\n\u{0001}é".to_string());
        assert_eq!(value.to_compact(), "\"a\\\"b\\\\c\\n\\u0001é\"");
    }
}
