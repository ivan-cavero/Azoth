//! Plays the keys of recorded clients through the [`Animator`] and compares what its arms, its
//! aim and its body play with what the owner's own client played.
//!
//! Each scene is `# name weapon1 weapon2 drawn load`, where `drawn` is the slot in the hands at
//! the start or 0, and then one line per input frame: number, keys (`.` for none), full body, arms,
//! milliseconds into the sequence of the arms, aim.

use std::fmt::Write as _;

use super::*;
use crate::body::STEP_MS;
use crate::owner_steps::action;

/// Two starts this far apart are the same moment: one sample on each side.
const SAME_MS: u32 = 100;
/// The same sequence further apart is another one.
const NEAR_MS: u32 = 400;

type Layer = Option<(u16, Option<u16>)>;

struct Frame {
    now_ms: u32,
    keys: Vec<InputAction>,
    body: Layer,
    arms: Layer,
    arms_since_ms: u32,
    aim: Layer,
}

pub(super) struct Scene {
    pub(super) name: String,
    kinds: [WeaponKind; 2],
    drawn: Option<Weapon>,
    load: EquipLoad,
    frames: Vec<Frame>,
}

/// One sequence from its start to its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Run {
    layer: char,
    state: u16,
    sequence: Option<u16>,
    since_ms: u32,
    until_ms: u32,
}

fn layer(text: &str) -> Layer {
    let (state, sequence) = text.split_once('/')?;
    Some((state.parse().expect("state"), sequence.parse().ok()))
}

pub(super) fn parse(text: &str) -> Vec<Scene> {
    let kind = |word: &str| WeaponKind::parse_name(word).expect("a weapon");
    let mut scenes: Vec<Scene> = Vec::new();
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        if let ["#", name, first, second, drawn, load] = words[..] {
            scenes.push(Scene {
                name: name.to_owned(),
                kinds: [kind(first), kind(second)],
                drawn: match drawn {
                    "1" => Some(Weapon::First),
                    "2" => Some(Weapon::Second),
                    _ => None,
                },
                load: match load {
                    "fast" => EquipLoad::Fast,
                    "slow" => EquipLoad::Slow,
                    _ => EquipLoad::Normal,
                },
                frames: Vec::new(),
            });
            continue;
        }
        let [number, keys, body, arms, clock, aim] = words[..] else {
            unreachable!("not a frame: {line}");
        };
        // The server's clock is not 0 when a player enters.
        let now_ms = 10_000 + number.parse::<u32>().expect("number") * STEP_MS;
        scenes
            .last_mut()
            .expect("a scene first")
            .frames
            .push(Frame {
                now_ms,
                keys: keys.chars().filter(|&key| key != '.').map(action).collect(),
                body: layer(body),
                arms: layer(arms),
                arms_since_ms: now_ms - clock.parse::<u32>().expect("clock").min(now_ms),
                aim: layer(aim),
            });
    }
    scenes
}

/// Adds what a layer plays now. `since_ms` moves on when the same sequence begins again.
fn note(runs: &mut Vec<Run>, layer: char, playing: Layer, since_ms: u32, now_ms: u32) {
    // State 0 stands for a layer that plays nothing.
    let (state, sequence) = playing.unwrap_or_default();
    let last = runs.iter_mut().rev().find(|run| run.layer == layer);
    if let Some(last) = last {
        last.until_ms = last.until_ms.max(now_ms.min(last.until_ms + STEP_MS));
        let again = since_ms > last.since_ms + SAME_MS;
        // The owner's client shows a new sequence one step before its state.
        let half = last.until_ms - last.since_ms <= STEP_MS;
        if half && last.state != state && last.sequence == sequence && !again {
            last.state = state;
        }
        if (last.state, last.sequence) == (state, sequence) && !again {
            last.until_ms = now_ms;
            return;
        }
        last.until_ms = now_ms;
    }
    runs.push(Run {
        layer,
        state,
        sequence,
        since_ms,
        until_ms: now_ms,
    });
}

/// What the owner played and what the server plays for the same keys.
fn play(scene: &Scene, table: &SequenceTable) -> (Vec<Run>, Vec<Run>) {
    let look = Look {
        yaw: 0.0,
        pitch: 0.0,
    };
    let start_ms = scene.frames[0].now_ms;
    let mut animator = Animator::new(look, start_ms, scene.kinds, [false; 2], scene.load);
    if let Some(weapon) = scene.drawn {
        animator.draw_at_once(weapon);
    }
    let (mut owner, mut server) = (Vec::new(), Vec::new());
    for pair in scene.frames.windows(2) {
        let [before, now] = pair else { unreachable!() };
        let state = |layer: Layer| layer.map_or(30, |(state, _)| state);
        let support = tests::support(state(before.body), state(now.body));
        animator.step(
            &InputActions::of(&before.keys),
            look,
            support,
            now.now_ms,
            table,
        );
        let ms = now.now_ms;
        let since = |playing: Layer, runs: &[Run], layer| {
            let last = runs.iter().rev().find(|run: &&Run| run.layer == layer);
            last.filter(|run| Some((run.state, run.sequence)) == playing)
                .map_or(ms, |run| run.since_ms)
        };
        let body = since(now.body, &owner, 'b');
        note(&mut owner, 'b', now.body, body, ms);
        // The recording counts the first step as 50 ms in, the server as its start.
        note(&mut owner, 'u', now.arms, now.arms_since_ms + STEP_MS, ms);
        let aim = since(now.aim, &owner, 'a');
        note(&mut owner, 'a', now.aim, aim, ms);
        let pose = animator.pose();
        let playing = |playing: Playing| Some((playing.state, playing.sequence));
        let body = pose.full_body;
        note(&mut server, 'b', playing(body), body.sequence_since_ms, ms);
        let arms = pose.upper_body;
        note(&mut server, 'u', playing(arms), arms.sequence_since_ms, ms);
        let aim_since = pose.aim.map_or(ms, |aim| aim.sequence_since_ms);
        note(&mut server, 'a', pose.aim.and_then(playing), aim_since, ms);
    }
    (owner, server)
}

/// What differs in one scene.
#[derive(Debug, Default)]
pub(super) struct Difference {
    /// Sequences the owner played.
    pub(super) played: usize,
    pub(super) lines: Vec<String>,
}

pub(super) fn compare(scene: &Scene, table: &SequenceTable) -> Difference {
    let (owner, server) = play(scene, table);
    let mut difference = Difference::default();
    let start_ms = scene.frames[0].now_ms;
    let end_ms = scene.frames.last().map_or(0, |frame| frame.now_ms);
    for layer in ['b', 'u', 'a'] {
        // Free arms and an idle body play no action, and the scene cuts its first and last.
        let acts = |run: &&Run| {
            run.layer == layer
                && !matches!(run.state, 0 | 30 | 44)
                && run.since_ms > start_ms + SAME_MS
                && run.since_ms + NEAR_MS < end_ms
        };
        let owner: Vec<&Run> = owner.iter().filter(acts).collect();
        let server: Vec<&Run> = server.iter().filter(acts).collect();
        difference.played += owner.len();
        let same = |one: &Run, other: &Run| {
            (one.state, one.sequence) == (other.state, other.sequence)
                && one.since_ms.abs_diff(other.since_ms) < NEAR_MS
        };
        let mut line = |what: &str, run: &Run, off: String| {
            // What lasts one sample passes between two others.
            if run.until_ms.saturating_sub(run.since_ms) <= STEP_MS {
                return;
            }
            let sequence = run.sequence.unwrap_or(0);
            let at = (run.since_ms - start_ms) / STEP_MS;
            let lasts = run.until_ms.saturating_sub(run.since_ms);
            let mut text = String::new();
            let _ = write!(
                text,
                "{layer} frame {at} {what} {}/{sequence} for {lasts} ms{off}",
                run.state
            );
            difference.lines.push(text);
        };
        let mut next = 0;
        for run in owner {
            let found = (next..server.len()).find(|&index| same(run, server[index]));
            let Some(found) = found else {
                line("missing", run, String::new());
                continue;
            };
            for extra in &server[next..found] {
                line("extra", extra, String::new());
            }
            next = found + 1;
            let shown = server[found];
            let late = i64::from(shown.since_ms) - i64::from(run.since_ms);
            let ends = i64::from(shown.until_ms) - i64::from(run.until_ms);
            if late.unsigned_abs() >= SAME_MS.into() || ends.unsigned_abs() >= SAME_MS.into() {
                line("off", run, format!(", starts {late:+} ends {ends:+}"));
            }
        }
        for extra in &server[next..] {
            line("extra", extra, String::new());
        }
    }
    difference
}

/// The recorded scenes in the repository whose name starts with one of `names`, all of whose
/// keys must lead to what the owner's client played.
fn plays_as_the_owner(names: &[&str]) {
    let folder =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../research/fixtures/weapons");
    let read = |name| std::fs::read_to_string(folder.join(name)).expect(name);
    let table = SequenceTable::parse(&read("sequences.tsv"));
    let scenes = parse(&read("owner-actions.txt"));
    let mut wrong = Vec::new();
    for name in names {
        let scene = scenes.iter().find(|scene| scene.name == *name);
        let difference = compare(scene.expect(name), &table);
        assert!(difference.played > 0, "{name}: the owner did nothing");
        wrong.extend(
            difference
                .lines
                .iter()
                .map(|line| format!("{name}: {line}")),
        );
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn a_weapon_put_away_stays_away_until_the_aim_takes_it_again() {
    plays_as_the_owner(&[
        "session-6-first/B-1-blunderbuss-m-sheathe-aim@206",
        "session-6/A-2-bow-m-sheathe-aim@555",
        "session-2/A-2-ice-edges@960",
        "session-3/A-2-void-edges@960",
    ]);
}

#[test]
fn aimed_shots_return_to_the_aim_and_the_bow_nocks() {
    plays_as_the_owner(&[
        "session-6/A-2-bow-m-natural@200",
        "session-6/A-1-blunderbuss-m-natural@10",
    ]);
}

#[test]
fn a_press_in_a_reload_and_the_magazine_are_kept_as_the_owner_keeps_them() {
    plays_as_the_owner(&[
        "session-4/A-2-musket-cut-swap@85",
        "session-5-first/A-2-blunderbuss-cut-swap@0",
        "session-5-first/A-2-blunderbuss-cut-sheathe@0",
        "session-4/B-2-musket-edges@690",
        "session-6-first/B-1-blunderbuss-m-sheathe-shot@60",
        "session-6-first/B-1-blunderbuss-m-sheathe-shot@1200",
    ]);
}

#[test]
fn a_button_near_the_start_of_a_draw_already_acts() {
    plays_as_the_owner(&[
        "session-3/A-2-void-draw@10",
        "session-6-first/A-2-bow-draw@10",
        "session-1/A-1-fire-draw@10",
        "session-6/A-1-blunderbuss-m-release@10",
    ]);
}

#[test]
fn keys_wait_or_count_for_nothing_during_a_cast_or_a_shot() {
    plays_as_the_owner(&[
        "session-4/A-2-musket-cut-dodge@85",
        "session-1/A-1-fire-cut-sheathe@80",
        "session-1/B-1-fire-edges-dodge@85",
        "session-5-first/A-2-blunderbuss-cut-dodge@85",
        "session-6-first/B-1-blunderbuss-edges-dodge@85",
        "session-6-first/A-2-bow-cut-dodge@80",
        "session-1/A-1-fire-edges@445",
        "session-3/A-2-void-edges@445",
    ]);
}

#[test]
fn void_casts_alternate_and_last_as_long_as_the_owners() {
    plays_as_the_owner(&[
        "session-3/A-2-void-casts@170",
        "session-3/A-2-void-edges@366",
    ]);
}

#[test]
fn a_dodge_from_an_aim_starts_at_once_and_the_aim_returns() {
    plays_as_the_owner(&[
        "session-4/A-2-musket-edges-dodge@350",
        "session-5-first/A-2-blunderbuss-edges-dodge@350",
        "session-6-first/A-2-bow-edges-dodge@350",
    ]);
}

#[test]
fn a_dodge_during_an_aimed_shot_waits_as_the_owners_and_goes_where_the_keys_then_point() {
    plays_as_the_owner(&[
        "live2/bow-dodge@370",
        "live2/musket-dodge@375",
        "live2/blunderbuss-dodge@410",
    ]);
}

#[test]
fn a_dodge_waits_for_a_weapon_on_its_way_up() {
    plays_as_the_owner(&["live2/bow-dodge@735", "live2/musket-dodge@742"]);
}

#[test]
fn an_empty_weapon_is_loaded_after_the_whole_dodge() {
    plays_as_the_owner(&["live2/blunderbuss-dodge@590"]);
}

#[test]
fn a_dodge_early_in_a_swing_leaves_it_as_the_owners_does() {
    plays_as_the_owner(&[
        "live2/greatsword-melee@495",
        "live2/greataxe-melee@494",
        "live2/spear-melee@496",
    ]);
}

#[test]
fn a_swing_ends_for_the_other_weapon_but_not_to_put_this_one_away() {
    plays_as_the_owner(&[
        "live2/greatsword-melee@555",
        "live2/greataxe-melee@555",
        "live2/spear-melee@556",
        "live2/greatsword-melee@659",
    ]);
}

#[test]
fn a_weapon_is_put_away_once_an_attack_lets_go_of_it() {
    plays_as_the_owner(&[
        "live3/greatsword-lunge@726",
        "live3/greatsword-lunge@937",
        "live3/greataxe-lunge@728",
        "live3/greataxe-lunge@939",
        "session-6-misdressed/A-1-greatsword-cut-sheathe@85",
        "session-6-misdressed/B-1-greatsword-edges@195",
        "session-6-misdressed/A-2-hatchet-edges@195",
        "session-6-misdressed/A-1-greatsword-cut-swap@269",
        "final/greatsword-put-away@600",
        "final/greatsword-heavy-put-away@1450",
    ]);
}

#[test]
fn a_press_at_the_end_of_a_reload_shoots_and_heavy_void_casts_alternate() {
    plays_as_the_owner(&["live2/blunderbuss-play@210", "live2/void-casts@182"]);
}

/// Every recording of a run, which is too large for the repository:
/// `EVERFALL_REPLAY` is the file of scenes, `EVERFALL_REPLAY_SEQUENCES` the server's table.
/// Both are read when the test is compiled.
#[test]
#[ignore = "needs the recordings in .azoth"]
fn every_recording() {
    let read = |path: Option<&str>| {
        std::fs::read_to_string(path.expect("a path when compiling")).expect("the file")
    };
    let table = SequenceTable::parse(&read(option_env!("EVERFALL_REPLAY_SEQUENCES")));
    let mut text = String::new();
    for scene in parse(&read(option_env!("EVERFALL_REPLAY"))) {
        let difference = compare(&scene, &table);
        let (name, played, off) = (&scene.name, difference.played, difference.lines.len());
        let _ = writeln!(text, "# {name} played {played} off {off}");
        for line in difference.lines {
            let _ = writeln!(text, "{line}");
        }
    }
    std::fs::write(option_env!("EVERFALL_REPLAY_OUT").unwrap_or_default(), text).expect("out");
}
