//! Closed-loop walking, turning and facing from the server's body place and screen hints.
use super::places::resolve_route;
use crate::{
    capture,
    client::{self, Result, Slot},
    control, input, ports, server,
    vision::{self, Change, Sight},
};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    f32::consts::{PI, TAU},
    thread,
    time::{Duration, Instant},
};

/// Mouse counts for a radian; measured 500 counts = 0.4364 rad and positive dx lowers yaw (2026-12-30).
const YAW_COUNTS_PER_RAD: f32 = -1_145.0;
/// Close enough in yaw for a walking step.
const TURN_RAD: f32 = 0.06;
/// Short walking steps keep the camera and velocity checks under their limits.
const STEP_MS: u64 = 240;
/// A step this short is waiting for the client to catch up, not a wall.
const PROGRESS_M: f32 = 0.08;
/// How long a turn waits for the server to log the new camera.
const PLACE_WAIT: Duration = Duration::from_millis(500);
/// A client that just reloaded loses its game port or fresh place for a moment.
const RELOAD_WAIT: Duration = Duration::from_millis(6_000);

/// What one trip did, including the picture hints used on the way.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct MoveResult {
    pub(crate) ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) reason: Option<String>,
    pub(crate) target: [f32; 2],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) end: Option<[f32; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) distance: Option<f32>,
    pub(crate) ms: u64,
    pub(crate) steps: u32,
    pub(crate) blocked: u32,
    pub(crate) jumps: u32,
    pub(crate) detours: u32,
    pub(crate) backtracks: u32,
    pub(crate) inside: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) vision: Option<Sight>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) picture: Option<String>,
}

impl MoveResult {
    fn new(target: [f32; 2]) -> Self {
        Self {
            ok: false,
            reason: None,
            target,
            end: None,
            distance: None,
            ms: 0,
            steps: 0,
            blocked: 0,
            jumps: 0,
            detours: 0,
            backtracks: 0,
            inside: false,
            vision: None,
            picture: None,
        }
    }
}

pub(super) fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Camera yaw from +y, growing towards -x, that faces `target` from `from`.
pub(super) fn yaw_to(from: [f32; 2], target: [f32; 2]) -> f32 {
    (-(target[0] - from[0])).atan2(target[1] - from[1])
}

pub(super) fn wrap_angle(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// The server's freshest own body place for a client, waiting briefly through a reload.
pub(super) fn place_now(slot: Slot) -> Result<server::Place> {
    let until = Instant::now() + RELOAD_WAIT;
    loop {
        let pid = client::pid(slot)?;
        let port = ports::game(pid)?;
        if let Some(place) = port.and_then(|port| server::place(port, control::now_ms())) {
            return Ok(place);
        }
        if Instant::now() >= until {
            return Err(match port {
                Some(_) => format!(
                    "no_place: the server has no fresh place for client {slot}; is it in the world?"
                ),
                None => format!("no_place: client {slot} has no game port"),
            }
            .into());
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn wait_after(slot: Slot, at_ms: u64) -> Result<server::Place> {
    let until = Instant::now() + PLACE_WAIT;
    loop {
        let place = place_now(slot)?;
        if place.at_ms > at_ms || Instant::now() >= until {
            return Ok(place);
        }
        thread::sleep(Duration::from_millis(35));
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "mouse counts and their ratio fit easily in f32"
)]
fn turn_to(slot: Slot, target_yaw: f32, deadline: Instant) -> Result<f32> {
    let mut gain = YAW_COUNTS_PER_RAD;
    let mut place = place_now(slot)?;
    let mut best = f32::INFINITY;
    for _ in 0..10 {
        if Instant::now() >= deadline {
            return Err("timeout: could not finish a turn".into());
        }
        let error = wrap_angle(target_yaw - place.yaw);
        if error.abs() <= TURN_RAD {
            return Ok(place.yaw);
        }
        best = best.min(error.abs());
        let raw = (error * gain).round();
        let counts = (raw as i32).clamp(-4_000, 4_000);
        let counts = if counts == 0 {
            if error > 0.0 { 1 } else { -1 }
        } else {
            counts
        };
        let before_yaw = place.yaw;
        let before_at = place.at_ms;
        input::post("look", slot, &[counts.to_string(), "0".to_owned()])?;
        let _ = wait_after(slot, before_at)?;
        thread::sleep(Duration::from_millis(110));
        place = place_now(slot)?;
        let actually = wrap_angle(place.yaw - before_yaw);
        if actually.abs() > 0.015 && counts.abs() >= 20 {
            let measured = counts as f32 / actually;
            if measured.is_finite() && measured.abs() > 250.0 && measured.abs() < 3_500.0 {
                gain = measured;
            }
        }
    }
    let error = wrap_angle(target_yaw - place.yaw);
    if error.abs() <= TURN_RAD * 2.0 {
        Ok(place.yaw)
    } else {
        Err(format!("turn_timeout: yaw error {error:.2} rad (best {best:.2})").into())
    }
}

fn wait_still(slot: Slot, limit: Duration) -> Result<server::Place> {
    let until = Instant::now() + limit;
    loop {
        let place = place_now(slot)?;
        if !place.moving || Instant::now() >= until {
            return Ok(place);
        }
        thread::sleep(Duration::from_millis(35));
    }
}

fn walk_distance(slot: Slot, ms: u64) -> Result<f32> {
    let before = place_now(slot)?;
    input::post("key", slot, &["w".to_owned(), ms.to_string()])?;
    thread::sleep(Duration::from_millis(85));
    let after = wait_still(slot, Duration::from_millis(250))?;
    Ok(distance(before.position, after.position))
}

fn jump_once(slot: Slot) -> Result<()> {
    input::post("key", slot, &["space".to_owned(), "55".to_owned()])?;
    thread::sleep(Duration::from_millis(220));
    Ok(())
}

fn snap(slot: Slot, result: &mut MoveResult) {
    if result.picture.is_none() {
        result.picture = capture::capture(slot).ok();
    }
}

fn fail(slot: Slot, result: &mut MoveResult, started: Instant, reason: String) {
    result.reason = Some(reason);
    snap(slot, result);
    result.ms = started.elapsed().as_millis() as u64;
}

/// Walk to a server coordinate in a closed loop, watching position and the screen.
#[expect(
    clippy::too_many_lines,
    reason = "one closed-loop walk keeps its position, vision and recovery decisions together"
)]
pub(crate) fn move_to(
    slot: Slot,
    target: [f32; 2],
    tolerance: f32,
    timeout: Duration,
) -> Result<MoveResult> {
    let started = Instant::now();
    let deadline = started + timeout;
    let mut result = MoveResult::new(target);
    let mut place = place_now(slot)?;
    let mut stuck = 0u32;
    let mut jumped_this_stop = false;
    let mut previous_scene: Option<vision::Scene> = None;
    loop {
        let here = place.position;
        let dist = distance(here, target);
        result.end = Some(here);
        result.distance = Some(dist);
        if dist <= tolerance {
            result.ok = true;
            result.ms = started.elapsed().as_millis() as u64;
            return Ok(result);
        }
        if Instant::now() >= deadline {
            fail(
                slot,
                &mut result,
                started,
                format!(
                    "timeout after {:.1} s, {:.2} m from target",
                    timeout.as_secs_f32(),
                    dist
                ),
            );
            return Ok(result);
        }
        let goal = yaw_to(here, target);
        if let Err(e) = turn_to(slot, goal, deadline) {
            fail(slot, &mut result, started, e.to_string());
            return Ok(result);
        }
        place = place_now(slot)?;
        let before = place;
        input::post("key", slot, &["w".to_owned(), STEP_MS.to_string()])?;
        thread::sleep(Duration::from_millis(85));
        place = wait_after(slot, before.at_ms)?;
        if let Ok(still) = wait_still(slot, Duration::from_millis(250)) {
            place = still;
        }
        let after_scene = vision::look(slot).ok();
        let mut screen_change: Option<Change> = None;
        if let Some(view) = after_scene {
            result.vision = Some(view.sight.clone());
            result.inside = view.sight.inside_hint;
            if let Some(old) = &previous_scene {
                screen_change = Some(vision::compare(old, &view));
            }
            previous_scene = Some(view);
        }
        let moved = distance(before.position, place.position);
        let closer = distance(before.position, target) - distance(place.position, target);
        result.steps += 1;
        if closer >= PROGRESS_M * 0.5 {
            stuck = 0;
            jumped_this_stop = false;
            continue;
        }
        result.blocked += 1;
        stuck += 1;
        let view_says_inside = result.vision.as_ref().is_some_and(|s| s.inside_hint);
        let screen_still = screen_change
            .as_ref()
            .is_none_or(|c| c.changed_percent < 1.5);
        if stuck > 7 {
            let reason = format!(
                "stuck after {:.2} m at {:.2},{:.2} (moved {:.2} m, screen changed {} )",
                dist,
                place.position[0],
                place.position[1],
                moved,
                if screen_still { "little" } else { "some" }
            );
            fail(slot, &mut result, started, reason);
            return Ok(result);
        }
        if view_says_inside && result.backtracks < 2 {
            let away = wrap_angle(goal + PI);
            if turn_to(slot, away, deadline).is_ok() && walk_distance(slot, 320)? >= PROGRESS_M {
                result.backtracks += 1;
                place = place_now(slot)?;
                stuck = 0;
                jumped_this_stop = false;
                continue;
            }
        }
        if !jumped_this_stop {
            jump_once(slot)?;
            jumped_this_stop = true;
            if walk_distance(slot, 300)? >= PROGRESS_M {
                result.jumps += 1;
                place = place_now(slot)?;
                stuck = 0;
                jumped_this_stop = false;
                continue;
            }
        }
        let current = place_now(slot)?;
        let mut went_aside = false;
        for side in [1.0_f32, -1.0_f32] {
            if Instant::now() >= deadline {
                break;
            }
            let side_yaw = wrap_angle(current.yaw + side * 0.95);
            if turn_to(slot, side_yaw, deadline).is_err() {
                continue;
            }
            if walk_distance(slot, 300)? >= PROGRESS_M {
                result.detours += 1;
                place = place_now(slot)?;
                stuck = 0;
                jumped_this_stop = false;
                went_aside = true;
                break;
            }
        }
        if went_aside {
            continue;
        }
        if result.backtracks < 3 {
            let away = wrap_angle(goal + PI);
            if turn_to(slot, away, deadline).is_ok() && walk_distance(slot, 380)? >= PROGRESS_M {
                result.backtracks += 1;
                place = place_now(slot)?;
                stuck = 0;
                jumped_this_stop = false;
            }
        }
    }
}

fn route_points(target: [f32; 2], route: Option<&str>) -> Result<Vec<[f32; 2]>> {
    let mut points = Vec::new();
    if let Some(name) = route {
        let mark = resolve_route(name)?;
        if mark.points.is_empty() {
            return Err(format!("Route {name} has no points").into());
        }
        points.extend(mark.points);
    }
    if points
        .last()
        .is_none_or(|last| distance(*last, target) > 0.05)
    {
        points.push(target);
    }
    Ok(points)
}

/// Walk one client to `target`, optionally through a named route's waypoints first.
pub(crate) fn go_via(
    slot: Slot,
    target: [f32; 2],
    route: Option<&str>,
    tolerance: f32,
    timeout: Duration,
) -> Result<Value> {
    let points = route_points(target, route)?;
    if points.len() == 1 {
        let mut value = serde_json::to_value(move_to(slot, target, tolerance, timeout)?)?;
        if let Some(name) = route {
            value["route"] = json!(name);
        }
        return Ok(value);
    }
    let started = Instant::now();
    let mut total = MoveResult::new(target);
    total.ok = true;
    for (index, point) in points.iter().enumerate() {
        let left = timeout.saturating_sub(started.elapsed());
        if left.is_zero() {
            total.ok = false;
            total.reason = Some(format!("timeout before waypoint {}", index + 1));
            break;
        }
        let leg = move_to(slot, *point, tolerance, left)?;
        total.steps += leg.steps;
        total.blocked += leg.blocked;
        total.jumps += leg.jumps;
        total.detours += leg.detours;
        total.backtracks += leg.backtracks;
        total.inside |= leg.inside;
        total.end = leg.end;
        total.distance = leg.distance;
        if leg.vision.is_some() {
            total.vision = leg.vision;
        }
        if leg.picture.is_some() {
            total.picture = leg.picture;
        }
        if !leg.ok {
            total.ok = false;
            total.reason = Some(format!(
                "waypoint {} ({:.2},{:.2}): {}",
                index + 1,
                point[0],
                point[1],
                leg.reason.unwrap_or_default()
            ));
            break;
        }
    }
    total.target = target;
    total.ms = started.elapsed().as_millis() as u64;
    let mut value = serde_json::to_value(total)?;
    if let Some(name) = route {
        value["route"] = json!(name);
    }
    Ok(value)
}

/// Turn one client towards a coordinate using the server's yaw reading.
pub(crate) fn face(slot: Slot, target: [f32; 2]) -> Result<Value> {
    let place = place_now(slot)?;
    let goal = yaw_to(place.position, target);
    let mut turn = turn_to(slot, goal, Instant::now() + Duration::from_secs(5));
    if turn.is_err() {
        thread::sleep(Duration::from_millis(200));
        turn = turn_to(slot, goal, Instant::now() + Duration::from_secs(5));
    }
    let place = place_now(slot)?;
    let error = wrap_angle(goal - place.yaw).abs();
    let distance = distance(place.position, target);
    let ok = turn.is_ok() && error <= TURN_RAD * 2.0;
    Ok(json!({
        "ok": ok,
        "yaw": place.yaw,
        "target_yaw": goal,
        "error_rad": error,
        "distance": distance,
        "reason": turn.err().map(|e| e.to_string()),
    }))
}

/// Turn one client towards another client's server place.
pub(crate) fn face_slot(slot: Slot, other: Slot) -> Result<Value> {
    let other_place = place_now(other)?;
    face(slot, other_place.position)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaw_faces_a_point_from_the_clients_forward_vector() {
        let yaw = yaw_to([0.0, 0.0], [0.0, 10.0]);
        assert!(yaw.abs() < 1e-5);
        let east = yaw_to([0.0, 0.0], [-10.0, 0.0]);
        assert!((east - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        let west = yaw_to([0.0, 0.0], [10.0, 0.0]);
        assert!((west + std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    }

    #[test]
    fn wrapped_angles_stay_in_one_turn() {
        assert!(
            (wrap_angle(3.0 * PI) - PI).abs() < 1e-4 || (wrap_angle(3.0 * PI) + PI).abs() < 1e-4
        );
        assert!(wrap_angle(-1.5 * PI).abs() <= PI);
    }
}
