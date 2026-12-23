//! ETag helpers: computed once per body, compared on each request.

use sha2::{Digest, Sha256};

/// `"<first 32 hex of sha256(body)>"`.
pub(crate) fn etag_for(body: &[u8]) -> String {
    let digest = Sha256::digest(body);
    let hex = hex_lower(&digest);
    format!("\"{}\"", &hex[..32])
}

/// Python's loose match: whitespace-trimmed, `*` or the ETag substring.
pub(crate) fn matches_if_none_match(inm: Option<&str>, etag: &str) -> bool {
    let Some(value) = inm else { return false };
    let value = value.trim();
    if value.is_empty() {
        return false;
    }
    value == "*" || value.contains(etag)
}

/// Lowercase hex of SHA-256(body).
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    hex_lower(&Sha256::digest(bytes))
}

/// Lowercase hex.
pub(crate) fn hex_lower(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}
