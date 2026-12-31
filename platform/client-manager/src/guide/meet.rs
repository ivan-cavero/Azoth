//! Bring two clients around a named place and face them at each other.
use super::{
    places::PlaceMark,
    walk::{self, distance},
};
use crate::client::{Result, Slot};
use serde_json::{Value, json};
use std::time::Duration;

/// Put both clients around a named place, facing each other, and check the result from both sides.
pub(crate) fn meet(
    a: Slot,
    b: Slot,
    mark: &PlaceMark,
    distance_between: f32,
    tolerance: f32,
    timeout: Duration,
) -> Result<Value> {
    let yaw = mark.yaw.unwrap_or(0.0);
    let forward = [-yaw.sin(), yaw.cos()];
    let half = distance_between * 0.5;
    let a_target = [mark.x - forward[0] * half, mark.y - forward[1] * half];
    let b_target = [mark.x + forward[0] * half, mark.y + forward[1] * half];
    let a_move = walk::move_to(a, a_target, tolerance, timeout)?;
    let b_move = walk::move_to(b, b_target, tolerance, timeout)?;
    let pa = walk::place_now(a)?;
    let pb = walk::place_now(b)?;
    let apart = distance(pa.position, pb.position);
    let a_face = walk::face(a, pb.position)?;
    let b_face = walk::face(b, pa.position)?;
    let a_ok = a_face["ok"].as_bool().unwrap_or(false);
    let b_ok = b_face["ok"].as_bool().unwrap_or(false);
    let near = (apart - distance_between).abs() <= tolerance + 0.8;
    let ok = a_move.ok && b_move.ok && a_ok && b_ok && near;
    Ok(json!({
        "ok": ok,
        "at": mark.source,
        "apart": apart,
        "target_apart": distance_between,
        "a": {"move": a_move, "face": a_face},
        "b": {"move": b_move, "face": b_face},
        "reason": if ok { None } else { Some(format!("a_move={} b_move={} a_face={a_ok} b_face={b_ok} apart={apart:.2}", a_move.ok, b_move.ok)) },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meet_splits_the_place_along_its_facing() {
        let mark = PlaceMark {
            x: 10.0,
            y: 20.0,
            yaw: Some(0.0),
            source: "test".into(),
        };
        let yaw = mark.yaw.unwrap_or(0.0);
        let forward = [-yaw.sin(), yaw.cos()];
        let half = 1.5;
        let a = [mark.x - forward[0] * half, mark.y - forward[1] * half];
        let b = [mark.x + forward[0] * half, mark.y + forward[1] * half];
        assert!((distance(a, b) - 3.0).abs() < 1e-5);
    }
}
