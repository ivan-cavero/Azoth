//! POST/GET /prod/game/login/queue/v2/... (Azoth-local mock).
//!
//! Ticket envelope RE'd by nw-private-server/first-light (Codex/Ghidra trace
//! 2026-04-19): the parser reads the top-level "LoginQueueResponse" key and then
//! PascalCase fields inside - the old flat {ticket, worldId, ...} object is
//! ignored ("No login ticket received"). Signature is the queue handoff gate
//! (FUN_14643d110 -> FUN_14114b200 compares the transformed token's leading
//! string field, which comes from Signature): an empty string never triggers the
//! next-stage handoff, so it must be non-empty. QueueName maps through the
//! client's @mm_loginservices_location_ table; the AWS region token parses.
//!
//! RepAddress points at the Javelin REP server (not built yet; see services/world).
//! Override: <discovery_dir>/queue.json is served verbatim (no restart).

use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};

use crate::identity::{
    AZOTH_STEAM_APP_ID, AZOTH_STEAM_ID, character_for_instance, persona_for_instance, uuid_v4,
};
use crate::json;
use crate::registry::{Registry, load, queue_fields};
use crate::routes::override_bytes;
use crate::timefmt::unix_seconds;

pub(crate) const OVERRIDE_NAME: &str = "queue.json";

// Refresh path carries the issued ticket: /prod/game/login/queue/v2/<id>/jwt/omni
fn is_refresh_path(path: &str) -> bool {
    let needle = "/queue/v2/";
    let mut cursor = 0;
    while let Some(relative) = path[cursor..].find(needle) {
        let pos = cursor + relative;
        let seg_start = pos + needle.len();
        if let Some(slash_rel) = path[seg_start..].find('/') {
            let slash = seg_start + slash_rel;
            if slash > seg_start && path[slash + 1..].starts_with("jwt") {
                return true;
            }
        }
        cursor = pos + 1;
    }
    false
}

/// The login-ticket envelope (parser: FUN_1474e4f20 family).
fn ticket(rep: &Value, world_id: &Value, world_name: &Value, instance: Option<i64>) -> Value {
    let ticket_id = uuid_v4();
    let now = unix_seconds();
    json!({
        "AccountAge": 0,
        "AccountIsLocked": false,
        "CharacterId": character_for_instance(instance),
        "ClientCapabilities": "",
        "GenerateTime": now,
        "HostHash": "",
        "IsPermanentAppOwner": true,
        "IsTrialOwner": false,
        "IssueTime": now,
        "Location": "",
        "LocationGroupId": "",
        "LocationId": "",
        "PersonaId": persona_for_instance(instance),
        "RepAddress": rep.clone(),
        "Signature": format!("sig:{ticket_id}"), // handoff gate: must be non-empty
        "SteamAppId": AZOTH_STEAM_APP_ID,
        "SteamUserId": AZOTH_STEAM_ID,
        "TicketId": ticket_id,
        "TokenVersion": 10,
        "WorldId": world_id.clone(),
        "WorldName": world_name.clone(),
    })
}

pub(crate) fn queue_response(
    discovery_dir: &Path,
    path: &str,
    region_id: Option<&str>,
    instance: Option<i64>,
    rep_address: Option<&str>,
    reg_cache: &Mutex<Option<Arc<Registry>>>,
) -> Vec<u8> {
    if let Some(bytes) = override_bytes(discovery_dir, OVERRIDE_NAME) {
        return bytes;
    }
    let reg = load(discovery_dir, reg_cache);
    let (rep, world_id, world_name) = queue_fields(&reg, None, region_id, rep_address);
    if is_refresh_path(path) {
        // Refresh path (GET /queue/v2/<ticketId>/jwt/omni): the ready
        // envelope. Position 0 + a full Token is what moves the client from
        // WaitingForQueuedLogin to StartREPConnection.
        let ticket_doc = ticket(&rep, &world_id, &world_name, instance);
        let ticket_id = ticket_doc.get("TicketId").cloned().unwrap_or(Value::Null);
        let doc = json!({
            "LoginQueueResponse": {
                "AllowQueueTransfer": false,
                "EstimatedTime": 0,
                "Position": 0,
                "QueueName": "eu-central-1",
                "RecommendedTransferWorldId": "",
                "RefreshInterval": 15,
                "TicketId": ticket_id,
                "Token": ticket_doc,
            }
        });
        return format!("{}\n", json::dumps(&doc)).into_bytes();
    }
    // Initial enqueue: issue a parseable ticket immediately (no real queue).
    // Without RefreshInterval the client waits 15 s before it asks for the ready envelope.
    let ticket_doc = ticket(&rep, &world_id, &world_name, instance);
    let mut inner = match ticket_doc {
        Value::Object(map) => map,
        _other => Map::new(),
    };
    inner.insert("RefreshInterval".to_owned(), Value::from(1));
    let doc = json!({ "LoginQueueResponse": Value::Object(inner) });
    format!("{}\n", json::dumps(&doc)).into_bytes()
}

pub(crate) fn is_queue_path(path: &str) -> bool {
    path.split_once('?')
        .map_or(path, |(before, _)| before)
        .contains("/prod/game/login/queue/v2")
}
