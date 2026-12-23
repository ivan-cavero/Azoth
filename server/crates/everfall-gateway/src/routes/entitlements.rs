//! Entitlements mock.
//!
//! Observed (2026-09-11 session, discovery dumps 0009/0010):
//! * POST /players/games/new-world/platforms/steam/entitlements/sync
//! * GET  /players/games/new-world/platforms/steam/entitlements
//!
//! Response shape RE'd by nw-private-server/first-light:
//! * sync has NO JSON response parser - {} is the intended stub.
//! * list is a generic paginated list {hasMoreResults, lineItems[]} - NOT
//!   {entitlements: [...]}. Per entry: strings everywhere except numeric
//!   `amount` (acquisitionPersonaId, acquisitionType, amount, createdDate,
//!   productId, transactionId, type).
//!
//! Override: <discovery_dir>/entitlements.json (list),
//! <discovery_dir>/entitlements_sync.json.

use std::path::Path;

use serde_json::json;

use crate::identity::AZOTH_PERSONA;
use crate::json;
use crate::routes::override_bytes;
use crate::timefmt::utc_iso_now;

pub(crate) const LIST_OVERRIDE_NAME: &str = "entitlements.json";
pub(crate) const SYNC_OVERRIDE_NAME: &str = "entitlements_sync.json";

pub(crate) fn entitlements_response(discovery_dir: &Path) -> Vec<u8> {
    if let Some(bytes) = override_bytes(discovery_dir, LIST_OVERRIDE_NAME) {
        return bytes;
    }
    let now = utc_iso_now();
    let doc = json!({
        "hasMoreResults": false,
        "lineItems": [
            {
                "acquisitionPersonaId": AZOTH_PERSONA,
                "acquisitionType": "Grant",
                "amount": 1,
                "createdDate": now,
                "productId": "STEAM_APP_ID.1063730",
                "transactionId": "azoth-base-game",
                "type": "BaseGame",
            }
        ],
    });
    format!("{}\n", json::dumps(&doc)).into_bytes()
}

pub(crate) fn entitlements_sync_response(discovery_dir: &Path) -> Vec<u8> {
    if let Some(bytes) = override_bytes(discovery_dir, SYNC_OVERRIDE_NAME) {
        return bytes;
    }
    b"{}\n".to_vec()
}

pub(crate) fn is_entitlements_sync_path(path: &str) -> bool {
    path.split_once('?')
        .map_or(path, |(before, _)| before)
        .contains("/entitlements/sync")
}

pub(crate) fn is_entitlements_path(path: &str) -> bool {
    path.split_once('?')
        .map_or(path, |(before, _)| before)
        .contains("/entitlements")
}
