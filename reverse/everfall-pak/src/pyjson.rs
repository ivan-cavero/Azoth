//! Python-compatible JSON values and serialization.
//!
//! The tracked records and the LyShine preview are compared by bytes against
//! Python's `json.dumps`. Python keeps dictionary insertion order, prints
//! floats with `repr`, and optionally escapes non-ASCII as `\uXXXX`.

#![expect(
    clippy::cast_possible_wrap,
    clippy::doc_markdown,
    clippy::fn_params_excessive_bools,
    clippy::too_many_lines,
    reason = "Python json.dumps formatting options and bounded indent arithmetic"
)]

use std::fmt::Write as _;

/// A JSON value whose object entries stay in Python dictionary order.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Json {
    /// JSON `null`.
    Null,
    /// JSON `true` / `false`.
    Bool(bool),
    /// A signed integer.
    Int(i64),
    /// An unsigned integer (entity ids).
    UInt(u64),
    /// A floating-point number.
    Float(f64),
    /// A string.
    Str(String),
    /// An array.
    Array(Vec<Json>),
    /// An ordered object.
    Object(Vec<(String, Json)>),
}

impl Json {
    /// An ordered object from static keys.
    pub(crate) fn object(entries: Vec<(&str, Json)>) -> Self {
        Self::Object(
            entries
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value))
                .collect(),
        )
    }

    /// Look up an object member.
    pub(crate) fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Self::Object(entries) => entries
                .iter()
                .find_map(|(name, value)| (name == key).then_some(value)),
            _ => None,
        }
    }

    /// Read an integer member as an unsigned count.
    pub(crate) fn as_u64(&self) -> Option<u64> {
        match self {
            Self::UInt(number) => Some(*number),
            Self::Int(number) => u64::try_from(*number).ok(),
            _ => None,
        }
    }

    /// Set an object member, keeping an existing member's position.
    pub(crate) fn set(&mut self, key: &str, value: Json) {
        if let Self::Object(entries) = self {
            if let Some((_, slot)) = entries.iter_mut().find(|(name, _)| name == key) {
                *slot = value;
            } else {
                entries.push((key.to_owned(), value));
            }
        }
    }
}

impl From<&str> for Json {
    fn from(value: &str) -> Self {
        Self::Str(value.to_owned())
    }
}

impl From<String> for Json {
    fn from(value: String) -> Self {
        Self::Str(value)
    }
}

impl From<bool> for Json {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i64> for Json {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<i32> for Json {
    fn from(value: i32) -> Self {
        Self::Int(value.into())
    }
}

impl From<u64> for Json {
    fn from(value: u64) -> Self {
        Self::UInt(value)
    }
}

impl From<u32> for Json {
    fn from(value: u32) -> Self {
        Self::UInt(value.into())
    }
}

impl From<usize> for Json {
    fn from(value: usize) -> Self {
        Self::UInt(value as u64)
    }
}

impl From<f64> for Json {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}

impl<T: Into<Json>> From<Option<T>> for Json {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}

fn big_mul_small(limbs: &mut Vec<u32>, multiplier: u32) {
    let mut carry = 0u64;
    for limb in limbs.iter_mut() {
        let value = u64::from(*limb) * u64::from(multiplier) + carry;
        *limb = (value % 1_000_000_000) as u32;
        carry = value / 1_000_000_000;
    }
    while carry > 0 {
        limbs.push((carry % 1_000_000_000) as u32);
        carry /= 1_000_000_000;
    }
}

fn exact_decimal(value: f64) -> (String, i32) {
    let bits = value.to_bits();
    let exp_bits = ((bits >> 52) & 0x7ff) as i32;
    let fraction = bits & ((1u64 << 52) - 1);
    let (mantissa, e2) = if exp_bits == 0 {
        (fraction, -1074i32)
    } else {
        (fraction | (1u64 << 52), exp_bits - 1023 - 52)
    };
    let mut limbs: Vec<u32> = Vec::new();
    let mut rest = mantissa;
    while rest > 0 {
        limbs.push((rest % 1_000_000_000) as u32);
        rest /= 1_000_000_000;
    }
    if limbs.is_empty() {
        limbs.push(0);
    }
    let mut scale;
    if e2 >= 0 {
        for _ in 0..e2 {
            big_mul_small(&mut limbs, 2);
        }
        scale = e2;
    } else {
        let k = -e2;
        for _ in 0..k {
            big_mul_small(&mut limbs, 5);
        }
        scale = -k;
    }
    let mut text = String::new();
    for index in (0..limbs.len()).rev() {
        if index == limbs.len() - 1 {
            let _ = write!(text, "{}", limbs[index]);
        } else {
            let _ = write!(text, "{:09}", limbs[index]);
        }
    }
    let trimmed = text.trim_end_matches('0').len();
    let zeros = text.len() - trimmed;
    text.truncate(trimmed.max(1));
    scale += zeros as i32;
    (text, scale)
}

/// Python repr(float): shortest round-trip digits rounded half-to-even, with
/// Python fixed/scientific threshold (exponent < -4 or >= 16 is scientific,
/// scientific exponents carry a sign and at least two digits).
pub(crate) fn repr_float(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_owned();
    }
    if value.is_infinite() {
        return if value.is_sign_negative() {
            "-inf".to_owned()
        } else {
            "inf".to_owned()
        };
    }
    if value == 0.0 {
        return if value.is_sign_negative() {
            "-0.0".to_owned()
        } else {
            "0.0".to_owned()
        };
    }
    let negative = value.is_sign_negative();
    let (exact, scale) = exact_decimal(value.abs());
    let bytes = exact.as_bytes();
    let first_exp = bytes.len() as i32 - 1 + scale;
    let limit = bytes.len().min(17);
    let mut chosen_digits = String::new();
    let mut chosen_exp = first_exp;
    for precision in 1..=limit {
        let mut digits = bytes[..precision].to_vec();
        let next = bytes.get(precision).copied();
        let round_up = match next {
            None => false,
            Some(byte) if byte > b'5' => true,
            Some(byte) if byte < b'5' => false,
            Some(_) => {
                if bytes[precision + 1..].iter().any(|&byte| byte != b'0') {
                    true
                } else {
                    (digits[precision - 1] - b'0') % 2 == 1
                }
            }
        };
        let mut exp = first_exp;
        if round_up {
            let mut index = precision;
            let mut carry = true;
            while index > 0 && carry {
                index -= 1;
                if digits[index] == b'9' {
                    digits[index] = b'0';
                } else {
                    digits[index] += 1;
                    carry = false;
                }
            }
            if carry {
                digits.insert(0, b'1');
                digits.truncate(precision);
                exp += 1;
            }
        }
        let text: String = digits.iter().map(|&byte| char::from(byte)).collect();
        let mut probe = String::new();
        probe.push(char::from(digits[0]));
        if precision > 1 {
            probe.push('.');
            probe.push_str(&text[1..]);
        }
        probe.push('e');
        let _ = write!(probe, "{exp}");
        if probe.parse::<f64>().ok() == Some(value.abs()) {
            chosen_digits = text;
            chosen_exp = exp;
            break;
        }
    }
    if chosen_digits.is_empty() {
        chosen_digits = exact;
        chosen_exp = first_exp;
    }
    let precision = chosen_digits.len();
    let exp = chosen_exp;
    let body = if !(-4..16).contains(&exp) {
        let mantissa = if precision == 1 {
            chosen_digits.clone()
        } else {
            format!("{}.{}", &chosen_digits[..1], &chosen_digits[1..])
        };
        if exp >= 0 {
            format!("{mantissa}e+{exp:02}")
        } else {
            format!("{mantissa}e-{:02}", -exp)
        }
    } else if exp >= precision as i32 - 1 {
        format!(
            "{chosen_digits}{}.0",
            "0".repeat((exp - (precision as i32 - 1)) as usize)
        )
    } else if exp >= 0 {
        format!(
            "{}.{}",
            &chosen_digits[..=exp as usize],
            &chosen_digits[exp as usize + 1..]
        )
    } else {
        format!("0.{}{chosen_digits}", "0".repeat((-exp - 1) as usize))
    };
    if negative { format!("-{body}") } else { body }
}

/// Python `json.dumps` float spelling (allows `NaN` and `Infinity`).
pub(crate) fn json_float(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value.is_infinite() {
        return if value.is_sign_negative() {
            "-Infinity".to_owned()
        } else {
            "Infinity".to_owned()
        };
    }
    repr_float(value)
}

fn escape_string(out: &mut String, value: &str, ensure_ascii: bool) {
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
            _ => {
                let code = ch as u32;
                if code < 0x20 {
                    let _ = write!(out, "\\u{code:04x}");
                } else if ensure_ascii && code > 0x7f {
                    if code <= 0xffff {
                        let _ = write!(out, "\\u{code:04x}");
                    } else {
                        let value = code - 0x10000;
                        let high = 0xd800 + (value >> 10);
                        let low = 0xdc00 + (value & 0x3ff);
                        let _ = write!(out, "\\u{high:04x}\\u{low:04x}");
                    }
                } else {
                    out.push(ch);
                }
            }
        }
    }
    out.push('"');
}

fn write_compact(out: &mut String, value: &Json, ensure_ascii: bool) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(true) => out.push_str("true"),
        Json::Bool(false) => out.push_str("false"),
        Json::Int(number) => {
            let _ = write!(out, "{number}");
        }
        Json::UInt(number) => {
            let _ = write!(out, "{number}");
        }
        Json::Float(number) => out.push_str(&json_float(*number)),
        Json::Str(text) => escape_string(out, text, ensure_ascii),
        Json::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                write_compact(out, item, ensure_ascii);
            }
            out.push(']');
        }
        Json::Object(entries) => {
            out.push('{');
            for (index, (key, item)) in entries.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                escape_string(out, key, ensure_ascii);
                out.push_str(": ");
                write_compact(out, item, ensure_ascii);
            }
            out.push('}');
        }
    }
}

fn write_indent(out: &mut String, value: &Json, ensure_ascii: bool, indent: usize, level: usize) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(true) => out.push_str("true"),
        Json::Bool(false) => out.push_str("false"),
        Json::Int(number) => {
            let _ = write!(out, "{number}");
        }
        Json::UInt(number) => {
            let _ = write!(out, "{number}");
        }
        Json::Float(number) => out.push_str(&json_float(*number)),
        Json::Str(text) => escape_string(out, text, ensure_ascii),
        Json::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push_str("[\n");
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push_str(",\n");
                }
                for _ in 0..indent * (level + 1) {
                    out.push(' ');
                }
                write_indent(out, item, ensure_ascii, indent, level + 1);
            }
            out.push('\n');
            for _ in 0..indent * level {
                out.push(' ');
            }
            out.push(']');
        }
        Json::Object(entries) => {
            if entries.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push_str("{\n");
            for (index, (key, item)) in entries.iter().enumerate() {
                if index > 0 {
                    out.push_str(",\n");
                }
                for _ in 0..indent * (level + 1) {
                    out.push(' ');
                }
                escape_string(out, key, ensure_ascii);
                out.push_str(": ");
                write_indent(out, item, ensure_ascii, indent, level + 1);
            }
            out.push('\n');
            for _ in 0..indent * level {
                out.push(' ');
            }
            out.push('}');
        }
    }
}

/// Python `json.dumps(value, ensure_ascii=...)` with default separators.
pub(crate) fn dumps_compact(value: &Json, ensure_ascii: bool) -> String {
    let mut out = String::new();
    write_compact(&mut out, value, ensure_ascii);
    out
}

/// Python `json.dumps(value, indent=indent, ensure_ascii=...)`.
pub(crate) fn dumps_indent(value: &Json, indent: usize, ensure_ascii: bool) -> String {
    let mut out = String::new();
    write_indent(&mut out, value, ensure_ascii, indent, 0);
    out
}
