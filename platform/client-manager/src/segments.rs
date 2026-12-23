//! Labelled input segments for `everfall-re field-differential --segments`, driven through a managed client.
use crate::{
    client::{self, Result, Slot},
    control::now_ms,
    input, progress, server,
};
use serde::Serialize;
use std::{fs, path::PathBuf};

/// `(label, action, seconds)`; action `idle`, `hold:SCAN` or `tap:SCAN` (decimal scan code).
pub(crate) type Segment = (&'static str, &'static str, u32);

const WALK: &[Segment] = &[
    ("idle-before", "idle", 6),
    ("walk-forward", "hold:17", 4),
    ("idle-after-walk", "idle", 5),
    ("strafe-left", "hold:30", 3),
    ("strafe-right", "hold:32", 3),
    ("idle-mid", "idle", 5),
    ("jump", "tap:57", 2),
    ("idle-end", "idle", 6),
];
const INTERACT: &[Segment] = &[
    ("idle-before", "idle", 6),
    ("inventory-open", "tap:15", 3),
    ("inventory-open-idle", "idle", 5),
    ("inventory-close", "tap:15", 3),
    ("idle-after-inventory", "idle", 4),
    ("skills-open", "tap:37", 3),
    ("skills-open-idle", "idle", 5),
    ("skills-close", "tap:37", 3),
    ("idle-mid", "idle", 4),
    ("sheathe", "hold:41", 3),
    ("draw", "hold:41", 3),
    ("idle-before-abilities", "idle", 4),
    ("ability-1", "tap:16", 3),
    ("ability-2", "tap:19", 3),
    ("ability-3", "tap:33", 3),
    ("dodge", "tap:42", 3),
    ("idle-after-abilities", "idle", 4),
    ("loadout-1", "tap:79", 3),
    ("loadout-2", "tap:80", 3),
    ("idle-after-loadout", "idle", 4),
    ("consumable-3", "tap:4", 3),
    ("interact", "tap:18", 3),
    ("interact-idle", "idle", 5),
    ("dialogue-option-1", "tap:2", 3),
    ("idle-end", "idle", 6),
];
const UI_MANUAL: &[Segment] = &[
    ("idle-before", "idle", 5),
    ("manual-npc-interact", "idle", 12),
    ("manual-dialogue-open", "idle", 10),
    ("manual-dialogue-choose", "idle", 10),
    ("idle-mid", "idle", 5),
    ("manual-inventory-click-equip", "idle", 12),
    ("manual-inventory-unequip", "idle", 12),
    ("idle-mid-2", "idle", 5),
    ("manual-craft-open", "idle", 12),
    ("manual-craft-make", "idle", 12),
    ("idle-mid-3", "idle", 5),
    ("manual-trading-post-open", "idle", 12),
    ("manual-trading-post-buy", "idle", 12),
    ("idle-end", "idle", 5),
];
const PANELS: &[Segment] = &[
    ("idle-before", "idle", 5),
    ("map-open", "tap:50", 4),
    ("map-close", "tap:50", 3),
    ("journal-open", "tap:36", 4),
    ("journal-close", "tap:36", 3),
    ("social-open", "tap:24", 4),
    ("social-close", "tap:24", 3),
    ("guild-open", "tap:62", 4),
    ("guild-close", "tap:62", 3),
    ("seasons-open", "tap:67", 4),
    ("seasons-close", "tap:67", 3),
    ("token-open", "tap:87", 4),
    ("token-close", "tap:87", 3),
    ("warboard-open", "tap:49", 4),
    ("warboard-close", "tap:49", 3),
    ("raid-open", "tap:38", 4),
    ("raid-close", "tap:38", 3),
    ("emote-open", "tap:25", 4),
    ("emote-close", "tap:25", 3),
    ("equipset-open", "tap:51", 4),
    ("equipset-close", "tap:51", 3),
    ("idle-after", "idle", 6),
];

pub(crate) fn plan(name: &str) -> Option<&'static [Segment]> {
    match name {
        "walk" => Some(WALK),
        "interact" => Some(INTERACT),
        "ui-manual" => Some(UI_MANUAL),
        "panels" => Some(PANELS),
        _ => None,
    }
}
pub(crate) fn names() -> &'static [&'static str] {
    &["walk", "interact", "ui-manual", "panels"]
}
pub(crate) fn total_seconds(segments: &[Segment]) -> u64 {
    segments
        .iter()
        .map(|(_, _, seconds)| u64::from(*seconds))
        .sum()
}

#[derive(Serialize)]
struct Entry {
    label: &'static str,
    action: &'static str,
    seconds: u32,
    start: String,
    end: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
}
#[derive(Serialize)]
struct Payload<'a> {
    plan: &'a str,
    corpus: String,
    corpus_offset_at_start: u64,
    recorded_at: String,
    segments: Vec<Entry>,
}

fn stamp() -> String {
    progress::format_utc(now_ms())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActionKind {
    Idle,
    Hold(u16),
    Tap(u16),
}

fn parse_action(action: &str) -> Result<ActionKind> {
    if action == "idle" {
        return Ok(ActionKind::Idle);
    }
    let (verb, value) = action
        .split_once(':')
        .ok_or_else(|| format!("Unknown action kind: {action}"))?;
    let scan: u16 = if let Some(hex) = value.strip_prefix("0x") {
        u16::from_str_radix(hex, 16)?
    } else {
        value.parse()?
    };
    match verb {
        "hold" => Ok(ActionKind::Hold(scan)),
        "tap" => Ok(ActionKind::Tap(scan)),
        _ => Err(format!("Unknown action kind: {action}").into()),
    }
}

fn run_action(slot: Slot, action: &str, seconds: u32) -> Result<Option<String>> {
    match parse_action(action)? {
        ActionKind::Idle => {
            input::hold(slot, u64::from(seconds) * 1000)?;
            Ok(None)
        }
        ActionKind::Hold(scan) => {
            input::post(
                "key",
                slot,
                &[
                    format!("0x{scan:x}"),
                    (u64::from(seconds) * 1000).to_string(),
                ],
            )?;
            Ok(None)
        }
        ActionKind::Tap(scan) => {
            input::post("key", slot, &[format!("0x{scan:x}"), "120".into()])?;
            let rest = u64::from(seconds) * 1000 - 120;
            if rest > 0 {
                input::hold(slot, rest)?;
            }
            Ok(None)
        }
    }
}

/// Runs the plan and writes the segments file. The caller holds the lease for the whole plan.
pub(crate) fn run(
    slot: Slot,
    name: &str,
    out: Option<&str>,
    corpus: Option<&str>,
) -> Result<(PathBuf, usize)> {
    let (_, _, session_dir) = client::running(slot)?;
    let segments = plan(name).ok_or_else(|| {
        format!(
            "Unknown plan {name}; expected one of {}",
            names().join(", ")
        )
    })?;
    let corpus_path = corpus.map_or_else(server::path, |path| client::repo().join(path));
    if !corpus_path.is_file() {
        return Err(format!("corpus not found: {}", corpus_path.display()).into());
    }
    let start_offset = fs::metadata(&corpus_path)?.len();
    let mut entries = Vec::with_capacity(segments.len());
    for (label, action, seconds) in segments {
        let start = stamp();
        let note = run_action(slot, action, *seconds)?;
        let end = stamp();
        entries.push(Entry {
            label,
            action,
            seconds: *seconds,
            start,
            end,
            note,
        });
    }
    let out_path = match out {
        Some(path) => client::repo().join(path),
        None => session_dir.join("segments.json"),
    };
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let payload = Payload {
        plan: name,
        corpus: corpus_path.display().to_string(),
        corpus_offset_at_start: start_offset,
        recorded_at: stamp(),
        segments: entries,
    };
    let mut text = serde_json::to_string_pretty(&payload)?;
    text.push('\n');
    fs::write(&out_path, text)?;
    Ok((out_path, segments.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_plans() -> [&'static [Segment]; 4] {
        [WALK, INTERACT, UI_MANUAL, PANELS]
    }

    #[test]
    fn every_action_parses() {
        for segments in all_plans() {
            for (label, action, _) in segments {
                assert!(
                    parse_action(action).is_ok(),
                    "{label} action {action} must parse"
                );
            }
        }
        assert_eq!(parse_action("idle").expect("idle"), ActionKind::Idle);
        assert_eq!(parse_action("hold:17").expect("hold"), ActionKind::Hold(17));
        assert_eq!(parse_action("tap:57").expect("tap"), ActionKind::Tap(57));
        assert!(parse_action("tap:zz").is_err());
        assert!(parse_action("other:1").is_err());
    }

    #[test]
    fn every_tap_is_shorter_than_its_segment() {
        for segments in all_plans() {
            for (label, action, seconds) in segments {
                if let ActionKind::Tap(_) = parse_action(action).expect("action") {
                    assert!(
                        120 < u64::from(*seconds) * 1000,
                        "{label} tap does not fit in {seconds} s"
                    );
                }
            }
        }
    }

    #[test]
    fn labels_are_unique_and_plans_start_and_end_idle() {
        for segments in all_plans() {
            let mut seen = std::collections::HashSet::new();
            for (label, _, _) in segments {
                assert!(seen.insert(*label), "duplicate label {label}");
            }
            let first = parse_action(segments.first().expect("plan not empty").1).expect("action");
            let last = parse_action(segments.last().expect("plan not empty").1).expect("action");
            assert_eq!(first, ActionKind::Idle);
            assert_eq!(last, ActionKind::Idle);
        }
    }

    #[test]
    fn a_plan_is_looked_up_by_name() {
        assert!(plan("walk").is_some());
        assert!(plan("interact").is_some());
        assert!(plan("ui-manual").is_some());
        assert!(plan("panels").is_some());
        assert!(plan("other").is_none());
    }
}
