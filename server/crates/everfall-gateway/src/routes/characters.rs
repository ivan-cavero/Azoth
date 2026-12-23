//! /characters* routes (Azoth-local mock, shape GUESSED).
//!
//! Live paths were never printed in Game.log; create happened during FTUE_V2_CC
//! (client_expect.json). Two handlers:
//!
//! * list - any path containing "/characters" (but not "/validator"): the
//!   frontend listed both existing and new characters, so it returns a list.
//!   Starts with one placeholder so a non-empty selection path exists.
//! * validator - "/characters/validator": permissive "valid" response.
//!
//! Unknowns (iterate via the override file - strict JSON parsing means a missing
//! key or wrong type can surface as a client-side parse error):
//! * exact list envelope: bare array vs {"characters": [...]} - the bare array
//!   is served first; flip via override if the client chokes
//! * per-character field names/casing (name, id, level, appearance blobs)
//! * validator request body and expected verdict key
//!
//! Override: <discovery_dir>/characters.json is served verbatim for the list;
//! <discovery_dir>/characters_validator.json for the validator (no restart).

use std::path::Path;

use serde_json::{Value, json};

use crate::identity::{character_for_instance, character_name_for_instance, persona_for_instance};
use crate::json;
use crate::registry::AZOTH_WORLD_ID;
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

pub(crate) fn characters_response(discovery_dir: &Path, instance: Option<i64>) -> Vec<u8> {
    if let Some(bytes) = override_bytes(discovery_dir, LIST_OVERRIDE_NAME) {
        return bytes;
    }
    format!(
        "{}\n",
        json::dumps(&Value::Array(vec![placeholder(instance)]))
    )
    .into_bytes()
}

pub(crate) fn characters_validator_response(discovery_dir: &Path) -> Vec<u8> {
    if let Some(bytes) = override_bytes(discovery_dir, VALIDATOR_OVERRIDE_NAME) {
        return bytes;
    }
    let doc = json!({"valid": true});
    format!("{}\n", json::dumps(&doc)).into_bytes()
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
