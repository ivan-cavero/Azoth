//! Committed protocol corpus loading for the post-registration ladder.

use std::fs;
use std::path::PathBuf;

use everfall_world::ladder::CapturedRungs;
use everfall_world::{Decision, PostV3Ladder, RemoteActorTemplate};

use crate::log::{self, actor_guid_hex};
use crate::sessions::TrialConfig;

/// The repository root, from this crate's compile-time manifest directory.
fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn read_text(relative: &str) -> Result<String, String> {
    fs::read_to_string(repo_root().join(relative)).map_err(|error| format!("{relative}: {error}"))
}

/// Decode a `"<hex>"` string into bytes.
pub(crate) fn hex_bytes(hex: &str) -> Result<Vec<u8>, String> {
    if !hex.len().is_multiple_of(2) {
        return Err(format!("odd hex length: {}", hex.len()));
    }
    (0..hex.len() / 2)
        .map(|index| {
            u8::from_str_radix(&hex[index * 2..index * 2 + 2], 16)
                .map_err(|error| format!("hex digit pair: {error}"))
        })
        .collect()
}

/// One committed body for a wire id from `wire-bodies.json`.
fn wire_body(text: &str, wire_id: u32) -> Option<Vec<u8>> {
    let needle = format!("\"wire_id\": {wire_id},");
    let at = text.find(&needle)?;
    let body_key = "\"body\": \"";
    let body_at = text[at..].find(body_key)? + body_key.len() + at;
    let rest = &text[body_at..];
    let end = rest.find('"')?;
    hex_bytes(&rest[..end]).ok()
}

/// One captured `0x08` state bundle body, marker included.
fn state_bundle_body(text: &str, source: &str) -> Option<Vec<u8>> {
    let needle = format!("\"source\": \"{source}\"");
    let at = text.find(&needle)?;
    let body_key = "\"body\": \"";
    let body_at = text[..at].rfind(body_key)? + body_key.len();
    let rest = &text[body_at..];
    let end = rest.find('"')?;
    hex_bytes(&rest[..end]).ok()
}

/// The measured `(key, type_index, payload_len)` extents of the bundle.
fn fragment_extents(text: &str) -> Vec<(u64, u64, usize)> {
    let mut out = Vec::new();
    let mut current: Option<(u64, u64, usize)> = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("\"key\": ") {
            if let Some(done) = current.take() {
                out.push(done);
            }
            current = Some((number(rest), 0, 0));
        } else if let (Some(rest), Some(slot)) =
            (line.strip_prefix("\"type_index\": "), current.as_mut())
        {
            slot.1 = number(rest);
        } else if let (Some(rest), Some(slot)) =
            (line.strip_prefix("\"payload_length\": "), current.as_mut())
        {
            slot.2 = number(rest) as usize;
        }
    }
    if let Some(done) = current {
        out.push(done);
    }
    out
}

fn number(field: &str) -> u64 {
    field.trim_end_matches(',').parse().unwrap_or(0)
}

/// Load and re-encode the post-registration rungs from the committed corpus.
///
/// The message bodies are decoded into their Atlas cards by
/// [`PostV3Ladder::from_captured`], the spawn baseline is decoded with
/// `SPAWN_BASELINE_EXTENTS` there, and the four record-1 state variants
/// (`0x98`, `0x9a`, `0x9c`, `0x9e`) are re-emitted from typed components, so
/// the bytes are the server's even though the values are still the capture's.
/// Without a trial journal the actor GUID falls back to the captured `0xa4`
/// template.
pub(crate) fn post_v3_ladder(actor_guid: Option<[u8; 16]>) -> Result<PostV3Ladder, String> {
    let bodies = read_text("research/fixtures/wire/wire-bodies.json")?;
    let ping = wire_body(&bodies, 0x15d).ok_or("0x15d body absent")?;
    let calendar_connected = wire_body(&bodies, 0x40a).ok_or("0x40a body absent")?;
    let coatlicue_timing = wire_body(&bodies, 0x1be).ok_or("0x1be body absent")?;
    let self_identification = wire_body(&bodies, 0x65c).ok_or("0x65c body absent")?;
    let client_add_entry = wire_body(&bodies, 0xa4).ok_or("0xa4 body absent")?;
    let time_synch = wire_body(&bodies, 0x14f).ok_or("0x14f body absent")?;
    let grid_tracking = wire_body(&bodies, 0x18a6).ok_or("0x18a6 body absent")?;
    let level_info = wire_body(&bodies, 0x663).ok_or("0x663 body absent")?;
    let spawn_body = wire_body(&bodies, 8).ok_or("0x08 spawn body absent")?;
    let mut spawn_baseline = Vec::with_capacity(3 + spawn_body.len());
    spawn_baseline.extend_from_slice(&[0x00, 0x01, 0x08]);
    spawn_baseline.extend_from_slice(&spawn_body);
    let captured_actor: [u8; 16] = client_add_entry
        .as_slice()
        .try_into()
        .map_err(|_| format!("0xa4 body is not 16 bytes: {}", client_add_entry.len()))?;
    let actor_guid = actor_guid.unwrap_or(captured_actor);

    let bundles = read_text("research/fixtures/wire/wire-fixtures.json")?;
    let state_raw = [
        state_bundle_body(&bundles, "0x98_T0x8_R.bin").ok_or("0x98 bundle absent")?,
        state_bundle_body(&bundles, "0x9a_T0x8_R.bin").ok_or("0x9a bundle absent")?,
        state_bundle_body(&bundles, "0x9c_T0x8_R.bin").ok_or("0x9c bundle absent")?,
        state_bundle_body(&bundles, "0x9e_T0x8_R.bin").ok_or("0x9e bundle absent")?,
    ];
    let state_bundles = [
        &state_raw[0][..],
        &state_raw[1][..],
        &state_raw[2][..],
        &state_raw[3][..],
    ];

    let fragments = read_text("research/derived/state-bundle-fragments.json")?;
    let extents = fragment_extents(&fragments);
    if extents.len() != 9 {
        return Err(format!(
            "expected 9 bundle extents, found {}",
            extents.len()
        ));
    }

    let mut ladder = PostV3Ladder::from_captured(
        &CapturedRungs {
            ping: &ping,
            calendar_connected: &calendar_connected,
            coatlicue_timing: &coatlicue_timing,
            self_identification: &self_identification,
            client_add_entry: &client_add_entry,
            time_synch: &time_synch,
            grid_tracking: &grid_tracking,
            level_info: &level_info,
            spawn_baseline: &spawn_baseline,
            state_bundles,
            actor_guid,
        },
        &extents,
        &Decision::Accepted,
    )
    .map_err(|error| error.to_string())?;
    let remote = state_bundle_body(&bundles, "0x8a_T0x8_R.bin")
        .ok_or("remote-actor record-90 fixture 0x8a_T0x8_R.bin absent")?;
    let template = RemoteActorTemplate::from_captured(&remote, &spawn_baseline)
        .map_err(|error| format!("remote-actor template: {error}"))?;
    ladder.set_remote_actor_template(template);
    Ok(ladder)
}

fn log_ladder_armed(ladder: &PostV3Ladder, actor: Option<[u8; 16]>) {
    let rungs = ladder.records().len();
    let base = format!(
        "post-registration ladder armed: {rungs} record(s) after the 0x15d heartbeat (0x40a calendar, 0x1be coatlicue timing, self-ident 0x65c, spawn point 0x651, 0xa4 client add entry, 0x14f time synch, 0x18a6 grid tracking, 0xa4 client add entry, level info 0x663, spawn baseline 0x08, emitted state 0x08; periodic stream rotates 0x98/0x9a/0x9c/0x9e)"
    );
    match actor {
        Some(actor) => log::log(format_args!("{base} (actor={})", actor_guid_hex(actor))),
        None => log::log(format_args!("{base}")),
    }
}

/// Build one post-registration ladder per configured actor.
pub(crate) fn build_actor_ladders(trial: &TrialConfig) -> Vec<([u8; 16], Option<PostV3Ladder>)> {
    if trial.actors.is_empty() {
        return match post_v3_ladder(None) {
            Ok(ladder) => {
                log_ladder_armed(&ladder, None);
                vec![(ladder.actor_guid(), Some(ladder))]
            }
            Err(error) => {
                log::log(format_args!(
                    "post-registration ladder unavailable, answering registration only: {error}"
                ));
                Vec::new()
            }
        };
    }
    let mut ladders = Vec::with_capacity(trial.actors.len());
    for &actor in &trial.actors {
        match post_v3_ladder(Some(actor)) {
            Ok(ladder) => {
                log_ladder_armed(&ladder, Some(actor));
                ladders.push((actor, Some(ladder)));
            }
            Err(error) => {
                log::log(format_args!(
                    "post-registration ladder unavailable for actor={}: answering registration only: {error}",
                    actor_guid_hex(actor)
                ));
                ladders.push((actor, None));
            }
        }
    }
    ladders
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn post_v3_ladder_loads_the_four_rotating_state_variants() {
        let mut plan = post_v3_ladder(None).expect("all four state variants load");
        for burst in 0..4 {
            let chunks = plan.state_stream_chunks().expect("burst");
            assert_eq!(chunks.len(), 7, "variant {burst} stays seven chunks");
            assert_eq!(
                chunks.last().expect("last chunk").0.len(),
                570,
                "variant {burst} keeps the same geometry"
            );
        }
    }
}
