//! GET /prod/game/worlds/list/... = ListWorlds (the world list, shape RE'd).
//!
//! RE (NewWorld.exe .rdata path table @0x84ff388):
//!     /prod/game/worlds/list/jwt/omni | /jwt | (bare)
//! These are the REST paths of the `ListWorlds` operation, whose response model
//! is `ListWorldsResponseBody`.
//!
//! Body comes from the central registry (data/worlds.json).
//! Override: <discovery_dir>/worlds_list.json served verbatim.

use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::json;
use crate::registry::{Registry, load, worlds_list_doc};
use crate::routes::override_bytes;

pub(crate) const OVERRIDE_NAME: &str = "worlds_list.json";

pub(crate) fn worlds_list_response(
    discovery_dir: &Path,
    reg_cache: &Mutex<Option<Arc<Registry>>>,
) -> Vec<u8> {
    if let Some(bytes) = override_bytes(discovery_dir, OVERRIDE_NAME) {
        return bytes;
    }
    let reg = load(discovery_dir, reg_cache);
    format!("{}\n", json::dumps(&worlds_list_doc(&reg))).into_bytes()
}

pub(crate) fn is_worlds_list_path(path: &str) -> bool {
    path.split_once('?')
        .map_or(path, |(before, _)| before)
        .contains("/game/worlds/list")
}
