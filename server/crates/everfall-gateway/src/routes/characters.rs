//! Character routes for the private client.
//!
//! Proven shapes (findings `2026-12-25-character-creation-live` and
//! `2026-12-25-new-character-prologue-live`):
//!
//! * validator - POST `/prod/game/worlds/{worldId}/characters/validator...`
//!   with `ValidateCharacterBody{Name}` answers `{"valid":true}`.
//! * create - POST `/prod/game/worlds/{worldId}/characters...` with
//!   `CreateCharacterRequest` answers `{"Character": CharacterMetadata}` and
//!   the client enqueues the new CharacterId.
//! * delete - DELETE `/prod/game/characters/{id}...` removes the character.
//! * list - `GET /characters` is diagnostic (the client lists through
//!   getlogininfo); it keeps the old array shape plus stored characters.
//!
//! Created characters persist in `<discovery_dir>/character-store.json` through
//! `CharacterStore`. Overrides (`characters.json`, `characters_validator.json`)
//! remain available for the shape harness.

use std::path::Path;

use serde_json::{Value, json};

use crate::character_store::CharacterStore;
use crate::identity::{
    character_for_instance, character_name_for_instance, persona_for_instance, uuid_v4,
};
use crate::json;
use crate::registry::{self, AZOTH_WORLD_ID, FtueState};
use crate::routes::override_bytes;

pub(crate) const LIST_OVERRIDE_NAME: &str = "characters.json";
pub(crate) const VALIDATOR_OVERRIDE_NAME: &str = "characters_validator.json";

fn placeholder(instance: Option<i64>) -> Value {
    json!({
        "characterId": character_for_instance(instance),
        "name": character_name_for_instance(instance, "Azoth"),
        "level": 1,
        "worldId": AZOTH_WORLD_ID,
        "personaId": persona_for_instance(instance),
    })
}

fn list_entry(character: &Value) -> Value {
    json!({
        "characterId": character.get("CharacterId").cloned().unwrap_or(Value::Null),
        "name": character.get("Name").cloned().unwrap_or(Value::Null),
        "level": 1,
        "worldId": character.get("WorldId").cloned().unwrap_or(Value::Null),
        "personaId": character.get("PersonaId").cloned().unwrap_or(Value::Null),
    })
}

pub(crate) fn characters_response(
    discovery_dir: &Path,
    instance: Option<i64>,
    store: &CharacterStore,
) -> Vec<u8> {
    if let Some(bytes) = override_bytes(discovery_dir, LIST_OVERRIDE_NAME) {
        return bytes;
    }
    let persona_id = persona_for_instance(instance);
    let seed = placeholder(instance);
    let seed_id = character_for_instance(instance);
    let records = store.records();
    let is_deleted = |id: &str| records.deleted.iter().any(|deleted| deleted == id);
    let mut characters = Vec::new();
    let stored_has_seed = records.characters.iter().any(|character| {
        character.get("CharacterId").and_then(Value::as_str) == Some(seed_id.as_str())
    });
    if !stored_has_seed && !is_deleted(&seed_id) {
        characters.push(seed);
    }
    for character in &records.characters {
        let id = character
            .get("CharacterId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let owner = character
            .get("PersonaId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if owner == persona_id && !is_deleted(id) {
            characters.push(list_entry(character));
        }
    }
    format!("{}\n", json::dumps(&Value::Array(characters))).into_bytes()
}

/// Metadata records from the recorded live `characters.json` override.
///
/// The harness wrote either one `{"Character": CharacterMetadata}` object
/// (both 2026-12-25 live runs), one bare CharacterMetadata, or an array/list of
/// them. The queue resolves the same records the list route serves.
pub(crate) fn override_character_records(discovery_dir: &Path) -> Vec<Value> {
    let Some(bytes) = override_bytes(discovery_dir, LIST_OVERRIDE_NAME) else {
        return Vec::new();
    };
    let Some(doc) = json::parse_bytes(&bytes) else {
        return Vec::new();
    };
    match doc {
        Value::Array(items) => items,
        Value::Object(map) => {
            if map.contains_key("CharacterId") || map.contains_key("characterId") {
                vec![Value::Object(map)]
            } else if let Some(character) = map.get("Character")
                && character.is_object()
            {
                vec![character.clone()]
            } else {
                ["characters", "Characters"]
                    .iter()
                    .find_map(|key| map.get(*key).and_then(Value::as_array).cloned())
                    .unwrap_or_default()
            }
        }
        _ => Vec::new(),
    }
}

/// Read a character field in either the PascalCase metadata or lowercase list shape.
pub(crate) fn character_field<'a>(character: &'a Value, name: &str) -> Option<&'a str> {
    let lower = name.to_ascii_lowercase();
    character
        .get(name)
        .and_then(Value::as_str)
        .or_else(|| character.get(lower.as_str()).and_then(Value::as_str))
}

pub(crate) fn characters_validator_response(discovery_dir: &Path) -> Vec<u8> {
    if let Some(bytes) = override_bytes(discovery_dir, VALIDATOR_OVERRIDE_NAME) {
        return bytes;
    }
    let doc = json!({"valid": true});
    format!("{}\n", json::dumps(&doc)).into_bytes()
}

/// The world id segment of `/prod/game/worlds/{worldId}/characters...`.
pub(crate) fn world_id_from_create_path(path: &str) -> Option<&str> {
    let path = path.split_once('?').map_or(path, |(before, _)| before);
    let (_, after_worlds) = path.split_once("/worlds/")?;
    let world_id = after_worlds.split('/').next()?;
    if world_id.is_empty() {
        return None;
    }
    let rest = &after_worlds[world_id.len()..];
    let is_create = rest == "/characters" || rest.starts_with("/characters/");
    (is_create && !rest.starts_with("/characters/validator")).then_some(world_id)
}

/// The character id segment of `/prod/game/characters/{characterId}...`.
pub(crate) fn character_id_from_delete_path(path: &str) -> Option<&str> {
    let path = path.split_once('?').map_or(path, |(before, _)| before);
    if path.contains("/worlds/") {
        return None;
    }
    let (_, rest) = path.split_once("/game/characters/")?;
    let character_id = rest.split('/').next()?;
    (!character_id.is_empty() && character_id != "validator").then_some(character_id)
}

fn create_request_fields(body: &[u8]) -> Option<Value> {
    let doc = json::parse_bytes(body)?;
    Some(doc.get("CreateCharacterRequest").cloned().unwrap_or(doc))
}

/// Persist a created character and answer `{"Character": CharacterMetadata}`.
pub(crate) fn create_response(
    world_id: &str,
    body: &[u8],
    instance: Option<i64>,
    store: &CharacterStore,
) -> Result<Vec<u8>, String> {
    let fields = create_request_fields(body).ok_or("create request is not JSON")?;
    let name = fields
        .get("Name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .ok_or("create request has no character name")?;
    let skip_ftue = fields
        .get("SkipFtue")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let ftue = if skip_ftue {
        FtueState::Completed
    } else {
        FtueState::Fresh
    };
    let metadata = registry::character_metadata(
        &uuid_v4(),
        name,
        &persona_for_instance(instance),
        &Value::String(world_id.to_owned()),
        ftue,
    );
    store.insert(metadata.clone())?;
    let doc = json!({ "Character": metadata });
    Ok(format!("{}\n", json::dumps(&doc)).into_bytes())
}

/// Delete a character or remember a seed id as deleted.
pub(crate) fn delete_response(
    store: &CharacterStore,
    character_id: &str,
) -> Result<Vec<u8>, String> {
    store.delete(character_id)?;
    let doc = json!({});
    Ok(format!("{}\n", json::dumps(&doc)).into_bytes())
}

pub(crate) fn is_characters_path(path: &str) -> bool {
    path.split_once('?')
        .map_or(path, |(before, _)| before)
        .contains("/characters")
}

pub(crate) fn is_characters_validator_path(path: &str) -> bool {
    path.split_once('?')
        .map_or(path, |(before, _)| before)
        .contains("/characters/validator")
}
