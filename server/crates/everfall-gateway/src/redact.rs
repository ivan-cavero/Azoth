//! Redaction for local capture files and logs.
//!
//! Traffic and discovery logs are local but contain session credentials
//! (headers, token responses, Omni credentials, queue tickets). Only the
//! values are replaced; keys and JSON shapes stay so schema generators work.

use serde_json::Value;

const REDACTED: &str = "<redacted>";

/// Header names whose values are session credentials.
pub(crate) fn is_sensitive_header(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "authorization"
            | "x-nw-auth"
            | "x-amz-security-token"
            | "cookie"
            | "proxy-authorization"
            | "x-amz-signature"
    )
}

/// Sensitive JSON keys: tokens, secrets, credentials, tickets and signatures.
pub(crate) fn is_sensitive_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    lower.contains("token")
        || lower.contains("secret")
        || lower.contains("password")
        || lower.contains("credential")
        || matches!(
            lower.as_str(),
            "authorization" | "ticketid" | "ticket" | "signature" | "accesskeyid" | "x-nw-auth"
        )
}

/// Replace scalar values of sensitive keys in place, recursing into containers.
pub(crate) fn redact_json(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, child) in map.iter_mut() {
                if is_sensitive_key(key) && !child.is_object() && !child.is_array() {
                    *child = Value::String(REDACTED.to_owned());
                } else {
                    redact_json(child);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                redact_json(item);
            }
        }
        _ => {}
    }
}

/// Redact the issued-ticket segment of the queue refresh path.
pub(crate) fn redact_path(path: &str) -> String {
    let needle = "/queue/v2/";
    let mut out = String::with_capacity(path.len());
    let mut cursor = 0;
    loop {
        let Some(relative) = path[cursor..].find(needle) else {
            out.push_str(&path[cursor..]);
            break;
        };
        let seg_start = cursor + relative + needle.len();
        let Some(slash_rel) = path[seg_start..].find('/') else {
            out.push_str(&path[cursor..]);
            break;
        };
        let slash = seg_start + slash_rel;
        let segment = &path[seg_start..slash];
        let tail = &path[slash + 1..];
        let next_is_jwt = tail == "jwt" || tail.starts_with("jwt/") || tail.starts_with("jwt?");
        if !segment.is_empty() && segment != "jwt" && next_is_jwt {
            out.push_str(&path[cursor..seg_start]);
            out.push_str("<redacted>/");
        } else {
            out.push_str(&path[cursor..=slash]);
        }
        cursor = slash + 1;
    }
    out
}

/// Redact tokens embedded in a plain-text body (JWT-looking strings).
pub(crate) fn redact_text_tokens(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-' || bytes[i] == b'_' {
            let start = i;
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric()
                    || bytes[i] == b'-'
                    || bytes[i] == b'_'
                    || bytes[i] == b'.')
            {
                i += 1;
            }
            let run = &text[start..i];
            let dots = run.split('.').count() - 1;
            if dots >= 2
                && run.len() >= 40
                && run.split('.').next().is_some_and(|p| p.starts_with("eyJ"))
            {
                out.push_str(REDACTED);
            } else {
                out.push_str(run);
            }
        } else {
            let ch = text[i..].chars().next().unwrap_or('\0');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}
