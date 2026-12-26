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
//! RepAddress points at the world server, `everfall-worldd`.
//! Override: <discovery_dir>/queue.json is served verbatim (no restart).

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};

use crate::character_store::CharacterStore;
use crate::identity::{
    AZOTH_STEAM_APP_ID, AZOTH_STEAM_ID, character_for_instance, persona_for_instance, uuid_v4,
};
use crate::json;
use crate::registry::{Registry, load, queue_fields};
use crate::routes::override_bytes;
use crate::timefmt::unix_seconds;

pub(crate) const OVERRIDE_NAME: &str = "queue.json";

// Refresh path carries the issued ticket: /prod/game/login/queue/v2/<id>/jwt/omni
fn refresh_ticket_id(path: &str) -> Option<&str> {
    let needle = "/queue/v2/";
    let mut cursor = 0;
    while let Some(relative) = path[cursor..].find(needle) {
        let pos = cursor + relative;
        let seg_start = pos + needle.len();
        if let Some(slash_rel) = path[seg_start..].find('/') {
            let slash = seg_start + slash_rel;
            if slash > seg_start && path[slash + 1..].starts_with("jwt") {
                return Some(&path[seg_start..slash]);
            }
        }
        cursor = pos + 1;
    }
    None
}

/// What the client chose on the initial enqueue, kept for its ticket refresh.
#[derive(Debug, Clone)]
struct TicketIdentity {
    character_id: String,
    persona_id: String,
    rep: Value,
    world_id: Value,
    world_name: Value,
}

/// Issued tickets by id, so a refresh keeps the character and world of its enqueue.
#[derive(Debug, Default)]
pub(crate) struct QueueTickets {
    by_id: Mutex<HashMap<String, TicketIdentity>>,
}

impl QueueTickets {
    fn remember(&self, ticket_id: &str, identity: &TicketIdentity) {
        self.by_id
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(ticket_id.to_owned(), identity.clone());
    }

    fn find(&self, ticket_id: &str) -> Option<TicketIdentity> {
        self.by_id
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(ticket_id)
            .cloned()
    }
}

/// The inner request fields, tolerating both wrapped and bare JSON shapes.
fn request_fields(body: &[u8]) -> Option<Value> {
    let doc = json::parse_bytes(body)?;
    Some(doc.get("LoginQueueRequest").cloned().unwrap_or(doc))
}

fn request_string(fields: Option<&Value>, name: &str) -> Option<String> {
    fields
        .and_then(|value| value.get(name))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// The login-ticket envelope (parser: FUN_1474e4f20 family).
fn ticket(identity: &TicketIdentity) -> Value {
    let ticket_id = uuid_v4();
    let now = unix_seconds();
    json!({
        "AccountAge": 0,
        "AccountIsLocked": false,
        "CharacterId": identity.character_id.clone(),
        "ClientCapabilities": "",
        "GenerateTime": now,
        "HostHash": "",
        "IsPermanentAppOwner": true,
        "IsTrialOwner": false,
        "IssueTime": now,
        "Location": "",
        "LocationGroupId": "",
        "LocationId": "",
        "PersonaId": identity.persona_id.clone(),
        "RepAddress": identity.rep.clone(),
        "Signature": format!("sig:{ticket_id}"), // handoff gate: must be non-empty
        "SteamAppId": AZOTH_STEAM_APP_ID,
        "SteamUserId": AZOTH_STEAM_ID,
        "TicketId": ticket_id,
        "TokenVersion": 10,
        "WorldId": identity.world_id.clone(),
        "WorldName": identity.world_name.clone(),
    })
}

#[expect(
    clippy::too_many_arguments,
    reason = "route context plus the request body and ticket cache"
)]
pub(crate) fn queue_response(
    discovery_dir: &Path,
    path: &str,
    body: &[u8],
    region_id: Option<&str>,
    instance: Option<i64>,
    rep_address: Option<&str>,
    reg_cache: &Mutex<Option<Arc<Registry>>>,
    store: &CharacterStore,
    tickets: &QueueTickets,
) -> Vec<u8> {
    if let Some(bytes) = override_bytes(discovery_dir, OVERRIDE_NAME) {
        return bytes;
    }
    let reg = load(discovery_dir, reg_cache);
    let fields = request_fields(body);
    let request_character = request_string(fields.as_ref(), "CharacterId");
    let request_world = request_string(fields.as_ref(), "WorldId");
    let refresh_id = refresh_ticket_id(path);
    let identity = refresh_id
        .and_then(|id| tickets.find(id))
        .unwrap_or_else(|| {
            let stored = request_character.as_deref().and_then(|id| store.find(id));
            let stored_string = |field: &str| {
                stored
                    .as_ref()
                    .and_then(|character| character.get(field))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            };
            let persona_id =
                stored_string("PersonaId").unwrap_or_else(|| persona_for_instance(instance));
            let stored_world = stored_string("WorldId");
            let world_id_choice = request_world.as_deref().or(stored_world.as_deref());
            let (rep, world_id, world_name) =
                queue_fields(&reg, world_id_choice, None, region_id, rep_address);
            TicketIdentity {
                character_id: request_character.unwrap_or_else(|| character_for_instance(instance)),
                persona_id,
                rep,
                world_id,
                world_name,
            }
        });
    if refresh_id.is_some() {
        // Refresh path (GET /queue/v2/<ticketId>/jwt/omni): the ready
        // envelope. Position 0 + a full Token is what moves the client from
        // WaitingForQueuedLogin to StartREPConnection.
        let ticket_doc = ticket(&identity);
        let ticket_id = ticket_doc
            .get("TicketId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        tickets.remember(&ticket_id, &identity);
        let doc = json!({
            "LoginQueueResponse": {
                "AllowQueueTransfer": false,
                "EstimatedTime": 0,
                "Position": 0,
                "QueueName": "eu-central-1",
                "RecommendedTransferWorldId": "",
                "RefreshInterval": 15,
                "TicketId": ticket_doc.get("TicketId").cloned().unwrap_or(Value::Null),
                "Token": ticket_doc,
            }
        });
        return format!("{}\n", json::dumps(&doc)).into_bytes();
    }
    // Initial enqueue: issue a parseable ticket immediately (no real queue).
    // Without RefreshInterval the client waits 15 s before it asks for the ready envelope.
    let ticket_doc = ticket(&identity);
    let ticket_id = ticket_doc
        .get("TicketId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    tickets.remember(&ticket_id, &identity);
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
