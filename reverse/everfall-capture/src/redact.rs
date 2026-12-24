//! Redaction of Steam tickets and AWS access key ids, with the Python kit's rules.

fn is_hex(byte: u8) -> bool {
    byte.is_ascii_hexdigit()
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

/// Replace Steam tickets (`steam|16+ hex`) and AWS key ids (ASIA/AKIA + 16).
#[must_use]
pub(crate) fn redact(text: &str) -> String {
    let tickets = redact_tickets(text);
    redact_aws_keys(&tickets)
}

fn redact_tickets(text: &str) -> String {
    const NEEDLE: &str = "steam|";
    const REPLACE_FROM: usize = 6;
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;
    while cursor < text.len() {
        let Some(rel) = text[cursor..].find(NEEDLE) else {
            out.push_str(&text[cursor..]);
            break;
        };
        let start = cursor + rel;
        let hex_start = start + REPLACE_FROM;
        let mut hex_end = hex_start;
        while hex_end < bytes.len() && is_hex(bytes[hex_end]) {
            hex_end += 1;
        }
        let hex_len = hex_end - hex_start;
        if hex_len >= 16 {
            use std::fmt::Write as _;
            out.push_str(&text[cursor..start]);
            let _ = write!(out, "steam|<redacted len={}>", REPLACE_FROM + hex_len);
            cursor = hex_end;
        } else {
            out.push_str(&text[cursor..hex_start]);
            cursor = hex_start;
        }
    }
    out
}

fn redact_aws_keys(text: &str) -> String {
    const PREFIXES: [&str; 2] = ["ASIA", "AKIA"];
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;
    while cursor < text.len() {
        let mut next: Option<(usize, &str)> = None;
        for prefix in PREFIXES {
            if let Some(rel) = text[cursor..].find(prefix) {
                let start = cursor + rel;
                if next.is_none_or(|(pos, _)| start < pos) {
                    next = Some((start, prefix));
                }
            }
        }
        let Some((start, prefix)) = next else {
            out.push_str(&text[cursor..]);
            break;
        };
        let boundary_ok = start == 0
            || text[..start]
                .chars()
                .next_back()
                .is_none_or(|c| !is_word_char(c));
        let body_start = start + prefix.len();
        let body_ok = boundary_ok
            && body_start + 16 <= bytes.len()
            && bytes[body_start..body_start + 16]
                .iter()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
        let after_ok = body_ok
            && (body_start + 16 == bytes.len()
                || text[body_start + 16..]
                    .chars()
                    .next()
                    .is_none_or(|c| !is_word_char(c)));
        if after_ok {
            out.push_str(&text[cursor..start]);
            out.push_str("ASIA<redacted>");
            cursor = body_start + 16;
        } else {
            out.push_str(&text[cursor..=start]);
            cursor = start + 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_ticket_keeps_only_its_length() {
        let ticket = format!("steam|{}", "a1".repeat(10));
        let line = format!("ticket={ticket} next");
        let red = redact(&line);
        assert_eq!(
            red, "ticket=steam|<redacted len=26> next",
            "the hex ticket must be gone"
        );
        assert!(!red.contains(&ticket));
    }

    #[test]
    fn short_steam_like_text_is_kept() {
        assert_eq!(redact("steam|abcd"), "steam|abcd");
    }

    #[test]
    fn aws_key_ids_become_one_placeholder() {
        let first_key = "ASIAABCDEFGHIJKLMNOP";
        let other_key = concat!("AKIA", "1234567890ABCDEF");
        let red = redact(&format!("key {first_key} and {other_key} end"));
        assert_eq!(red, "key ASIA<redacted> and ASIA<redacted> end");
        assert!(!red.contains(first_key));
        assert!(!red.contains(other_key));
    }

    #[test]
    fn aws_key_needs_word_boundaries_and_16_chars() {
        assert_eq!(redact("XASIAABCDEFGHIJKLMNOP"), "XASIAABCDEFGHIJKLMNOP");
        assert_eq!(redact("ASIAABCDEFGHIJKLMNOPQ"), "ASIAABCDEFGHIJKLMNOPQ");
        assert_eq!(redact("ASIAABCDEFGHIJKLMNO"), "ASIAABCDEFGHIJKLMNO");
    }
}
