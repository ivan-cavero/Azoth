//! Discovery: dump unknown paths (best-effort, capped) and answer 404 JSON.
//!
//! Purpose: when the client advances past channel/CMS (Omni -> queue -> REP),
//! we see the next JSON in the clear and can freeze a schema for it.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{Map, Value};

use crate::etag::hex_lower;
use crate::http::Headers;
use crate::json;
use crate::redact;
use crate::timefmt::utc_compact_now;

pub(crate) const MAX_FILES: u64 = 200;

#[derive(Debug)]
pub(crate) struct DiscoveryLog {
    directory: PathBuf,
    count: Mutex<u64>,
}

fn truncate_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

impl DiscoveryLog {
    pub(crate) fn new(directory: &Path) -> Self {
        Self {
            directory: directory.to_path_buf(),
            count: Mutex::new(0),
        }
    }

    pub(crate) fn dump(&self, method: &str, path: &str, headers: &Headers, body: &[u8]) -> u64 {
        let n = {
            let mut count = self
                .count
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *count += 1;
            *count
        };
        if n > MAX_FILES {
            return n;
        }
        let _ = fs::create_dir_all(&self.directory);
        let ts = utc_compact_now();
        let fp = self.directory.join(format!("{ts}-{n:04}.json"));
        let mut entry = Map::new();
        entry.insert("n".to_owned(), Value::from(n));
        entry.insert("ts".to_owned(), Value::from(ts.clone()));
        entry.insert("method".to_owned(), Value::from(method));
        entry.insert("path".to_owned(), Value::from(redact::redact_path(path)));
        let mut clean_headers = Map::new();
        for (name, value) in headers.entries() {
            let clean = if redact::is_sensitive_header(name) {
                "<redacted>".to_owned()
            } else {
                truncate_chars(value, 200)
            };
            clean_headers.insert(name.clone(), Value::from(clean));
        }
        entry.insert("headers".to_owned(), Value::Object(clean_headers));
        if !body.is_empty() {
            if let Some(mut parsed) = json::parse_bytes(body) {
                redact::redact_json(&mut parsed);
                entry.insert("body_json".to_owned(), parsed);
            } else {
                entry.insert("body_len".to_owned(), Value::from(body.len()));
                let hex = hex_lower(&body[..body.len().min(512)]);
                entry.insert("body_hex".to_owned(), Value::from(hex));
            }
        }
        let text = format!("{}\n", json::dumps_indent(&Value::Object(entry), 2));
        let _ = fs::write(fp, text);
        n
    }
}
