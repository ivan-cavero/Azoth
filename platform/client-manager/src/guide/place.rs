//! Put a player's server actor at a point through the local world control channel.
use crate::{
    client::{self, Result, Slot},
    ports,
    world_control::{self, PlaceOutcome},
};
use serde_json::{Value, json};

/// Put a player on the server at `x,y` through the local world control channel.
pub(crate) fn place_on_server(slot: Slot, x: f32, y: f32) -> Result<Value> {
    if !x.is_finite() || !y.is_finite() {
        return Err("Place coordinates must be finite".into());
    }
    let pid = client::pid(slot)?;
    let port = ports::game(pid)?.ok_or_else(|| format!("place: client {slot} has no game port"))?;
    let session = world_control::session_for_port(port).ok_or_else(|| {
        format!("place: no single live world session for client {slot} on port {port}")
    })?;
    match world_control::place_session(session, x, y) {
        Some(PlaceOutcome::Placed) => Ok(json!({"ok": true, "client": slot, "x": x, "y": y})),
        Some(PlaceOutcome::Rejected(reason)) => {
            Ok(json!({"ok": false, "client": slot, "x": x, "y": y, "reason": reason}))
        }
        None => Err("place: the world server did not answer".into()),
    }
}
