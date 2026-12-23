//! Channel config: answers ANY .../STEAM_APP_ID.*.json path.
//!
//! The 1.400 client builds garbage channel URLs (STEAM_APP_ID.1.BRANCH.<rand>.json);
//! the URL does not come from Steam interfaces, so the fix is at network level:
//! match by substring, always serve channel-azoth.json (single cluster azoth-1).
//!
//! Region displayName/localizedName are overridden from the registry
//! (data/worlds.json) after load, so the region dropdown shows the registry
//! names. Re-rendered only when the channel file or registry mtime changes.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::Value;

use crate::etag::etag_for;
use crate::json;
use crate::registry::{Registry, load};

pub(crate) type ChannelCache = Mutex<Option<(i128, Vec<u8>, String)>>;

/// Base is packaged with the gateway: preload once (dev edits restart the
/// gateway). Only the registry region-name override is hot-reloaded.
pub(crate) fn load_base(path: &Path) -> Result<Value, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("channel base file unreadable: {} ({error})", path.display()))?;
    serde_json::from_str(&text)
        .map_err(|error| format!("channel base file unreadable: {} ({error})", path.display()))
}

pub(crate) fn channel_response(
    base: &Value,
    discovery_dir: &Path,
    reg_cache: &Mutex<Option<Arc<Registry>>>,
    cache: &ChannelCache,
) -> (Vec<u8>, String) {
    let reg = load(discovery_dir, reg_cache);
    {
        let guard = cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((mtime, body, etag)) = guard.as_ref()
            && *mtime == reg.mtime
        {
            return (body.clone(), etag.clone());
        }
    }
    let mut doc = base.clone();
    for region in &reg.regions {
        let Some(id) = region.get("id").and_then(Value::as_str) else {
            continue;
        };
        if let Some(Value::Object(target)) = doc.get_mut(id) {
            let name = region
                .get("displayName")
                .cloned()
                .unwrap_or_else(|| Value::from(""));
            target.insert("displayName".to_owned(), name.clone());
            target.insert("localizedName".to_owned(), name);
        }
    }
    let body = format!("{}\n", json::dumps_indent(&doc, 2)).into_bytes();
    let etag = etag_for(&body);
    let mut guard = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *guard = Some((reg.mtime, body.clone(), etag.clone()));
    (body, etag)
}

#[expect(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "Python str.endswith('.json') is case-sensitive; changing the comparison would change routing"
)]
pub(crate) fn is_channel_path(path: &str) -> bool {
    let p = path.split_once('?').map_or(path, |(before, _)| before);
    if !p.ends_with(".json") {
        return false;
    }
    let base = p.rsplit('/').next().unwrap_or("");
    // Basename match only: CMS paths also contain STEAM_APP_ID but live under
    // /newsstories/, /marketingtiles/ and /motd/ (checked first by the router).
    base.starts_with("STEAM_APP_ID")
}
