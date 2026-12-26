//! GET /prod/game/getlogininfo/... for the private client.
//!
//! The body comes from the region/world registry. The client consumes two
//! distinct models from the same response: lowercase `worlds` for the dropdown
//! and the PascalCase `LoginInfoList` object for the character gate. Both are
//! required by the 1.400 contract; see `registry::getlogininfo_doc`.
//!
//! An ignored local `getlogininfo.json` override remains available to the shape
//! harness. It changes only the response body and adds no alternate server mode.

use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::character_store::CharacterStore;
use crate::http::Headers;
use crate::json;
use crate::registry::{Registry, getlogininfo_doc, load};
use crate::routes::override_bytes;

pub(crate) const OVERRIDE_NAME: &str = "getlogininfo.json";

pub(crate) fn getlogininfo_response(
    discovery_dir: &Path,
    reg_cache: &Mutex<Option<Arc<Registry>>>,
    region_id: Option<&str>,
    instance: Option<i64>,
    store: &CharacterStore,
) -> Vec<u8> {
    if let Some(bytes) = override_bytes(discovery_dir, OVERRIDE_NAME) {
        return bytes;
    }
    let reg = load(discovery_dir, reg_cache);
    let body = getlogininfo_doc(&reg, region_id, instance, store);
    format!("{}\n", json::dumps(&body)).into_bytes()
}

pub(crate) fn is_getlogininfo_path(path: &str) -> bool {
    path.split_once('?')
        .map_or(path, |(before, _)| before)
        .contains("/prod/game/getlogininfo")
}

// gateway-CF CloudFront host -> registry region id (mirrors the channel JSON:
// each region's JavelinGatewayService-CF endpoint). The client talks to the
// gateway of ITS region, so the Host it connected through IS the region scope.
pub(crate) const CF_HOST_TO_REGION: [(&str, &str); 5] = [
    ("d1w0bfy6smo4d1.cloudfront.net", "fra-prod"),
    ("d1cjlmzk0xrm0z.cloudfront.net", "gru-prod"),
    ("d2oeuvxi3kfsrw.cloudfront.net", "iad-prod"),
    ("d3bj4csovi1fe8.cloudfront.net", "pdx-prod"),
    ("de4mfzk9wkelz.cloudfront.net", "syd-prod"),
];

/// Region id from the gateway-CF host the client used (X-Forwarded-Host set by
/// Caddy; falls back to Host).
pub(crate) fn region_from_headers(headers: &Headers) -> Option<String> {
    let host = headers
        .get("X-Forwarded-Host")
        .filter(|value| !value.is_empty())
        .or_else(|| headers.get("Host").filter(|value| !value.is_empty()))
        .unwrap_or("");
    let host = host.split(':').next().unwrap_or("").to_ascii_lowercase();
    CF_HOST_TO_REGION
        .iter()
        .find(|(name, _)| *name == host)
        .map(|(_, region)| (*region).to_owned())
}

pub(crate) fn is_platform_user_code_path(path: &str) -> bool {
    path.split_once('?')
        .map_or(path, |(before, _)| before)
        .contains("/auth/platform/user/code")
}
