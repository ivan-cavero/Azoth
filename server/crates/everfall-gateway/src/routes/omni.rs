//! Omni token exchange (Azoth-local mock, RE-derived).
//!
//! Shape was reverse-engineered from the OmniSDK 1.6.7 parser embedded in
//! NewWorld.exe (ags_fed_acc_token.cpp / ags_persona_account.cpp /
//! platform_persona_account.cpp). Key discovery (2026-09-09):
//!
//! * Any malformed field => SDK result 203 (= 0xcb parse-error), NOT a semantic
//!   code. That is why every hand-guessed shape 203'd for weeks.
//! * The SDK reads, in order: region, limitedUseToken, platformAccount,
//!   account, isNewAccount, conflictingAccount, accessToken, expiresIn,
//!   fallbackToken.
//! * platformAccount => PlatformPersonaAccount { ageGroup:int, identityType:str,
//!   platform:str?, identityId:str, personaId:str }.
//! * account => AgsPersonaAccount { type:"shadow"|"full", ageGroup:int,
//!   identityId:str, personaId:str }. Missing account => 307.
//! * Session persona = account.personaId. The type is behaviour, not a label: the
//!   client's GetIsShadowAccount gate (landingscreenv2.luac::TryShowAGIDLink)
//!   shows the Amazon account-link modal only for "shadow". We serve "full" so a
//!   private client never lands in the linking flow.
//! * Tokens are JWT-looking strings (jwt_reader requires 2 dots); alg "none"
//!   with empty signature parses fine locally.
//! * iat/exp in the JWT payload are MILLISECONDS ("AGS Auth token iat %lldms").
//!
//! With this exact shape the client logged: CreateSession result 0 +
//! persona id OK + account type Shadow (2026-09-09 18:29).

use std::path::Path;

use base64::Engine as _;
use serde_json::{Value, json};

use crate::identity::{AZOTH_STEAM_ID, persona_for_instance};
use crate::json;
use crate::routes::override_bytes;
use crate::timefmt::unix_millis;

/// Rapid-iteration override: if <discovery_dir>/tokens.json exists, serve its
/// bytes verbatim (no gateway restart needed between game retries).
pub(crate) const OVERRIDE_NAME: &str = "tokens.json";

fn b64u(payload: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(payload)
}

fn jwt(claims: &Value) -> String {
    let header = json!({"alg": "none", "typ": "JWT"});
    let header_part = b64u(json::dumps_compact(&header).as_bytes());
    let claims_part = b64u(json::dumps_compact(claims).as_bytes());
    // alg "none": empty signature, jwt_reader only needs 2 dots
    format!("{header_part}.{claims_part}.")
}

fn token_set(instance: Option<i64>) -> Value {
    let persona = persona_for_instance(instance);
    let now_ms = unix_millis();
    let access = jwt(&json!({
        "sub": persona,
        "iss": "https://tokenservice.amazongames.com",
        "aud": "new-world",
        "iat": now_ms,
        "exp": now_ms + 7_200_000,
    }));
    let fallback = jwt(&json!({
        "sub": persona,
        "refresh": true,
        "iat": now_ms,
        "exp": now_ms + 86_400_000,
    }));
    let persona_clone = persona.clone();
    json!({
        "accessToken": access,
        "expiresIn": 7200,
        "fallbackToken": fallback,
        "limitedUseToken": "",
        "isNewAccount": false,
        "region": "us-east-1",
        "platformAccount": {
            "ageGroup": 1,
            "identityType": "steam",
            "platform": "steam",
            "identityId": AZOTH_STEAM_ID,
            "personaId": persona_clone,
        },
        "account": {
            "type": "full",
            "ageGroup": 1,
            "identityId": persona,
            "personaId": persona,
        }
    })
}

pub(crate) fn tokens_response(discovery_dir: &Path, instance: Option<i64>) -> Vec<u8> {
    if let Some(bytes) = override_bytes(discovery_dir, OVERRIDE_NAME) {
        return bytes;
    }
    format!("{}\n", json::dumps(&token_set(instance))).into_bytes()
}

pub(crate) fn is_tokens_path(path: &str) -> bool {
    let p = path.split_once('?').map_or(path, |(before, _)| before);
    p.trim_end_matches('/').ends_with("/games/new-world/tokens")
}
