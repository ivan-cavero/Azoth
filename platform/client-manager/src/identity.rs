//! Jump-verified identity pointers for a scenario pair, like the old kit's identity calibration.
use crate::scene::{self, Recording};
use serde_json::{Value, json};

const JUMP_BIT: usize = 184;
/// The watcher's remote copy can be up to a step behind the owner's feet.
const LAGGED_PLACE_M: f64 = 1.0;

fn bit_on_words(words: &[u64], bit: usize) -> bool {
    words
        .get(bit >> 5)
        .is_some_and(|word| (word >> (bit & 31)) & 1 == 1)
}

fn bit_on(frame: &scene::Frame, bit: usize) -> bool {
    bit_on_words(&frame.words, bit)
}

/// Max height minus first height of a sequence of z samples.
fn rise(samples: impl Iterator<Item = f64>) -> f64 {
    let mut first = None;
    let mut top = f64::NEG_INFINITY;
    for z in samples {
        if first.is_none() {
            first = Some(z);
        }
        top = top.max(z);
    }
    first.map_or(0.0, |first| top - first)
}

fn jumped_bodies(recording: &Recording, jump_at: i64) -> Vec<String> {
    let mut bodies = Vec::new();
    for body in recording.body_keys() {
        let runs = scene::runs(recording, &body, 0);
        if runs.len() > 1
            && runs
                .iter()
                .any(|run| run.first > jump_at - 60 && (run.first - jump_at).abs() < 1_500)
        {
            bodies.push(body);
        }
    }
    bodies
}

/// Check which body jumped on both clients and which remote place followed it.
pub(crate) fn verify_jump(actor: &Recording, watcher: &Recording) -> Option<Value> {
    let jump_at = actor
        .frames
        .iter()
        .find(|frame| bit_on(frame, JUMP_BIT))?
        .ms;
    let acted = jumped_bodies(actor, jump_at);
    let seen = jumped_bodies(watcher, jump_at);
    if acted.len() != 1 || seen.len() != 1 {
        return Some(json!({
            "ok": false,
            "reason": "jumping body is not unique on both clients",
            "actor_bodies": acted,
            "watcher_bodies": seen,
        }));
    }
    let own = acted[0].clone();
    let seen_body = seen[0].clone();
    let own_rise = rise(actor.frames.iter().map(|frame| frame.feet[2]));
    let watcher_own_rise = rise(watcher.frames.iter().map(|frame| frame.feet[2]));
    let first = actor.frames.first()?.feet;
    let mut seen_places = Vec::new();
    for key in watcher.other_keys() {
        let samples: Vec<(f64, [f64; 3])> = watcher
            .frames
            .iter()
            .filter_map(|frame| frame.others.get(&key).map(|point| (point[2], *point)))
            .collect();
        if samples.len() <= 10 {
            continue;
        }
        let start = samples[0].1;
        let off = ((start[0] - first[0]).powi(2)
            + (start[1] - first[1]).powi(2)
            + (start[2] - first[2]).powi(2))
        .sqrt();
        if off < 1.0 {
            let body_rise = rise(samples.iter().map(|(z, _)| *z));
            if body_rise > 0.3 {
                seen_places.push((off, key, body_rise));
            }
        }
    }
    let best = seen_places.into_iter().min_by(|a, b| a.0.total_cmp(&b.0));
    let place = best
        .as_ref()
        .and_then(|(off, key, _)| (*off < LAGGED_PLACE_M).then(|| key.clone()));
    let ok = own_rise > 0.3 && watcher_own_rise < 0.1 && place.is_some();
    let entry = json!({
        "place": place,
        "own": own,
        "seen": seen_body,
        "ok": ok,
    });
    Some(entry)
}

/// Write the identity file under the actor's label.
pub(crate) fn write_jump_identity(
    folder: &std::path::Path,
    actor_label: &str,
    entry: Value,
) -> crate::client::Result<()> {
    let mut all = serde_json::Map::new();
    all.insert(actor_label.to_owned(), entry);
    std::fs::write(
        folder.join("identity.json"),
        serde_json::to_string_pretty(&Value::Object(all))?,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jump_bit_uses_32_bit_words_like_the_probe_json() {
        let mut words = vec![0u64; 8];
        words[JUMP_BIT >> 5] = 1 << (JUMP_BIT & 31);
        assert!(bit_on_words(&words, JUMP_BIT));
        assert!(!bit_on_words(&words, JUMP_BIT - 1));
    }

    #[test]
    fn rise_is_top_minus_first() {
        assert!((rise([87.0, 88.5, 87.2].into_iter()) - 1.5).abs() < 1e-9);
        assert_eq!(rise([87.0].into_iter()), 0.0);
    }
}
