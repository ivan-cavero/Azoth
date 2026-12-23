//! S3 remote-config mock (Azoth-local).
//!
//! Real flow (official, from captures): after Omni credentials the client pulls
//! StackConfig layers from ags-javelin-remote-config (path-style AND
//! virtual-hosted URLs) for ProductId / RegionId / CognitoId / WorldId, in both
//! `applications/public` and `applications/publicGameplay` trees.
//!
//! Shapes were never captured in the clear (TLS); sizes were. v1 serves valid
//! JSON padded with spaces to the captured size (length fallback, not shape
//! guessing): `{"azoth":true,<spaces>}`. v2 (2026-09-17): the client reads
//! `game-security.*` keys from the WorldId layer - without them it fails the
//! REP registration with `Errors::connection_server_requires_anticheat`
//! (Ghidra: FUN_146193620 reads the keys listed in GAME_SECURITY below).

use serde_json::{Map, Value};

use crate::json;

// (key substring, size in bytes), longest-substring-first matching.
pub(crate) const SIZES: [(&str, usize); 8] = [
    ("publicGameplay/configuration-sets/CognitoId", 5887),
    ("publicGameplay/configuration-sets/ProductId", 1856),
    ("publicGameplay/configuration-sets/RegionId", 872),
    ("publicGameplay/configuration-sets/WorldId", 146),
    ("applications/public/configuration-sets/CognitoId", 1070),
    ("applications/public/configuration-sets/RegionId", 542),
    ("applications/public/configuration-sets/ProductId", 190),
    ("applications/public/configuration-sets/WorldId", 146),
];

// game-security keys the client reads (Ghidra FUN_146193620, lea-chain from
// category string 0x1484cb2f0). Do NOT include eos-product-id / eos-client-id:
// those make ClientSDK try to init EOS, which is not present on the private
// runtime and fails as @eos_unknown_error / server_requires_anticheat
// (Game.log 2026-09-18 16:37:17, 5ms after REP socket). Official WorldId
// layer is only 146B - disable flags only.
pub(crate) const GAME_SECURITY: [(&str, bool); 5] = [
    ("enable-anticheat", false),
    ("enable-anticheat-kicking", false),
    ("enable-heat-tracking", false),
    ("eos-kick-all", false),
    ("eos-enable-gm-ac", false),
];

// Javelin portrayal gates (Ghidra, build 1.400, measured live 2026-09-28).
// FUN_14178db00 (portrayal) calls the predicate FUN_146165f20 FIRST with the
// entity key; on 0 it only logs and returns, so no GameSystemData is ever
// inserted and the local-player actor is never built (94 portrayals, 0
// creates). The predicate reads:
//   javelin.offline-id-version == 1 -> pass iff key high32 == 0
//   javelin.offline-id-version == 2 -> pass iff key odd (capitals on)
//                                      or key % 8 == 1 (capitals off)
//   anything else -> always 0.
// Live keys are u64 (high32 != 0), so version 1 fails them all; version 2 +
// capitals passes the odd ones (~19/30 portrayed). Without these keys the
// client default leaves the gate closed and the world stays black/sky-only.
pub(crate) const JAVELIN_OFFLINE_ID_VERSION: i32 = 2;
pub(crate) const JAVELIN_ENABLE_OFFLINE_CAPITALS: bool = true;
// Master switch of the account-link dialog. The landing screen reads it
// with ConfigProviderEventBus.GetBool in TryShowAGIDLink
// (lyshineui/main menu/landingscreenv2.luac); False suppresses the modal.
pub(crate) const JAVELIN_ENABLE_AGID_LINKING: bool = false;

pub(crate) fn is_s3_path(path: &str) -> bool {
    let p = path.split_once('?').map_or(path, |(before, _)| before);
    p.contains("configuration-sets")
}

fn pad(doc: &Value, size: usize) -> Vec<u8> {
    let raw = json::dumps_compact(doc).into_bytes();
    if raw.len() >= size {
        return raw;
    }
    // Replace the closing `}` with spaces + `}` so the document stays
    // valid JSON and matches the captured Content-Length.
    let pad_bytes = size - raw.len();
    let mut out = raw;
    out.pop();
    out.resize(out.len() + pad_bytes, b' ');
    out.push(b'}');
    out
}

fn game_security_doc() -> Map<String, Value> {
    // FUN_146193620 looks up the BARE key `enable-anticheat` on the
    // layer document (lea 0x1461936a7 -> 0x1484cb300). Nested
    // `game-security.enable-anticheat` and dotted copies are invisible
    // to that lookup -> it JE-skips the store and the runtime default
    // stays true. Serve bare + nested + dotted on EVERY layer so a
    // ProductId-first merge cannot keep the default. The javelin
    // portrayal gates ride the same document (see JAVELIN above).
    let mut doc = Map::new();
    doc.insert("azoth".to_owned(), Value::Bool(true));
    let mut nested = Map::new();
    for (key, value) in GAME_SECURITY {
        nested.insert(key.to_owned(), Value::Bool(value));
    }
    doc.insert("game-security".to_owned(), Value::Object(nested));
    for (key, value) in GAME_SECURITY {
        doc.insert(key.to_owned(), Value::Bool(value));
        doc.insert(format!("game-security.{key}"), Value::Bool(value));
    }
    doc.insert(
        "javelin.offline-id-version".to_owned(),
        Value::from(JAVELIN_OFFLINE_ID_VERSION),
    );
    doc.insert(
        "javelin.enable-offline-capitals".to_owned(),
        Value::Bool(JAVELIN_ENABLE_OFFLINE_CAPITALS),
    );
    doc.insert(
        "javelin.enable-agid-account-linking".to_owned(),
        Value::Bool(JAVELIN_ENABLE_AGID_LINKING),
    );
    doc
}

pub(crate) fn s3_body(path: &str) -> Option<Vec<u8>> {
    let p = path.split_once('?').map_or(path, |(before, _)| before);
    for (sub, size) in SIZES {
        if p.contains(sub) {
            let doc = Value::Object(game_security_doc());
            return Some(pad(&doc, size));
        }
    }
    None
}
