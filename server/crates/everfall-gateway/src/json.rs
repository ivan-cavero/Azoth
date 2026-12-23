//! Python-compatible JSON rendering.
//!
//! The client sees bodies produced by Python's `json.dumps` with its default
//! separators (`, ` and `: `), `ensure_ascii=True` and insertion-order keys.
//! serde_json preserves key order with `preserve_order`; this module only
//! formats a `Value` the way Python would.

use serde_json::Value;

#[derive(Debug, Clone, Copy)]
pub(crate) struct DumpOptions {
    pub(crate) ensure_ascii: bool,
    pub(crate) indent: Option<usize>,
    pub(crate) compact: bool,
}

impl DumpOptions {
    pub(crate) const fn python_default() -> Self {
        Self {
            ensure_ascii: true,
            indent: None,
            compact: false,
        }
    }

    pub(crate) const fn python_indent(level: usize) -> Self {
        Self {
            ensure_ascii: true,
            indent: Some(level),
            compact: false,
        }
    }

    pub(crate) const fn python_indent_utf8(level: usize) -> Self {
        Self {
            ensure_ascii: false,
            indent: Some(level),
            compact: false,
        }
    }

    pub(crate) const fn compact_ascii() -> Self {
        Self {
            ensure_ascii: true,
            indent: None,
            compact: true,
        }
    }
}

/// `json.dumps(value)` with Python's defaults.
pub(crate) fn dumps(value: &Value) -> String {
    dumps_with(value, DumpOptions::python_default())
}

/// `json.dumps(value, ensure_ascii=False)` with Python's default separators.
pub(crate) fn dumps_utf8(value: &Value) -> String {
    dumps_with(
        value,
        DumpOptions {
            ensure_ascii: false,
            indent: None,
            compact: false,
        },
    )
}

/// `json.dumps(value, indent=level)` (ensure_ascii=True).
pub(crate) fn dumps_indent(value: &Value, level: usize) -> String {
    dumps_with(value, DumpOptions::python_indent(level))
}

/// `json.dumps(value, indent=level, ensure_ascii=False)`.
pub(crate) fn dumps_indent_utf8(value: &Value, level: usize) -> String {
    dumps_with(value, DumpOptions::python_indent_utf8(level))
}

/// `json.dumps(value, separators=(",", ":"))`.
pub(crate) fn dumps_compact(value: &Value) -> String {
    dumps_with(value, DumpOptions::compact_ascii())
}

pub(crate) fn dumps_with(value: &Value, options: DumpOptions) -> String {
    let mut out = String::new();
    write_value(&mut out, value, options, 0);
    out
}

/// Parse UTF-8 JSON. `null` is returned as `Some(Value::Null)`; callers that
/// mirror Python's `value is not None` handle it.
pub(crate) fn parse_bytes(bytes: &[u8]) -> Option<Value> {
    let text = std::str::from_utf8(bytes).ok()?;
    serde_json::from_str(text).ok()
}

fn write_value(out: &mut String, value: &Value, options: DumpOptions, depth: usize) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(number) => out.push_str(&python_number(number)),
        Value::String(text) => write_string(
            out,
            text,
            if options.ensure_ascii {
                StringMode::EscapeAscii
            } else {
                StringMode::Unicode
            },
        ),
        Value::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            if options.indent.is_some() {
                out.push_str("[\n");
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        out.push_str(",\n");
                    }
                    indent(out, options.indent.unwrap_or(0), depth + 1);
                    write_value(out, item, options, depth + 1);
                }
                out.push('\n');
                indent(out, options.indent.unwrap_or(0), depth);
                out.push(']');
            } else {
                out.push('[');
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        out.push_str(if options.compact { "," } else { ", " });
                    }
                    write_value(out, item, options, depth);
                }
                out.push(']');
            }
        }
        Value::Object(map) => {
            if map.is_empty() {
                out.push_str("{}");
                return;
            }
            if options.indent.is_some() {
                out.push_str("{\n");
                for (index, (key, item)) in map.iter().enumerate() {
                    if index > 0 {
                        out.push_str(",\n");
                    }
                    indent(out, options.indent.unwrap_or(0), depth + 1);
                    write_string(
                        out,
                        key,
                        if options.ensure_ascii {
                            StringMode::EscapeAscii
                        } else {
                            StringMode::Unicode
                        },
                    );
                    out.push_str(": ");
                    write_value(out, item, options, depth + 1);
                }
                out.push('\n');
                indent(out, options.indent.unwrap_or(0), depth);
                out.push('}');
            } else {
                out.push('{');
                for (index, (key, item)) in map.iter().enumerate() {
                    if index > 0 {
                        out.push_str(if options.compact { "," } else { ", " });
                    }
                    write_string(
                        out,
                        key,
                        if options.ensure_ascii {
                            StringMode::EscapeAscii
                        } else {
                            StringMode::Unicode
                        },
                    );
                    out.push_str(if options.compact { ":" } else { ": " });
                    write_value(out, item, options, depth);
                }
                out.push('}');
            }
        }
    }
}

fn indent(out: &mut String, level: usize, depth: usize) {
    for _ in 0..level.saturating_mul(depth) {
        out.push(' ');
    }
}

#[derive(Debug, Clone, Copy)]
enum StringMode {
    EscapeAscii,
    Unicode,
}

fn write_string(out: &mut String, text: &str, mode: StringMode) {
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20
                || (matches!(mode, StringMode::EscapeAscii) && (c as u32) > 0x7e) =>
            {
                let code = c as u32;
                if code <= 0xffff {
                    push_u_escape(out, code);
                } else {
                    let adjusted = code - 0x1_0000;
                    push_u_escape(out, 0xd800 + (adjusted >> 10));
                    push_u_escape(out, 0xdc00 + (adjusted & 0x3ff));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_u_escape(out: &mut String, code: u32) {
    use std::fmt::Write as _;
    let _ = write!(out, "\\u{code:04x}");
}

fn python_number(number: &serde_json::Number) -> String {
    if let Some(value) = number.as_i64() {
        return value.to_string();
    }
    if let Some(value) = number.as_u64() {
        return value.to_string();
    }
    let value = number.as_f64().unwrap_or(0.0);
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value.is_infinite() {
        return if value.is_sign_positive() {
            "Infinity"
        } else {
            "-Infinity"
        }
        .to_owned();
    }
    if value == 0.0 {
        return if value.is_sign_negative() {
            "-0.0"
        } else {
            "0.0"
        }
        .to_owned();
    }
    let mut rendered = format!("{value}");
    if !rendered.contains(['.', 'e', 'E']) {
        rendered.push_str(".0");
    }
    rendered
}
