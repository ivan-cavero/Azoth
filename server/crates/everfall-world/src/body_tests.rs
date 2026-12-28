use everfall_wire::InputActions;

use super::view::RIGHT;
use super::*;
use crate::animation::Weapon;
use crate::owner_steps::scenes;

#[test]
fn feet_follow_the_players_own_position() {
    for (name, steps) in scenes() {
        // These have tests of their own. Those of the inventory begin with the camera against
        // a wall, so nothing tells the distance the player set.
        if name.ends_with("jumps")
            || name == "slow-client"
            || name.starts_with("inventory")
            || name == "off-a-crate"
            || name.starts_with("set-")
            // Something holds the camera in these, and one dodge back leaves the feet 0.18
            // beside their place until the player walks.
            || name.starts_with("low-")
        {
            continue;
        }
        let first = &steps[0];
        let look = Look {
            yaw: first.frame.yaw,
            pitch: first.frame.pitch,
        };
        let mut body = Body::new(
            first.feet,
            look,
            0,
            [WeaponKind::Greatsword, WeaponKind::Hatchet],
            [false; 2],
            EquipLoad::Normal,
        );
        let mut before = first;
        let mut aside = Vec::new();
        let mut above = Vec::new();
        for (index, step) in steps.iter().enumerate() {
            body.observe(
                &[step.frame],
                index as u32 * STEP_MS,
                &SequenceTable::default(),
                |_| None,
            );
            // The camera of a step was placed from where the player stood before it.
            let off = minus(body.feet(), before.feet);
            let (off, up) = (off.x.hypot(off.y), body.height() - before.height);
            aside.push(off);
            above.push(up.abs());
            before = step;
        }
        aside.sort_by(f32::total_cmp);
        above.sort_by(f32::total_cmp);
        let at = |sorted: &[f32], part: usize| sorted[(sorted.len() - 1) * part / 100];
        // The rest are the steps in which something holds the camera close.
        let (usual, worst) = if name == "drawn" || name == "attacks" {
            (0.85, 1.15)
        } else {
            (0.15, 0.15)
        };
        assert!(at(&aside, 50) < 0.03, "{name}: {}", at(&aside, 50));
        assert!(at(&aside, 95) < usual, "{name}: {}", at(&aside, 95));
        assert!(at(&aside, 100) < worst, "{name}: {}", at(&aside, 100));
        // The camera height lags on a slope.
        assert!(at(&above, 95) < 0.25, "{name}: {}", at(&above, 95));
        assert!(at(&above, 100) < 0.4, "{name}: {}", at(&above, 100));
    }
}

/// The part of the steps, in percent, in which others see another animation than the owner.
fn wrong_animations(steps: &[crate::owner_steps::OwnerStep], lost: Option<InputAction>) -> usize {
    let first = &steps[0];
    let look = Look {
        yaw: first.frame.yaw,
        pitch: first.frame.pitch,
    };
    let mut body = Body::new(
        first.feet,
        look,
        0,
        [WeaponKind::Greatsword, WeaponKind::Hatchet],
        [false; 2],
        EquipLoad::Normal,
    );
    let mut lost = lost;
    let mut wrong = 0;
    for (index, pair) in steps.windows(2).enumerate() {
        let mut frame = pair[0].frame;
        if let Some(key) = lost
            && frame.actions.contains(key)
        {
            frame.actions = InputActions::of(&[]);
            lost = None;
        }
        body.observe(
            &[frame],
            index as u32 * STEP_MS,
            &SequenceTable::default(),
            |_| Some(pair[0].height),
        );
        wrong += usize::from(body.pose().full_body.sequence != pair[1].full_body.1);
    }
    wrong * 100 / steps.len()
}

#[test]
fn a_lost_posture_key_is_made_good_by_the_camera() {
    for (name, steps) in scenes() {
        if !name.starts_with("low-") {
            continue;
        }
        let wrong = wrong_animations(&steps, None);
        assert!(wrong <= 6, "{name}: {wrong} %");
        for key in [InputAction::Prone, InputAction::Crouch] {
            let wrong = wrong_animations(&steps, Some(key));
            assert!(wrong <= 9, "{name} without one {key:?}: {wrong} %");
        }
    }
}

fn frame(id: u16, yaw: f32, distance: f32, actions: &[InputAction]) -> InputFrame {
    let (sin, cos) = yaw.sin_cos();
    InputFrame {
        id,
        actions: InputActions::of(actions),
        yaw,
        pitch: 0.0,
        camera: [
            100.0 + distance * sin + RIGHT * cos,
            100.0 - distance * cos + RIGHT * sin,
            50.0 + STANDING,
        ],
    }
}

fn standing_body() -> Body {
    let look = Look {
        yaw: 0.0,
        pitch: 0.0,
    };
    Body::new(
        PlanarPoint::new(100.0, 100.0),
        look,
        0,
        [WeaponKind::Greatsword, WeaponKind::Hatchet],
        [false; 2],
        EquipLoad::Normal,
    )
}

#[test]
fn nothing_the_camera_does_moves_a_player_who_stands() {
    let mut body = standing_body();
    for id in 1..200_u16 {
        // It turns, and something behind it keeps it at any distance.
        let distance = 1.0 + 3.0 * f32::from(id % 17) / 17.0;
        body.observe(
            &[frame(id, f32::from(id) * 0.1, distance, &[])],
            u32::from(id) * STEP_MS,
            &SequenceTable::default(),
            |_| None,
        );
        assert!(length(minus(body.feet(), PlanarPoint::new(100.0, 100.0))) < 0.01);
        assert!((body.height() - 50.0).abs() < 0.01);
    }
}

#[test]
fn turning_the_camera_corrects_a_wrong_start() {
    let mut body = standing_body();
    body.feet = PlanarPoint::new(100.0, 100.5);
    for id in 1..60_u16 {
        body.observe(
            &[frame(id, f32::from(id) * 0.05, DEFAULT_DISTANCE, &[])],
            u32::from(id) * STEP_MS,
            &SequenceTable::default(),
            |_| None,
        );
    }
    assert!(length(minus(body.feet(), PlanarPoint::new(100.0, 100.0))) < 0.03);
}

#[test]
fn repeated_and_old_frames_count_once_and_time_runs_evenly() {
    let mut body = standing_body();
    let mut times = Vec::new();
    for id in 5..200_u16 {
        let frames = [0, 1, 2].map(|age| frame(id - age, 0.0, 4.0, &[]));
        // Every other message is 30 ms late.
        body.observe(
            &frames,
            u32::from(id) * STEP_MS + u32::from(id % 2) * 30,
            &SequenceTable::default(),
            |_| None,
        );
        times.push(body.at_ms());
    }
    for pair in times[20..].windows(2) {
        assert!((45..=55).contains(&(pair[1] - pair[0])), "{pair:?}");
    }
}

#[test]
fn the_camera_distance_a_player_enters_with_need_not_be_a_wheel_step() {
    let mut body = standing_body();
    for id in 1..40_u16 {
        body.observe(
            &[frame(id, 0.0, 2.2, &[])],
            u32::from(id) * STEP_MS,
            &SequenceTable::default(),
            |_| None,
        );
    }
    for id in 40..80_u16 {
        let yaw = f32::from(id - 40) * 0.05;
        body.observe(
            &[frame(id, yaw, 2.2, &[])],
            u32::from(id) * STEP_MS,
            &SequenceTable::default(),
            |_| None,
        );
    }
    assert!((body.set_distance - 2.2).abs() < 0.01);
    assert!(length(minus(body.feet(), PlanarPoint::new(100.0, 100.0))) < 0.01);
}

#[test]
fn a_body_that_sinks_at_rest_stays_as_high_as_what_it_stands_on() {
    for box_height in [0.0, 0.4] {
        let mut body = standing_body();
        for id in 1..100_u16 {
            // Two steps ahead, and then the body and with it the camera sink.
            let keys: &[InputAction] = if id < 3 { &[InputAction::Forward] } else { &[] };
            let mut frame = frame(id, 0.0, DEFAULT_DISTANCE, keys);
            let sunk = 0.2 * (f32::from(id) / 20.0).min(1.0);
            frame.camera[2] += box_height - if id < 8 { 0.0 } else { sunk };
            body.observe(
                &[frame],
                u32::from(id) * STEP_MS,
                &SequenceTable::default(),
                |_| Some(50.0),
            );
        }
        let height = body.height() - 50.0;
        assert!(
            (height - box_height).abs() < 0.03,
            "{height} on {box_height}"
        );
    }
}

#[test]
fn a_jump_and_a_dodge_go_where_the_players_own_went() {
    /// In the air: jumping, climbing over something, falling.
    const AIR: [u16; 3] = [13, 10, 12];
    let (_, steps) = scenes()
        .into_iter()
        .find(|(name, _)| name == "jumps")
        .expect("the scene");
    let first = &steps[0];
    let look = Look {
        yaw: first.frame.yaw,
        pitch: first.frame.pitch,
    };
    let mut body = Body::new(
        first.feet,
        look,
        0,
        [WeaponKind::Greatsword, WeaponKind::Hatchet],
        [false; 2],
        EquipLoad::Normal,
    );
    let mut before = first;
    let mut ground = first.height;
    let mut aside = Vec::new();
    for (index, step) in steps.iter().enumerate() {
        if !AIR.contains(&before.full_body.0) {
            ground = before.height;
        }
        body.observe(
            &[step.frame],
            index as u32 * STEP_MS,
            &SequenceTable::default(),
            |_| Some(ground),
        );
        aside.push(length(minus(body.feet(), before.feet)));
        let up = (body.height() - before.height).abs();
        assert!(up < 0.25, "step {index}: {up}");
        before = step;
    }
    aside.sort_by(f32::total_cmp);
    assert!(aside[aside.len() / 2] < 0.02);
    assert!(aside[aside.len() * 95 / 100] < 0.2);
    assert!(aside[aside.len() - 1] < 0.55);
}

#[test]
fn a_jump_ends_on_the_ground_it_finds() {
    for ground_after in [50.0, 49.0, 50.6] {
        let mut body = standing_body();
        let mut camera = 50.0;
        for id in 1..100_u16 {
            let keys: &[InputAction] = if id == 10 { &[InputAction::Jump] } else { &[] };
            let ground = if id < 20 { 50.0 } else { ground_after };
            let mut frame = frame(id, 0.0, DEFAULT_DISTANCE, keys);
            frame.camera[2] = camera + STANDING;
            body.observe(
                &[frame],
                u32::from(id) * STEP_MS,
                &SequenceTable::default(),
                |_| Some(ground),
            );
            if id > 1 {
                camera += (body.height() - camera) * CAMERA_CLIMB;
            }
            let height = body.height();
            assert!((48.9..51.3).contains(&height), "{height} at {id}");
        }
        let height = body.height();
        // This camera is a step off, so a little of the fall stays as something underfoot.
        assert!(
            (height - ground_after).abs() < 0.15,
            "{height} on {ground_after}"
        );
    }
}

#[test]
fn a_client_that_draws_five_frames_a_second_is_not_left_behind() {
    let (_, steps) = scenes()
        .into_iter()
        .find(|(name, _)| name == "slow-client")
        .expect("the scene");
    let first = &steps[0];
    let look = Look {
        yaw: first.frame.yaw,
        pitch: first.frame.pitch,
    };
    let mut body = Body::new(
        first.feet,
        look,
        0,
        [WeaponKind::Greatsword, WeaponKind::Hatchet],
        [false; 2],
        EquipLoad::Normal,
    );
    let mut before = first;
    let mut aside = Vec::new();
    for (index, step) in steps.iter().enumerate() {
        body.observe(
            &[step.frame],
            index as u32 * STEP_MS,
            &SequenceTable::default(),
            |_| None,
        );
        aside.push(length(minus(body.feet(), before.feet)));
        before = step;
    }
    aside.sort_by(f32::total_cmp);
    assert!(aside[aside.len() / 2] < 0.1);
    assert!(aside[aside.len() * 95 / 100] < 0.7);
}

#[test]
fn a_player_who_dodges_off_a_crate_comes_down() {
    let (_, steps) = scenes()
        .into_iter()
        .find(|(name, _)| name == "off-a-crate")
        .expect("the scene");
    let first = &steps[0];
    let look = Look {
        yaw: first.frame.yaw,
        pitch: first.frame.pitch,
    };
    let ground = steps.last().expect("a step").height;
    let mut body = Body::new(
        first.feet,
        look,
        0,
        [WeaponKind::Greatsword, WeaponKind::Hatchet],
        [false; 2],
        EquipLoad::Normal,
    );
    let mut highest = f32::MIN;
    for (index, step) in steps.iter().enumerate() {
        body.observe(
            &[step.frame],
            index as u32 * STEP_MS,
            &SequenceTable::default(),
            |_| Some(ground),
        );
        highest = highest.max(body.height());
    }
    assert!(highest > ground + 1.8);
    assert!((body.height() - ground).abs() < 0.2);
}

#[test]
fn a_climb_and_a_fall_look_like_the_players_own() {
    for (scene, ground) in [
        ("set-climb-and-fall", 87.57),
        ("set-climb-and-fall-armed", 87.56),
        ("off-a-crate", 87.37),
    ] {
        let (_, steps) = scenes()
            .into_iter()
            .find(|(name, _)| name == scene)
            .expect("the scene");
        let first = &steps[0];
        let look = Look {
            yaw: first.frame.yaw,
            pitch: first.frame.pitch,
        };
        let mut body = Body::new(
            first.feet,
            look,
            0,
            [WeaponKind::Greatsword, WeaponKind::Hatchet],
            [false; 2],
            EquipLoad::Normal,
        );
        let mut other = 0;
        let mut turned = 0;
        let mut up: Vec<f32> = Vec::new();
        for (index, pair) in steps.windows(2).enumerate() {
            body.observe(
                &[pair[0].frame],
                index as u32 * STEP_MS,
                &SequenceTable::default(),
                |_| Some(ground),
            );
            let pose = body.pose();
            other += usize::from(pose.full_body.state != pair[1].full_body.0);
            turned += usize::from((pose.yaw - pair[1].facing).sin().abs() > 0.2);
            up.push((body.height() - pair[0].height).abs());
        }
        up.sort_by(f32::total_cmp);
        // The second client draws five frames a second, so its camera tells of a fall late.
        let late = if scene == "off-a-crate" { 2_u8 } else { 1 };
        assert!(
            other * 100 <= steps.len() * 8 * usize::from(late),
            "{scene}: {other} steps"
        );
        assert!(turned * 100 <= steps.len() * 5, "{scene}: {turned} steps");
        assert!(
            up[up.len() * 95 / 100] < 0.4 * f32::from(late),
            "{scene}: {up:?}"
        );
    }
}

/// How far the feet are from the owner's own, one second after each recorded dodge ended.
///
/// Each scene is `# name weapon1 weapon2 drawn load`, then a line per input frame: number,
/// keys, 1 while the owner dodges, camera yaw, pitch and place, the owner's own feet.
fn off_after_dodges(text: &str) -> Vec<(String, f32)> {
    const SETTLED: usize = 20;
    let mut offs = Vec::new();
    for scene in text.split("# ").skip(1) {
        let mut lines = scene.lines();
        let header: Vec<&str> = lines.next().expect("a header").split(' ').collect();
        let kind = |index: usize| WeaponKind::parse_name(header[index]).expect("a weapon");
        let load = match header[4] {
            "fast" => EquipLoad::Fast,
            "slow" => EquipLoad::Slow,
            _ => EquipLoad::Normal,
        };
        let steps: Vec<(InputFrame, bool, PlanarPoint)> = lines
            .map(|line| {
                let words: Vec<&str> = line.split(' ').collect();
                let number = |index: usize| -> f32 { words[index].parse().expect("a number") };
                let keys: Vec<InputAction> = words[1]
                    .chars()
                    .filter(|&key| key != '.')
                    .map(crate::owner_steps::action)
                    .collect();
                let frame = InputFrame {
                    id: words[0].parse().expect("a number"),
                    actions: InputActions::of(&keys),
                    yaw: number(3),
                    pitch: number(4),
                    camera: [number(5), number(6), number(7)],
                };
                (
                    frame,
                    words[2] == "1",
                    PlanarPoint::new(number(8), number(9)),
                )
            })
            .collect();
        let look = Look {
            yaw: steps[0].0.yaw,
            pitch: steps[0].0.pitch,
        };
        let kinds = [kind(1), kind(2)];
        let mut body = Body::new(steps[0].2, look, 10_000, kinds, [false; 2], load);
        match header[3] {
            "1" => body.animator.draw_at_once(Weapon::First),
            "2" => body.animator.draw_at_once(Weapon::Second),
            _ => {}
        }
        let mut dodge_ended = None;
        for (index, (frame, dodges, feet)) in steps.iter().enumerate() {
            let now_ms = 10_000 + u32::from(frame.id) * STEP_MS;
            body.observe(&[*frame], now_ms, &SequenceTable::default(), |_| None);
            if index > 0 && steps[index - 1].1 && !dodges {
                dodge_ended = Some(index);
            }
            if dodge_ended.is_some_and(|ended| index == ended + SETTLED) {
                let name = format!("{} frame {}", header[0], frame.id);
                offs.push((name, length(minus(body.feet(), *feet))));
            }
        }
    }
    offs
}

#[test]
fn a_dodge_back_ends_where_the_owner_is_though_the_camera_was_stopped() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../research/fixtures/weapons/owner-dodges.txt");
    let offs = off_after_dodges(&std::fs::read_to_string(path).expect("the scenes"));
    assert_eq!(offs.len(), 5);
    for (name, off) in offs {
        assert!(off < 0.4, "{name}: {off}");
    }
}

/// As `every_recording` of the animations: `EVERFALL_REPLAY_BODIES` and `EVERFALL_REPLAY_OUT`.
#[test]
#[ignore = "needs the recordings in .azoth"]
fn every_recorded_dodge() {
    let path = option_env!("EVERFALL_REPLAY_BODIES").unwrap_or_default();
    let out = option_env!("EVERFALL_REPLAY_OUT").unwrap_or_default();
    let text = std::fs::read_to_string(path).expect("the scenes");
    let lines: Vec<String> = off_after_dodges(&text)
        .iter()
        .map(|(name, off)| format!("{off:.2} {name}"))
        .collect();
    std::fs::write(out, lines.join("\n")).expect("out");
}
