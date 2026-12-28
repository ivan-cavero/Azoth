//! Comparison of a scene's two input-timeline recordings for `efm verdict` and `efm show`.
use crate::{
    client::Result,
    scene::{self, Frame, IdentityEntry, Recording, Run, Step},
};
use std::path::Path;

/// Horizontal gap at rest above which the other client's copy is too far from the owner.
const REST_APART_M: f64 = 0.5;
/// Height gap at rest above which the other client's copy is at another height.
const REST_HEIGHT_M: f64 = 0.3;
/// Both recordings sample every 50 ms; a step in each is 0.02 m of movement.
const STILL_STEP_M: f64 = 0.02;
/// Owner and copy must both be still this long before a sample counts as at rest.
const STILL_WINDOW_MS: i64 = 500;
/// Median lagged distance for a body to count as following the actor. In fire-wall the
/// identity's place body sits 3.3-3.5 m from the actor; wall, with a 2.5 m worst gap, is 0.80 m.
const PLACE_FOLLOW_MEDIAN_M: f64 = 1.5;
/// Both recordings sample every 50 ms: one step at each end is 100 ms, plus one step margin.
const ANIM_LENGTH_TOLERANCE_MS: i64 = 150;
/// Start difference after subtracting the measured delay; three 50 ms samples.
const ANIM_START_TOLERANCE_MS: i64 = 150;
/// Missing or extra runs shorter than three 50 ms samples are transitions (9:5055 lasts
/// 33-66 ms and can be absent from one recording without changing the action).
const MIN_ACTION_RUN_MS: i64 = 150;
/// Steering jitter measured up to 7 degrees; 15 degrees is a visibly different way.
const DIRECTION_TOLERANCE_DEG: f64 = 15.0;
/// Shorter owner moves do not have a reliable direction.
const DIRECTION_MIN_MOVE_M: f64 = 0.5;
const MAX_LINES: usize = 20;
const MAX_SHOW_ROWS: usize = 20;
const UNCLEAR: &str = "cannot tell which body is the other player";

/// The result of comparing a scene; `Unclear` exits 2 and prints [`unclear_text`].
#[derive(Debug)]
pub(crate) enum Outcome {
    Pass(String),
    Fail(String),
    Unclear,
}

#[derive(Debug)]
struct Diff {
    time: i64,
    text: String,
}

fn median_i64(values: &mut [i64]) -> Option<i64> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    Some(values[values.len() >> 1])
}

fn median_f64(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    Some(values[values.len() >> 1])
}

fn horizontal_distance(a: &[f64; 3], b: &[f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

fn is_action_run(run: &Run) -> bool {
    if run.name == "rest" {
        return false;
    }
    let kind = run
        .name
        .split(':')
        .next()
        .and_then(|kind| kind.parse::<i64>().ok());
    kind.is_some_and(|kind| matches!(kind, 6 | 9 | 32 | 35 | 36 | 38 | 43 | 44 | 45))
}

fn fit(owner: &Run, watcher: &Run) -> bool {
    owner.name == watcher.name
        && watcher.first - owner.first > -150
        && watcher.first - owner.first < 1000
}

fn match_runs(owner: &[Run], watcher: &[Run]) -> Vec<(Option<Run>, Option<Run>)> {
    let mut table = vec![vec![0usize; watcher.len() + 1]; owner.len() + 1];
    for i in (0..owner.len()).rev() {
        for j in (0..watcher.len()).rev() {
            let diagonal = if fit(&owner[i], &watcher[j]) {
                1 + table[i + 1][j + 1]
            } else {
                0
            };
            table[i][j] = table[i + 1][j].max(table[i][j + 1]).max(diagonal);
        }
    }
    let mut pairs = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < owner.len() || j < watcher.len() {
        if i < owner.len()
            && j < watcher.len()
            && fit(&owner[i], &watcher[j])
            && table[i][j] == 1 + table[i + 1][j + 1]
        {
            pairs.push((Some(owner[i].clone()), Some(watcher[j].clone())));
            i += 1;
            j += 1;
        } else if j >= watcher.len() || (i < owner.len() && table[i + 1][j] >= table[i][j + 1]) {
            pairs.push((Some(owner[i].clone()), None));
            i += 1;
        } else {
            pairs.push((None, Some(watcher[j].clone())));
            j += 1;
        }
    }
    pairs
}

fn measure_delay(actor: &Recording, watcher: &Recording, own: &str, seen: &str) -> i64 {
    let mut diffs = Vec::new();
    for layer in 0..=2 {
        let owner = scene::runs(actor, own, layer)
            .into_iter()
            .filter(|run| run.name != "rest" && !run.name.starts_with("30:"))
            .collect::<Vec<_>>();
        let other = scene::runs(watcher, seen, layer)
            .into_iter()
            .filter(|run| run.name != "rest" && !run.name.starts_with("30:"))
            .collect::<Vec<_>>();
        for (owner, other) in match_runs(&owner, &other) {
            if let (Some(owner), Some(other)) = (owner, other)
                && owner.first > actor.frames[0].ms + 100
            {
                diffs.push(other.first - owner.first);
            }
        }
    }
    median_i64(&mut diffs).unwrap_or(0)
}

fn place_follows(actor: &Recording, watcher: &Recording, place: &str, delay: i64) -> bool {
    let first = actor.frames[0].ms;
    let last = actor.frames[actor.frames.len() - 1].ms;
    let mut distances = Vec::new();
    let mut present = 0usize;
    for frame in &watcher.frames {
        let Some(position) = frame.others.get(place) else {
            continue;
        };
        present += 1;
        let at = frame.ms - delay;
        if at < first || at > last {
            continue;
        }
        distances.push(horizontal_distance(position, &actor.at(at).feet));
    }
    if present * 2 < watcher.frames.len() {
        return false;
    }
    median_f64(&mut distances).is_some_and(|median| median <= PLACE_FOLLOW_MEDIAN_M)
}

fn yaw(frame: &Frame) -> f64 {
    2.0 * frame.camera_turn[2].atan2(frame.camera_turn[3])
}

fn along(from: &[f64; 3], to: &[f64; 3], yaw: f64) -> (f64, f64) {
    let x = to[0] - from[0];
    let y = to[1] - from[1];
    let (sin, cos) = yaw.sin_cos();
    (-sin * x + cos * y, cos * x + sin * y)
}

fn place_at(watcher: &Recording, place: &str, ms: i64) -> Option<[f64; 3]> {
    watcher.at(ms).others.get(place).copied()
}

fn movement(owner: (f64, f64), other: (f64, f64)) -> String {
    format!(
        "owner {:.2} fwd {:.2} right, other {:.2} fwd {:.2} right",
        owner.0, owner.1, other.0, other.1
    )
}

fn push_anim_diffs(
    diffs: &mut Vec<Diff>,
    actor: &Recording,
    watcher: &Recording,
    own: &str,
    seen: &str,
    delay: i64,
    t0: i64,
) {
    for layer in 0..=2 {
        let owner = scene::runs(actor, own, layer)
            .into_iter()
            .filter(is_action_run)
            .collect::<Vec<_>>();
        let other = scene::runs(watcher, seen, layer)
            .into_iter()
            .filter(is_action_run)
            .collect::<Vec<_>>();
        for (owner, other) in match_runs(&owner, &other) {
            match (owner, other) {
                (Some(owner), Some(other)) => {
                    let length = other.length() - owner.length();
                    if length.abs() > ANIM_LENGTH_TOLERANCE_MS {
                        diffs.push(Diff {
                            time: owner.first - t0,
                            text: format!(
                                "anim {}: owner {} ms, other {} ms (length {:+} ms)",
                                owner.name,
                                owner.length(),
                                other.length(),
                                length
                            ),
                        });
                    }
                    let start = other.first - owner.first - delay;
                    if start.abs() > ANIM_START_TOLERANCE_MS {
                        diffs.push(Diff {
                            time: owner.first - t0,
                            text: format!(
                                "anim {}: owner at {}, other at {} ({} ms after delay {delay})",
                                owner.name,
                                owner.first - t0,
                                other.first - t0,
                                other.first - owner.first
                            ),
                        });
                    }
                }
                (Some(owner), None) => {
                    if owner.length() >= MIN_ACTION_RUN_MS {
                        diffs.push(Diff {
                            time: owner.first - t0,
                            text: format!(
                                "anim {}: owner {} ms, other missing",
                                owner.name,
                                owner.length()
                            ),
                        });
                    }
                }
                (None, Some(other)) => {
                    if other.length() >= MIN_ACTION_RUN_MS {
                        diffs.push(Diff {
                            time: other.first - t0,
                            text: format!(
                                "anim {}: owner missing, other {} ms",
                                other.name,
                                other.length()
                            ),
                        });
                    }
                }
                (None, None) => {}
            }
        }
    }
}

fn last_weapon_run(recording: &Recording, body: &str) -> Option<Run> {
    scene::runs(recording, body, 1)
        .into_iter()
        .rfind(|run| run.name.starts_with("43:"))
}

fn push_weapon_diff(
    diffs: &mut Vec<Diff>,
    actor: &Recording,
    watcher: &Recording,
    own: &str,
    seen: &str,
    t0: i64,
) {
    let owner = last_weapon_run(actor, own);
    let other = last_weapon_run(watcher, seen);
    let same = match (&owner, &other) {
        (None, None) => true,
        (Some(owner), Some(other)) => owner.name == other.name,
        _ => false,
    };
    if same {
        return;
    }
    let name = |run: &Option<Run>| run.as_ref().map_or("none".to_owned(), |r| r.name.clone());
    let time = match (&owner, &other) {
        (Some(owner), Some(other)) => owner.first.max(other.first),
        (Some(owner), None) => owner.first,
        (None, Some(other)) => other.first,
        (None, None) => t0,
    };
    diffs.push(Diff {
        time: time - t0,
        text: format!(
            "weapon state: owner {}, other {}",
            name(&owner),
            name(&other)
        ),
    });
}

fn still_for_owner(actor: &Recording, until: i64) -> bool {
    let first = actor.frames[0].ms;
    if until - first < STILL_WINDOW_MS {
        return false;
    }
    let mut moved = first;
    for pair in actor.frames.windows(2) {
        let [previous, current] = pair else {
            continue;
        };
        if current.ms > until {
            break;
        }
        if horizontal_distance(&previous.feet, &current.feet) > STILL_STEP_M {
            moved = current.ms;
        }
    }
    until - moved >= STILL_WINDOW_MS
}

fn still_for_place(watcher: &Recording, place: &str, until: i64) -> bool {
    let mut first = None;
    let mut previous: Option<(i64, [f64; 3])> = None;
    let mut moved = None;
    for frame in &watcher.frames {
        if frame.ms > until {
            break;
        }
        let Some(position) = frame.others.get(place).copied() else {
            continue;
        };
        first.get_or_insert(frame.ms);
        if let Some((_, old)) = previous
            && horizontal_distance(&old, &position) > STILL_STEP_M
        {
            moved = Some(frame.ms);
        }
        previous = Some((frame.ms, position));
    }
    let Some(first) = first else {
        return false;
    };
    let Some((last, _)) = previous else {
        return false;
    };
    if until - first < STILL_WINDOW_MS || until - last > 100 {
        return false;
    }
    until - moved.unwrap_or(first) >= STILL_WINDOW_MS
}

fn is_rest(actor: &Recording, watcher: &Recording, place: &str, until: i64, delay: i64) -> bool {
    still_for_owner(actor, until) && still_for_place(watcher, place, until + delay)
}

#[expect(
    clippy::too_many_arguments,
    reason = "pure comparison needs both recordings, place, delay and time window"
)]
fn check_actions(
    diffs: &mut Vec<Diff>,
    actor: &Recording,
    watcher: &Recording,
    place: &str,
    delay: i64,
    t0: i64,
    end: i64,
    steps: &[Step],
) {
    let mut actions = steps
        .iter()
        .filter(|step| step.kind != "picture" && step.kind != "look")
        .map(|step| (scene::snap_time(actor, step), step.action.clone()))
        .collect::<Vec<_>>();
    actions.sort_by_key(|(time, _)| *time);
    for (index, (time, label)) in actions.iter().enumerate() {
        let start = (*time).max(t0);
        let until = actions
            .get(index + 1)
            .map_or(end, |(next, _)| (*next).min(end));
        if until <= start {
            continue;
        }
        let actor_start = actor.at(start);
        let actor_end = actor.at(until);
        let angle = yaw(actor_start);
        let owner = along(&actor_start.feet, &actor_end.feet, angle);
        let owner_moved = horizontal_distance(&actor_start.feet, &actor_end.feet);
        let watcher_start = place_at(watcher, place, start + delay);
        let watcher_end = place_at(watcher, place, until + delay);
        if let Some(watcher_end) = watcher_end
            && is_rest(actor, watcher, place, until, delay)
        {
            let gap = horizontal_distance(&actor_end.feet, &watcher_end);
            let dz = (watcher_end[2] - actor_end.feet[2]).abs();
            if gap > REST_APART_M {
                let other = watcher_start.map_or((0.0, 0.0), |watcher_start| {
                    along(&watcher_start, &watcher_end, angle)
                });
                diffs.push(Diff {
                    time: start - t0,
                    text: format!(
                        "{label}: {}, apart {gap:.2} m at rest",
                        movement(owner, other)
                    ),
                });
            }
            if dz > REST_HEIGHT_M {
                diffs.push(Diff {
                    time: start - t0,
                    text: format!(
                        "{label}: height owner {:.2} m, other {:.2} m, {dz:.2} m apart at rest",
                        actor_end.feet[2], watcher_end[2]
                    ),
                });
            }
        }
        if let (Some(watcher_start), Some(watcher_end)) = (watcher_start, watcher_end) {
            let other = along(&watcher_start, &watcher_end, angle);
            let other_moved = horizontal_distance(&watcher_start, &watcher_end);
            if owner_moved >= DIRECTION_MIN_MOVE_M || other_moved >= DIRECTION_MIN_MOVE_M {
                let angle_deg = if owner_moved >= DIRECTION_MIN_MOVE_M && other_moved >= 0.1 {
                    let cos = ((owner.0 * other.0 + owner.1 * other.1)
                        / (owner_moved * other_moved))
                        .clamp(-1.0, 1.0);
                    cos.acos().to_degrees()
                } else {
                    0.0
                };
                let mismatch = if owner_moved >= DIRECTION_MIN_MOVE_M && other_moved < 0.1 {
                    true
                } else if owner_moved >= DIRECTION_MIN_MOVE_M {
                    angle_deg > DIRECTION_TOLERANCE_DEG
                } else {
                    other_moved > DIRECTION_MIN_MOVE_M && owner_moved < 0.1
                };
                if mismatch {
                    let suffix = if owner_moved >= DIRECTION_MIN_MOVE_M && other_moved >= 0.1 {
                        format!(" ({angle_deg:.0} deg)")
                    } else {
                        String::new()
                    };
                    diffs.push(Diff {
                        time: start - t0,
                        text: format!("{label}: {}{suffix}", movement(owner, other)),
                    });
                }
            }
        }
    }
    if let Some(final_place) = place_at(watcher, place, end + delay)
        && is_rest(actor, watcher, place, end, delay)
    {
        let actor_end = actor.at(end);
        let gap = horizontal_distance(&actor_end.feet, &final_place);
        if gap > REST_APART_M {
            diffs.push(Diff {
                time: end - t0,
                text: format!(
                    "final: owner at {:.2},{:.2}, other at {:.2},{:.2}, apart {gap:.2} m at rest",
                    actor_end.feet[0], actor_end.feet[1], final_place[0], final_place[1]
                ),
            });
        }
    }
}

fn worst_moving(actor: &Recording, watcher: &Recording, place: &str, delay: i64) -> (f64, f64) {
    let mut gap = 0.0f64;
    let mut height = 0.0f64;
    for window in actor.frames.windows(2) {
        let [previous, current] = window else {
            continue;
        };
        if horizontal_distance(&previous.feet, &current.feet) <= STILL_STEP_M {
            continue;
        }
        if let Some(position) = place_at(watcher, place, current.ms + delay) {
            gap = gap.max(horizontal_distance(&current.feet, &position));
            height = height.max((position[2] - current.feet[2]).abs());
        }
    }
    (gap, height)
}

fn compare(
    actor: &Recording,
    watcher: &Recording,
    steps: &[Step],
    entry: &IdentityEntry,
) -> Outcome {
    let (Some(own), Some(seen), Some(place)) = (
        entry.own.as_deref(),
        entry.seen.as_deref(),
        entry.place.as_deref(),
    ) else {
        return Outcome::Unclear;
    };
    if !entry.ok || !actor.has_layer(own) || !watcher.has_layer(seen) || !watcher.has_other(place) {
        return Outcome::Unclear;
    }
    let delay = measure_delay(actor, watcher, own, seen);
    if !place_follows(actor, watcher, place, delay) {
        return Outcome::Unclear;
    }
    let t0 = actor.frames[0].ms;
    let end = actor.frames[actor.frames.len() - 1]
        .ms
        .min(watcher.frames[watcher.frames.len() - 1].ms)
        - 200;
    let mut diffs = Vec::new();
    push_anim_diffs(&mut diffs, actor, watcher, own, seen, delay, t0);
    push_weapon_diff(&mut diffs, actor, watcher, own, seen, t0);
    check_actions(&mut diffs, actor, watcher, place, delay, t0, end, steps);
    let (worst_moving_gap, worst_moving_height) = worst_moving(actor, watcher, place, delay);
    diffs.sort_by_key(|diff| diff.time);
    let status = if diffs.is_empty() { "PASS" } else { "FAIL" };
    let more = if diffs.len() > MAX_LINES - 1 {
        format!("; {} differences", diffs.len())
    } else {
        String::new()
    };
    let header = format!(
        "{status} delay {delay} ms; worst moving {worst_moving_gap:.2} m, height {worst_moving_height:.2} m{more}"
    );
    let mut lines = vec![header];
    for diff in diffs.iter().take(MAX_LINES - 1) {
        lines.push(format!("{:>6} {}", diff.time, diff.text));
    }
    let text = lines.join("\n");
    if diffs.is_empty() {
        Outcome::Pass(text)
    } else {
        Outcome::Fail(text)
    }
}

/// Compares a scene folder and reports PASS/FAIL, or `Unclear` when identity is not sure.
pub(crate) fn verdict(dir: &Path, actor_label: Option<&str>) -> Result<Outcome> {
    let actor = scene::load_recording(&dir.join("actor.json"))?;
    let watcher = scene::load_recording(&dir.join("watcher.json"))?;
    let steps = scene::load_steps(&dir.join("steps.csv"))?;
    let Some(identity) = scene::load_identity(dir)? else {
        return Ok(Outcome::Unclear);
    };
    let Some(entry) = scene::select_identity(&identity, actor_label, &actor) else {
        return Ok(Outcome::Unclear);
    };
    Ok(compare(&actor, &watcher, &steps, entry))
}

/// Text of the `Unclear` verdict.
pub(crate) const fn unclear_text() -> &'static str {
    UNCLEAR
}

struct Shown {
    key: String,
    line: String,
}

fn shown(frame: &Frame, own: &str, seen: &str, other_frame: &Frame, place: Option<&str>) -> Shown {
    let keys = scene::keys_pressed(frame);
    let owner = scene::layer_names(frame, own).join(",");
    let watcher = scene::layer_names(other_frame, seen).join(",");
    let key = format!("{keys}|{owner}|{watcher}");
    let line = match place.and_then(|place| {
        other_frame.others.get(place).map(|position| {
            (
                horizontal_distance(&frame.feet, position),
                position[2] - frame.feet[2],
            )
        })
    }) {
        Some((apart, dz)) => {
            format!("keys={keys} owner={owner} seen={watcher} apart={apart:.2}m dz={dz:+.2}m")
        }
        None => format!("keys={keys} owner={owner} seen={watcher} apart=- dz=-"),
    };
    Shown { key, line }
}

/// Lines of `efm show`: the first 20 state changes, then a count of more changes.
pub(crate) fn show_lines(dir: &Path, from_ms: i64, to_ms: i64) -> Result<Vec<String>> {
    if to_ms < from_ms {
        return Err(format!("TO_MS {to_ms} is before FROM_MS {from_ms}").into());
    }
    let actor = scene::load_recording(&dir.join("actor.json"))?;
    let watcher = scene::load_recording(&dir.join("watcher.json"))?;
    let identity = scene::load_identity(dir)?.ok_or_else(|| {
        format!(
            "{UNCLEAR}: no identity.json in {} or its parent",
            dir.display()
        )
    })?;
    let entry = scene::select_identity(&identity, None, &actor)
        .ok_or_else(|| format!("{UNCLEAR}: identity.json does not name this actor"))?;
    let own = entry
        .own
        .as_deref()
        .ok_or_else(|| format!("{UNCLEAR}: identity has no own body"))?;
    let seen = entry
        .seen
        .as_deref()
        .ok_or_else(|| format!("{UNCLEAR}: identity has no seen body"))?;
    if !actor.has_layer(own) || !watcher.has_layer(seen) {
        return Err(format!("{UNCLEAR}: body keys are not in the recordings").into());
    }
    let place = entry.place.as_deref();
    let t0 = actor.frames[0].ms;
    let first = t0 + from_ms;
    let last = actor.frames[actor.frames.len() - 1].ms;
    let to = t0 + to_ms;
    let mut times = actor
        .frames
        .iter()
        .map(|frame| frame.ms)
        .chain(watcher.frames.iter().map(|frame| frame.ms))
        .filter(|ms| *ms >= first && *ms <= to && *ms <= last)
        .collect::<Vec<_>>();
    times.sort_unstable();
    times.dedup();
    let first_shown = shown(actor.at(first), own, seen, watcher.at(first), place);
    let mut previous = first_shown.key;
    let mut rows = vec![(first, first_shown.line)];
    for time in times {
        if time <= first {
            continue;
        }
        let current = shown(actor.at(time), own, seen, watcher.at(time), place);
        if current.key != previous {
            previous = current.key;
            rows.push((time, current.line));
        }
    }
    let more = rows.len().saturating_sub(MAX_SHOW_ROWS);
    let mut lines = rows
        .into_iter()
        .take(MAX_SHOW_ROWS)
        .map(|(time, state)| format!("{:>6} {state}", time - t0))
        .collect::<Vec<_>>();
    if more > 0 {
        lines.push(format!("{more} more changes: use a shorter window"));
    }
    Ok(lines)
}

/// Prints the lines of [`show_lines`].
pub(crate) fn show(dir: &Path, from_ms: i64, to_ms: i64) -> Result<()> {
    for line in show_lines(dir, from_ms, to_ms)? {
        println!("{line}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Map, Value, json};
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    struct Scene {
        dir: PathBuf,
        base: i64,
    }

    impl Scene {
        fn new(name: &str) -> Self {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let dir =
                std::env::temp_dir().join(format!("efm-pair-{name}-{}-{id}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("create scene folder");
            Self {
                dir,
                base: 1_800_000_000_000,
            }
        }
    }

    impl Drop for Scene {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn layer_entry(state: i64, sequence: Option<i64>, clock: f64) -> Value {
        json!([
            state,
            sequence.map_or(Value::Null, |seq| json!(seq)),
            clock,
            1
        ])
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "test clock values are small whole milliseconds"
    )]
    fn layers_for(action: Option<(i64, i64)>, t: i64, key: &str) -> Value {
        let idle = layer_entry(30, Some(1), t as f64 / 1000.0);
        let action_layer = action.map_or_else(
            || idle.clone(),
            |(start, end)| {
                if t >= start && t < end {
                    layer_entry(6, Some(2), (t - start) as f64 / 1000.0 + 0.05)
                } else {
                    idle.clone()
                }
            },
        );
        let rest = layer_entry(44, None, 0.0);
        let mut map = Map::new();
        map.insert(
            key.to_owned(),
            json!([action_layer, rest.clone(), rest.clone(), rest]),
        );
        Value::Object(map)
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "test clock values are small whole milliseconds"
    )]
    fn write_scene(
        scene: &Scene,
        actor_action: Option<(i64, i64)>,
        watcher_action: Option<(i64, i64)>,
        place_offset: [f64; 3],
        move_end: i64,
    ) {
        let base = scene.base;
        let delay = 100i64;
        let feet_at = |t: i64| -> [f64; 3] {
            let x = if t <= 1000 {
                0.0
            } else if t < move_end {
                2.0 * (t - 1000) as f64 / (move_end - 1000) as f64
            } else {
                2.0
            };
            [x, 5.0, 30.0]
        };
        let mut actor_frames = Vec::new();
        let mut watcher_frames = Vec::new();
        for t in (0..=3000).step_by(50) {
            let dodge = actor_action.is_some_and(|(start, end)| t >= start && t < end + 50);
            let words = if dodge {
                let mut words = vec![0u64; 18];
                words[0x142 >> 0x5] |= 1u64 << (0x142 & 0x1f);
                words
            } else {
                vec![0u64; 18]
            };
            actor_frames.push(json!({
                "ms": base + t,
                "feet": feet_at(t),
                "camera_turn": [0.0, 0.0, 0.0, 1.0],
                "words": words,
                "layers": layers_for(actor_action, t, "own"),
                "others": {}
            }));
            let place = feet_at(t - delay);
            watcher_frames.push(json!({
                "ms": base + t,
                "feet": [0.0, 5.0, 30.0],
                "camera_turn": [0.0, 0.0, 0.0, 1.0],
                "words": vec![0u64; 18],
                "layers": layers_for(watcher_action, t, "seen"),
                "others": {
                    "place": [
                        place[0] + place_offset[0],
                        place[1] + place_offset[1],
                        place[2] + place_offset[2],
                        0.0,
                        0.0
                    ]
                }
            }));
        }
        fs::write(
            scene.dir.join("actor.json"),
            json!({ "frames": actor_frames }).to_string(),
        )
        .expect("write actor");
        fs::write(
            scene.dir.join("watcher.json"),
            json!({ "frames": watcher_frames }).to_string(),
        )
        .expect("write watcher");
        fs::write(
            scene.dir.join("steps.csv"),
            format!(
                "planned_ms,sent_unix_ms,action\n0,{},key shift 60\n",
                base + 1000
            ),
        )
        .expect("write steps");
        fs::write(
            scene.dir.join("identity.json"),
            json!({
                "A": {
                    "place": "place",
                    "own": "own",
                    "seen": "seen",
                    "ok": true
                }
            })
            .to_string(),
        )
        .expect("write identity");
    }

    fn basic_scene(name: &str, place_offset: [f64; 3]) -> Scene {
        let scene = Scene::new(name);
        write_scene(
            &scene,
            Some((1000, 1500)),
            Some((1100, 1600)),
            place_offset,
            1500,
        );
        scene
    }

    fn outcome_text(outcome: Outcome) -> String {
        match outcome {
            Outcome::Pass(text) | Outcome::Fail(text) => text,
            Outcome::Unclear => UNCLEAR.to_owned(),
        }
    }

    #[test]
    fn matching_recording_passes() {
        let scene = basic_scene("match", [0.0; 3]);
        let text = outcome_text(verdict(&scene.dir, None).expect("verdict runs"));
        assert!(text.starts_with("PASS"), "{text}");
        assert!(text.contains("delay 100 ms"), "{text}");
    }

    #[test]
    fn missing_roll_fails() {
        let scene = Scene::new("missing");
        write_scene(&scene, Some((1000, 1500)), None, [0.0; 3], 1500);
        let text = outcome_text(verdict(&scene.dir, None).expect("verdict runs"));
        assert!(text.starts_with("FAIL"), "{text}");
        assert!(text.contains("6:2") && text.contains("missing"), "{text}");
    }

    #[test]
    fn extra_roll_fails() {
        let scene = Scene::new("extra");
        write_scene(&scene, None, Some((1100, 1600)), [0.0; 3], 1500);
        let text = outcome_text(verdict(&scene.dir, None).expect("verdict runs"));
        assert!(text.starts_with("FAIL"), "{text}");
        assert!(text.contains("6:2") && text.contains("other"), "{text}");
    }

    #[test]
    fn one_metre_off_at_rest_fails() {
        let scene = basic_scene("off", [1.0, 0.0, 0.0]);
        let text = outcome_text(verdict(&scene.dir, None).expect("verdict runs"));
        assert!(text.starts_with("FAIL"), "{text}");
        assert!(text.contains("apart 1.00 m at rest"), "{text}");
    }

    #[test]
    fn one_metre_low_at_rest_fails() {
        let scene = basic_scene("low", [0.0, 0.0, -1.0]);
        let text = outcome_text(verdict(&scene.dir, None).expect("verdict runs"));
        assert!(text.starts_with("FAIL"), "{text}");
        assert!(
            text.contains("height") && text.contains("1.00 m apart at rest"),
            "{text}"
        );
    }

    #[test]
    fn rest_height_limit_is_030_m() {
        let scene = basic_scene("height040", [0.0, 0.0, -0.4]);
        let text = outcome_text(verdict(&scene.dir, None).expect("verdict runs"));
        assert!(text.starts_with("FAIL"), "{text}");
        assert!(
            text.contains("height") && text.contains("0.40 m apart at rest"),
            "{text}"
        );
    }

    #[test]
    fn height_while_moving_is_not_a_rest_failure() {
        let scene = Scene::new("height-moving");
        write_scene(
            &scene,
            Some((1000, 1500)),
            Some((1100, 1600)),
            [0.0, 0.0, -0.4],
            2800,
        );
        let text = outcome_text(verdict(&scene.dir, None).expect("verdict runs"));
        assert!(text.starts_with("PASS"), "{text}");
    }

    #[test]
    fn unsure_identity_says_so() {
        let scene = basic_scene("unsure", [0.0; 3]);
        let identity = json!({
            "A": { "place": "nothing", "own": "own", "seen": "seen", "ok": true }
        });
        fs::write(scene.dir.join("identity.json"), identity.to_string()).expect("write identity");
        assert!(matches!(
            verdict(&scene.dir, None).expect("verdict runs"),
            Outcome::Unclear
        ));
        let not_ok = json!({
            "A": { "place": "place", "own": "own", "seen": "seen", "ok": false }
        });
        fs::write(scene.dir.join("identity.json"), not_ok.to_string()).expect("write identity");
        assert!(matches!(
            verdict(&scene.dir, None).expect("verdict runs"),
            Outcome::Unclear
        ));
        let off = basic_scene("unsure-off", [2.0, 0.0, 0.0]);
        assert!(matches!(
            verdict(&off.dir, None).expect("verdict runs"),
            Outcome::Unclear
        ));
    }

    #[test]
    fn broken_file_reports_its_name() {
        let scene = basic_scene("broken", [0.0; 3]);
        fs::write(scene.dir.join("actor.json"), "{ not json").expect("write broken actor");
        let error = verdict(&scene.dir, None).expect_err("broken file is an error");
        assert!(error.to_string().contains("actor.json"), "{error}");
    }

    #[test]
    fn show_reports_more_changes_instead_of_sampling() {
        let scene = basic_scene("show-more", [0.0; 3]);
        let path = scene.dir.join("actor.json");
        let mut root: Value = serde_json::from_str(&fs::read_to_string(&path).expect("read actor"))
            .expect("parse actor");
        let frames = root["frames"].as_array_mut().expect("frames");
        for (index, frame) in frames.iter_mut().enumerate() {
            if (10..40).contains(&index) {
                let word = if index % 2 == 0 {
                    1u64 << (0x21e & 0x1f)
                } else {
                    0
                };
                frame["words"][0x21e >> 0x5] = json!(word);
            }
        }
        fs::write(&path, root.to_string()).expect("write actor");
        let lines = show_lines(&scene.dir, 0, 3000).expect("show runs");
        assert_eq!(lines.len(), MAX_SHOW_ROWS + 1, "{lines:#?}");
        assert_eq!(
            lines[MAX_SHOW_ROWS],
            "11 more changes: use a shorter window"
        );
    }
}
