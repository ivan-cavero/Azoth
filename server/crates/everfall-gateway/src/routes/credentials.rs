//! Credentials Omni mock (Azoth-local, RE-derived from the client parser).
//!
//! The game-side credentials parser (NewWorld.exe, OmniAuthBackend /
//! AuthStackCredentialsProvider) reads camelCase keys via a JSON member lookup
//! that CRASHES (access-violation reading the parsed double) when a field is
//! missing:
//!
//! ```text
//!     accessKeyId     (string, ASIA...)
//!     secretAccessKey (string)
//!     sessionToken    (string)
//!     expiration      (double - unix seconds as NUMBER, not ISO string!)
//!     region          (string)
//! ```
//!
//! The old STS-shaped response (AccessKeyId/SecretKey/Expiration ISO-string)
//! made the member lookup return NULL and NewWorld.exe crashed at
//! +0x7465476 (cvttsd2si of a null deref) right after
//! "Calling Http API: .../prod/credentials/omni".

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use crate::identity::{AZOTH_PERSONA, alnum};
use crate::json;
use crate::timefmt::unix_seconds;

fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => !map.is_empty(),
    }
}

fn override_persona(discovery_dir: &Path) -> Option<String> {
    let path = discovery_dir.join("tokens.json");
    let text = fs::read_to_string(path).ok()?;
    let doc: Value = serde_json::from_str(&text).ok()?;
    if let Some(Value::Object(account)) = doc.get("account") {
        let val = account
            .get("personaId")
            .filter(|value| is_truthy(value))
            .or_else(|| account.get("identityId"));
        if let Some(text) = val.and_then(Value::as_str)
            && text.starts_with("amzn1.")
        {
            return Some(text.to_owned());
        }
    }
    for key in ["personaId", "id"] {
        if let Some(text) = doc.get(key).and_then(Value::as_str)
            && text.starts_with("amzn1.")
        {
            return Some(text.to_owned());
        }
    }
    None
}

pub(crate) fn credentials_response(discovery_dir: &Path, persona: Option<String>) -> Vec<u8> {
    let persona = persona
        .filter(|value| !value.is_empty())
        .or_else(|| override_persona(discovery_dir))
        .unwrap_or_else(|| AZOTH_PERSONA.to_owned());
    let exp_epoch = unix_seconds() + 55 * 60; // NUMBER, not ISO string
    let akid = format!("ASIA{}", alnum(16));
    let secret = alnum(40);
    let token = alnum(128);
    let doc = json!({
        // Exact keys the client parser reads (camelCase, crash if missing).
        "accessKeyId": akid,
        "secretAccessKey": secret,
        "sessionToken": token,
        "expiration": exp_epoch,
        "region": "us-east-1",
        // Flat legacy copies kept for other consumers/tools.
        "AccessKeyId": akid,
        "SecretKey": secret,
        "SecretAccessKey": secret,
        "SessionToken": token,
        "Expiration": exp_epoch,
        "type": "Full",
        "accountType": "Full",
        "ownership": "permanent",
        "personaId": persona,
    });
    format!("{}\n", json::dumps(&doc)).into_bytes()
}

pub(crate) fn is_credentials_path(path: &str) -> bool {
    let p = path.split_once('?').map_or(path, |(before, _)| before);
    p.trim_end_matches('/').ends_with("/prod/credentials/omni")
}
