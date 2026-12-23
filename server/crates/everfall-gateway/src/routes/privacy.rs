//! AgsPrivacySettingsService mock (Azoth-local).
//!
//! Why this exists: the client's LevelInfoChanged handler (FUN_146446800)
//! drops the world load with `LevelInfoChanged javContext.IsMasterPlayer is
//! false` unless byte [+0xa2] of the javContext is 1. The ONLY direct writer
//! of that byte in .text is 0x14160a754 (`mov [rax+0xa2], bl`), inside the
//! AgsPrivacySettingsService endpoint client (FUN_14160a1f0, key strings
//! `omni.privacy-settings.client-endpoint` / `AgsPrivacySettingsServiceEndpointClient`).
//! Until the client completes a privacy-settings round-trip for our persona,
//! the world never loads: no LevelInfoChanged processing, no
//! `clientContext->Initialize`, black screen, `connection_player_timeout`.
//!
//! Wire (RE'd from NewWorld.exe strings, no live capture exists yet):
//! * Host: client.agsprivacysettingsservice.amazongames.com.
//! * Path segments: /players/ + /games/ + /privacy-settings. Required fields:
//!   PlayerId, GameAlias ("MISSING_PARAMETER" / "Missing required field [PlayerId|GameAlias]").
//! * RPC names: GetPrivacySettingsForPlayer,
//!   CreateOrUpdatePrivacySettingsForPlayer.
//! * Response keys: lastUpdateDate, errorCode, allowedValues, x-amzn-token.
//!
//! Served shape: permissive superset. Unknown keys are ignored by the
//! client's FNV-1a runtime key hashing (only registered property hashes
//! match), so extra keys are free and missing keys are the risk. Region
//! answers us-west-2 (our cluster); every setting present allows.
//!
//! Override: <discovery_dir>/privacy.json is served verbatim (no restart).

use std::path::Path;

use serde_json::json;

use crate::identity::AZOTH_PERSONA;
use crate::json;
use crate::routes::override_bytes;
use crate::timefmt::utc_iso_now;

pub(crate) const OVERRIDE_NAME: &str = "privacy.json";
pub(crate) const GAME_ALIAS: &str = "new-world";

fn privacy_doc(persona_id: &str) -> serde_json::Value {
    let now = utc_iso_now();
    json!({
        "PlayerId": persona_id,
        "GameAlias": GAME_ALIAS,
        "lastUpdateDate": now,
        "errorCode": 0,
        "region": "us-west-2",
        "client-mode": "online",
        "settings": {
            "region": "us-west-2",
            "isMasterPlayer": true,
            "masterPlayer": true,
            "MasterPlayer": true,
            "presence": "online",
            "Presence": "online",
            "allowInvites": true,
            "canInvite": true,
            "isVisible": true,
        },
        "allowedValues": ["online", "offline", "busy"],
        "x-amzn-token": "azoth-privacy-token",
    })
}

pub(crate) fn privacy_response(discovery_dir: &Path, persona_id: &str) -> Vec<u8> {
    if let Some(bytes) = override_bytes(discovery_dir, OVERRIDE_NAME) {
        return bytes;
    }
    format!("{}\n", json::dumps(&privacy_doc(persona_id))).into_bytes()
}

pub(crate) fn default_privacy_response(discovery_dir: &Path) -> Vec<u8> {
    privacy_response(discovery_dir, AZOTH_PERSONA)
}

pub(crate) fn is_privacy_path(path: &str) -> bool {
    let p = path.split_once('?').map_or(path, |(before, _)| before);
    let p = p.trim_end_matches('/');
    p.contains("/privacy-settings")
        || p.contains("/GetPrivacySettingsForPlayer")
        || p.contains("/CreateOrUpdatePrivacySettingsForPlayer")
}
