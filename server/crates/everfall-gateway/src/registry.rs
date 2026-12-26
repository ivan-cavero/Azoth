//! Central world/region registry: data/worlds.json is the single source of truth.
//!
//! Drives getlogininfo, motd, queue and the channel region names. Ops flow
//! (open world / maintenance mode) edits that one JSON file; no gateway restart:
//! callers re-load per request, which only stats the active file and re-parses
//! when the mtime changed. Override: <discovery_dir>/worlds.json takes
//! precedence over the packaged file.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

use serde_json::{Map, Value, json};

use crate::character_store::CharacterStore;
use crate::identity::{character_for_instance, character_name_for_instance, persona_for_instance};
use crate::json;
use crate::settings::data_dir;
use crate::timefmt::utc_iso_now;

pub(crate) const AZOTH_WORLD_ID: &str = "00000000-0000-4000-8000-000000000001";
pub(crate) const AZOTH_WORLD_NAME: &str = "dev";
pub(crate) const OVERRIDE_NAME: &str = "worlds.json";

// MOTD locale keys, exact shape RE'd from research/schemas/live/cms_motd.json
// (8 locales x {announcement, warning} per world, same for global title/description).
pub(crate) const LOCALES: [&str; 7] = [
    "es-ES", "es-MX", "fr-FR", "de-DE", "pl-PL", "it-IT", "pt-BR",
];

#[derive(Debug, Clone)]
pub(crate) struct Registry {
    pub(crate) regions: Vec<Value>,
    pub(crate) worlds: Vec<Value>,
    pub(crate) mtime: i128,
    pub(crate) path: PathBuf,
}

pub(crate) fn default_path() -> PathBuf {
    data_dir().join("worlds.json")
}

fn mtime_ns(path: &Path) -> i128 {
    let Ok(modified) = fs::metadata(path).and_then(|meta| meta.modified()) else {
        return 0;
    };
    match modified.duration_since(UNIX_EPOCH) {
        Ok(duration) => i128::try_from(duration.as_nanos()).unwrap_or(i128::MAX),
        Err(error) => -i128::try_from(error.duration().as_nanos()).unwrap_or(i128::MAX),
    }
}

/// Parsed registry; re-read only when the active file's mtime changed.
///
/// Thread safety: the mutex serializes the parse; readers never see a torn doc.
/// A half-written/invalid file mid-edit keeps serving the last good registry
/// (hot-reload must never 500 a login).
pub(crate) fn load(discovery_dir: &Path, cache: &Mutex<Option<Arc<Registry>>>) -> Arc<Registry> {
    let override_path = discovery_dir.join(OVERRIDE_NAME);
    let fp = if override_path.is_file() {
        override_path
    } else {
        default_path()
    };
    let mtime = mtime_ns(&fp);
    let mut guard = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(cached) = guard.as_ref()
        && cached.mtime == mtime
        && cached.path == fp
    {
        return Arc::clone(cached);
    }
    let parsed = fs::read_to_string(&fp)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok());
    let Some(doc) = parsed else {
        if let Some(cached) = guard.as_ref() {
            return Arc::clone(cached);
        }
        let empty = Arc::new(Registry {
            regions: Vec::new(),
            worlds: Vec::new(),
            mtime,
            path: fp,
        });
        *guard = Some(Arc::clone(&empty));
        return empty;
    };
    let list = |key: &str| -> Vec<Value> {
        doc.get(key)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let registry = Arc::new(Registry {
        regions: list("regions"),
        worlds: list("worlds"),
        mtime,
        path: fp,
    });
    *guard = Some(Arc::clone(&registry));
    registry
}

fn field_or(value: &Value, key: &str, default: impl Into<Value>) -> Value {
    value.get(key).cloned().unwrap_or_else(|| default.into())
}

fn str_field<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str)
}

fn is_status(value: &Value, status: &str) -> bool {
    str_field(value, "status") == Some(status)
}

fn dict_key(value: Value) -> String {
    match value {
        Value::String(text) => text,
        Value::Null => "null".to_owned(),
        Value::Bool(flag) => if flag { "true" } else { "false" }.to_owned(),
        Value::Number(number) => number.to_string(),
        other => json::dumps(&other),
    }
}

pub(crate) fn active_world<'a>(reg: &'a Registry, world_name: Option<&str>) -> Option<&'a Value> {
    reg.worlds.iter().find(|world| {
        (world_name.is_none() || str_field(world, "name") == world_name)
            && is_status(world, "ACTIVE")
    })
}

/// (repAddress, worldId, worldName) for the queue ticket.
///
/// Prefer an ACTIVE world in the client's region so the ticket matches the
/// character getlogininfo just bound to that region. Falls back to the first
/// ACTIVE world, then the first world, so a MAINTENANCE-only registry still
/// yields a ticket the client can parse.
pub(crate) fn queue_fields(
    reg: &Registry,
    world_id: Option<&str>,
    world_name: Option<&str>,
    region_id: Option<&str>,
    rep_address: Option<&str>,
) -> (Value, Value, Value) {
    let mut chosen: Option<&Value> = world_id.filter(|value| !value.is_empty()).and_then(|id| {
        reg.worlds
            .iter()
            .find(|world| str_field(world, "id") == Some(id))
    });
    if chosen.is_none()
        && let Some(region) = region_id.filter(|value| !value.is_empty())
    {
        chosen = reg.worlds.iter().find(|world| {
            str_field(world, "regionId") == Some(region)
                && is_status(world, "ACTIVE")
                && (world_name.is_none() || str_field(world, "name") == world_name)
        });
    }
    let chosen = chosen
        .or_else(|| active_world(reg, world_name))
        .or_else(|| active_world(reg, None))
        .or_else(|| reg.worlds.first());
    let empty = Value::Object(Map::new());
    let world = chosen.unwrap_or(&empty);
    let rep = if let Some(address) = rep_address.filter(|value| !value.is_empty()) {
        Value::String(address.to_owned())
    } else {
        field_or(world, "repAddress", "127.0.0.1:9000")
    };
    let id = field_or(world, "id", AZOTH_WORLD_ID);
    let name = field_or(world, "name", AZOTH_WORLD_NAME);
    (rep, id, name)
}

/// worldtype_mapper (0x1417c40a0): 'FTUE'->0, 'OpenWorld'->1, else Unknown.
fn wire_world_type(raw: Option<&str>) -> String {
    let text = raw.filter(|value| !value.is_empty()).unwrap_or("OpenWorld");
    let text = text.strip_prefix("eWorldType_").unwrap_or(text);
    if text == "OpenWorld" || text == "FTUE" {
        text.to_owned()
    } else {
        "OpenWorld".to_owned()
    }
}

/// WorldMetadata as registered at 0x144f54cda. `type` is an enum whose members
/// are eWorldType_*; extra keys can fail a strict deserialize and drop the
/// whole object (empty vector -> login_no_worlds / 0x11).
fn world_metadata(world: &Value) -> Value {
    let maintenance = is_status(world, "MAINTENANCE");
    let region_id = world.get("regionId").cloned().unwrap_or_else(|| {
        world
            .get("id")
            .cloned()
            .unwrap_or_else(|| Value::from("azoth-1"))
    });
    json!({
        "worldId": field_or(world, "id", AZOTH_WORLD_ID),
        "name": field_or(world, "name", AZOTH_WORLD_NAME),
        "type": wire_world_type(str_field(world, "type")),
        "status": field_or(world, "status", "ACTIVE"),
        "version": field_or(world, "version", "1.0.0"),
        // RE: usable-check FUN_1464460d0 rejects (psc & 0xffffe8b7) != 0 -> psc=1 never lists.
        "publicStatusCode": 0,
        "publicName": field_or(world, "displayName", ""),
        "maxAccountCharacters": 4,
        "worldSet": field_or(world, "worldSet", ""),
        "worldMetrics": {
            "worldAgeDays": 1,
            "queueSize": 0,
            "queueWaitTimeSec": 0,
            "worldPopulationStatus": "LOW"
        },
        "transferToRegion": "",
        "isFull": false,
        "isRecommended": !maintenance,
        // ponytail: sin esto el mundo no se asigna a la region (dropdown 0/0)
        "regionId": region_id,
    })
}

/// GET /prod/game/worlds/list/... = ListWorlds.
///
/// Fills Game.GetWorldList (the VER MUNDOS table). Live wire is the WorldsInfo
/// reflection model (camelCase): `worlds` / `recommendedWorlds`. Per-world
/// shape: exactly the 16 WorldMetadata keys - a strict parse drops the element
/// on unknown-type keys, so no casing unions here.
pub(crate) fn worlds_list_doc(reg: &Registry) -> Value {
    let entries: Vec<Value> = reg.worlds.iter().map(world_metadata).collect();
    json!({
        "worlds": entries,
        "recommendedWorlds": []
    })
}

/// Worlds of one region (registry `regionId`), or every world when the region
/// is unknown/None.
pub(crate) fn worlds_for_region(reg: &Registry, region_id: Option<&str>) -> Vec<Value> {
    let Some(region) = region_id else {
        return reg.worlds.clone();
    };
    let own: Vec<Value> = reg
        .worlds
        .iter()
        .filter(|world| str_field(world, "regionId") == Some(region))
        .cloned()
        .collect();
    if own.is_empty() {
        reg.worlds.clone()
    } else {
        own
    }
}

/// Lowercase WorldMetadata that feeds the UI dropdown (big_parser
/// 0x144f40780 reflection table). Enums are INTEGERS here ("ACTIVE"->1,
/// "OpenWorld"->1, worldPopulationStatus->1); extra keys not in the model
/// (name, regionId) drop the whole object on strict parse -> dropdown 0/0.
fn login_world_dropdown(world: &Value) -> Value {
    let maintenance = is_status(world, "MAINTENANCE");
    json!({
        "worldId": field_or(world, "id", AZOTH_WORLD_ID),
        "type": 1,
        "status": 1,
        "publicStatusCode": 1,
        "worldMetrics": {
            "worldAgeDays": 1,
            "queueSize": 0,
            "queueWaitTimeSec": 0,
            "worldPopulationStatus": 1
        },
        "publicName": field_or(world, "displayName", ""),
        "version": field_or(world, "version", "1.0.0"),
        "maxAccountCharacters": 4,
        "worldSet": field_or(world, "worldSet", ""),
        "transferToRegion": "",
        "isFull": false,
        "isRecommended": !maintenance,
    })
}

/// PascalCase world for the LoginInfoList create-character gate
/// (FUN_1474e42e0). String enums here: WorldStatus="ACTIVE" +
/// WorldType="OpenWorld" + PublicStatusCode=0 is the combo that passes
/// the candidate gate FUN_1464460d0 ((psc & 0xffffe8b7) == 0).
fn login_world_gate(world: &Value) -> Value {
    let maintenance = is_status(world, "MAINTENANCE");
    json!({
        "WorldId": field_or(world, "id", AZOTH_WORLD_ID),
        "WorldName": field_or(world, "name", AZOTH_WORLD_NAME),
        "PublicName": field_or(world, "displayName", ""),
        "WorldStatus": field_or(world, "status", "ACTIVE"),
        "WorldType": wire_world_type(str_field(world, "type")),
        "WorldSet": field_or(world, "worldSet", ""),
        "WorldVersion": field_or(world, "version", "1.0.0"),
        "PublicStatusCode": 0,
        "MaxAccountCharacters": 4,
        "MaxConnectionCount": field_or(world, "maxPlayers", 2500),
        "ConnectionCount": 0,
        "IsFull": false,
        "IsRecommended": !maintenance,
        "TransferToRegion": "",
        "WorldMetrics": {
            "WorldAgeDays": 1,
            "QueueSize": 0,
            "QueueWaitTimeSec": 0,
            "WorldPopulationStatus": 1
        },
    })
}

/// PascalCase CharacterMetadata (FUN_1474e1f60).
///
/// The NAME must also vary per instance for the default seed. A derived
/// CharacterId with the default name produced a level-1 placeholder called
/// `Azoth_Dev` on a second client, and the client showed it in the panel but
/// would not start a login from it - the Play button did nothing, so that client
/// never opened a REP socket at all (measured 2026-10-22, screenshots of both
/// windows).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FtueState {
    /// A new character that still has to play the FTUE.
    Fresh,
    /// The character skips or has passed the FTUE.
    Completed,
}

impl FtueState {
    fn is_completed(self) -> bool {
        matches!(self, Self::Completed)
    }

    fn is_fresh_start(self) -> bool {
        matches!(self, Self::Fresh)
    }
}

pub(crate) fn character_metadata(
    character_id: &str,
    name: &str,
    persona_id: &str,
    world_id: &Value,
    ftue: FtueState,
) -> Value {
    let now = utc_iso_now();
    json!({
        "CharacterId": character_id,
        "Name": name,
        "NormalizedName": name.to_lowercase(),
        "PersonaId": persona_id,
        "WorldId": world_id,
        "CreatedDate": now,
        "ModifiedDate": now,
        "NameModifiedDate": now,
        "NameLatentDate": now,
        "NeedsTransferDate": now,
        "TransferDate": now,
        "RegionTransferDate": now,
        "LocationGroupId": "",
        "LocationId": "",
        "MustRenameReason": "",
        "OwnerState": "",
        "PublishedData": "",
        "PublishedSource": "",
        "PublishedElapsedSeconds": 0,
        "PublishedSocialSource": "",
        "PublishedSocialElapsedSeconds": 0,
        "SocialData": "",
        "TransferCrossRegionCooldownEndTime": 0,
        "TransferFreeCooldownEndTime": 0,
        "TransferData": "",
        "TransferReason": "",
        "FtueCompleted": ftue.is_completed(),
        "IsFreshStart": ftue.is_fresh_start(),
        "IsNameLatent": false,
        "IsTrialOwner": false,
        "MustRename": false,
        "NeedsTransfer": false,
        "Transferrable": false,
    })
}

/// Default local character for one game instance, bound to the region's world.
pub(crate) fn seed_character(world: &Value, instance: Option<i64>) -> Value {
    let default_name =
        str_field(world, "characterName").unwrap_or(everfall_identity::DEFAULT_CHARACTER_NAME);
    character_metadata(
        &character_for_instance(instance),
        &character_name_for_instance(instance, default_name),
        &persona_for_instance(instance),
        &field_or(world, "id", AZOTH_WORLD_ID),
        FtueState::Completed,
    )
}

/// Characters of one persona: the local default seed first, then persisted ones.
fn characters_for(world: &Value, instance: Option<i64>, store: &CharacterStore) -> Vec<Value> {
    let persona_id = persona_for_instance(instance);
    let seed = seed_character(world, instance);
    let seed_id = seed
        .get("CharacterId")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let records = store.records();
    let deleted = records.deleted;
    let is_deleted = |id: &str| deleted.iter().any(|entry| entry == id);
    let mut characters = Vec::new();
    let stored_has_seed = records.characters.iter().any(|character| {
        character.get("CharacterId").and_then(Value::as_str) == Some(seed_id.as_str())
    });
    if !stored_has_seed && !is_deleted(&seed_id) {
        characters.push(seed);
    }
    for character in records.characters {
        let id = character
            .get("CharacterId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let owner = character
            .get("PersonaId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if owner == persona_id && !is_deleted(&id) {
            characters.push(character);
        }
    }
    characters
}

/// GetLoginInfoResult body - TWO schemas in one document, both proven on the
/// live client (FUN_1474e01e0 / FUN_1474e42e0 / FUN_144f40780):
///
/// * top-level lowercase `worlds`/`recommendedWorlds` -> the UI dropdown,
/// * top-level `LoginInfoList` OBJECT (not array) whose PascalCase `Worlds`
///   + `Characters` feed the create-character gate.
///
/// `region_id` scopes the lists to that region's worlds.
pub(crate) fn getlogininfo_doc(
    reg: &Registry,
    region_id: Option<&str>,
    instance: Option<i64>,
    store: &CharacterStore,
) -> Value {
    let worlds = worlds_for_region(reg, region_id);
    // Bind the default seed to a world this response lists. active_world() is
    // the first ACTIVE world globally (EU). A US West login then renders that
    // character as "world unavailable" and the Play button does nothing.
    let fallback_world = active_world(reg, None).cloned();
    let world = if worlds.is_empty() {
        fallback_world.unwrap_or_else(|| Value::Object(Map::new()))
    } else {
        worlds[0].clone()
    };
    let dropdown_worlds: Vec<Value> = if worlds.is_empty() {
        vec![login_world_dropdown(&world)]
    } else {
        worlds.iter().map(login_world_dropdown).collect()
    };
    let gate_worlds: Vec<Value> = if worlds.is_empty() {
        vec![login_world_gate(&world)]
    } else {
        worlds.iter().map(login_world_gate).collect()
    };
    json!({
        "worlds": dropdown_worlds,
        "recommendedWorlds": [],
        "LoginInfoList": {
            "Worlds": gate_worlds,
            "Characters": characters_for(&world, instance, store),
            "MaxChannelCharacters": 4,
            "CrossRegionTransferCooldownMins": 0,
            "NameReservations": [],
            "PendingWorldMerges": [],
        }
    })
}

pub(crate) fn motd_doc(reg: &Registry) -> Value {
    let mut worlds = Map::new();
    let mut world_sets = Map::new();
    for world in &reg.worlds {
        let announcement = if is_status(world, "MAINTENANCE") {
            field_or(world, "announcement", "")
        } else {
            Value::from("")
        };
        let mut doc = Map::new();
        doc.insert("announcement".to_owned(), announcement);
        for locale in LOCALES {
            doc.insert(format!("{locale}-announcement"), Value::from(""));
        }
        doc.insert("warning".to_owned(), Value::from(""));
        for locale in LOCALES {
            doc.insert(format!("{locale}-warning"), Value::from(""));
        }
        worlds.insert(
            dict_key(field_or(world, "id", AZOTH_WORLD_ID)),
            Value::Object(doc),
        );
        world_sets.insert(
            dict_key(field_or(world, "worldSet", "")),
            json!({ "setName": field_or(world, "displayName", "") }),
        );
    }
    let region_announcement = reg
        .regions
        .iter()
        .find(|region| is_status(region, "ACTIVE"))
        .map_or_else(
            || Value::from(""),
            |region| field_or(region, "announcement", ""),
        );
    let mut global = Map::new();
    global.insert("title".to_owned(), region_announcement);
    for locale in LOCALES {
        global.insert(format!("{locale}-title"), Value::from(""));
    }
    global.insert("description".to_owned(), Value::from(""));
    for locale in LOCALES {
        global.insert(format!("{locale}-description"), Value::from(""));
    }
    json!({
        "worlds": worlds,
        "worldSets": world_sets,
        "globalAnnouncement": global,
    })
}

pub(crate) fn motd_body(discovery_dir: &Path, cache: &Mutex<Option<Arc<Registry>>>) -> Vec<u8> {
    let reg = load(discovery_dir, cache);
    format!("{}\n", json::dumps(&motd_doc(&reg))).into_bytes()
}
