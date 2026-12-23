//! JSON bytes as Python's `json.dumps` plus `Path.write_text` produced them, so
//! the tracked records do not change when the generator does.

use std::fmt::Write;

use serde::Serialize;
use serde_json::ser::{PrettyFormatter, Serializer};

use crate::error::{Error, Result};

/// The line ending of a text file on this system.
const NEWLINE: &str = if cfg!(windows) { "\r\n" } else { "\n" };

/// Pretty JSON with `indent` spaces, ASCII only, ending in one newline.
pub(crate) fn render(value: &impl Serialize, indent: usize) -> Result<Vec<u8>> {
    let pad = vec![b' '; indent];
    let mut out = Vec::new();
    value.serialize(&mut Serializer::with_formatter(
        &mut out,
        PrettyFormatter::with_indent(&pad),
    ))?;
    let text = String::from_utf8(out).map_err(|_| Error::new("JSON was not UTF-8"))?;
    let mut ascii = String::with_capacity(text.len() + text.len() / 16);
    for c in text.chars() {
        match c {
            // Only string contents can hold a raw newline-free non-ASCII character.
            '\n' => ascii.push_str(NEWLINE),
            ' '..='~' => ascii.push(c),
            _ => {
                let mut units = [0_u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    // Writing to a `String` cannot fail.
                    let _ = write!(ascii, "\\u{unit:04x}");
                }
            }
        }
    }
    ascii.push_str(NEWLINE);
    Ok(ascii.into_bytes())
}

/// Serialize `(key, value)` pairs as an object, keeping their order.
pub(crate) fn pairs<S, K, V>(
    entries: &[(K, V)],
    serializer: S,
) -> std::result::Result<S::Ok, S::Error>
where
    S: serde::Serializer,
    K: Serialize,
    V: Serialize,
{
    serializer.collect_map(entries.iter().map(|(k, v)| (k, v)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_python_escaping_and_indentation() {
        let value = serde_json::json!({"a": "é\u{7f}\u{1f600}\n", "b": [], "c": [1]});
        let text = String::from_utf8(render(&value, 1).expect("renders")).expect("ascii");
        let want =
            "{\n \"a\": \"\\u00e9\\u007f\\ud83d\\ude00\\n\",\n \"b\": [],\n \"c\": [\n  1\n ]\n}\n";
        assert_eq!(text, want.replace('\n', NEWLINE));
    }
}
