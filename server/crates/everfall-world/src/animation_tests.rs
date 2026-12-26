use super::*;
use crate::body::STEP_MS;
use crate::owner_steps::scenes;

#[test]
fn the_body_plays_what_the_owner_plays() {
    for (name, steps) in scenes() {
        let first = &steps[0];
        let look = |step: &crate::owner_steps::OwnerStep| Look {
            yaw: step.frame.yaw,
            pitch: step.frame.pitch,
        };
        let mut animator = Animator::new(
            look(first),
            0,
            [WeaponKind::Greatsword, WeaponKind::Hatchet],
            [false; 2],
            EquipLoad::Normal,
        );
        let sequence = first.full_body.1;
        animator.stance.drawn = !matches!(sequence, Some(1080 | 2793));
        if sequence == Some(4077) {
            animator.stance.weapon = Weapon::Second;
        }
        let mut wrong = 0;
        let mut turned = 0;
        for (index, pair) in steps.windows(2).enumerate() {
            let now_ms = index as u32 * STEP_MS;
            let support = support(pair[0].full_body.0, pair[1].full_body.0);
            animator.step(
                &pair[0].frame.actions,
                look(&pair[0]),
                support,
                now_ms,
                &SequenceTable::default(),
            );
            let pose = animator.pose();
            let full_body = (pose.full_body.state, pose.full_body.sequence);
            let upper_body = (pose.upper_body.state, pose.upper_body.sequence);
            if (full_body, upper_body) != (pair[1].full_body, pair[1].upper_body) {
                wrong += 1;
            }
            if turn_between(pose.yaw, pair[1].facing) > 0.2 {
                turned += 1;
            }
        }
        // What is left: a stop on a slope takes the other foot, and single steps. In one scene
        // a jump also hits something, and a client that draws five frames a second lands
        // earlier. The keys tell neither.
        let allowed = match name.as_str() {
            // The one ledge had other feet under it than the keys tell.
            "set-first-weapon-off-a-ledge" => 11,
            // A short scene that begins with a weapon in hand.
            "against-a-post" => 17,
            // One single step aside right after a landing.
            "set-release-on-landing-b" => 7,
            "slow-client" => 8,
            // Opening it on the move took 800 ms once and 1600 ms once.
            "inventory-moving" => 6,
            _ => 4,
        };
        assert!(
            wrong * 100 <= steps.len() * allowed,
            "{name}: {wrong} of {} steps play something else",
            steps.len()
        );
        // The inventory turns the player 180 degrees in 300 ms, so one step early counts here.
        // Only the camera tells where a player climbs, so the test of the body checks that.
        let allowed = match name.as_str() {
            name if name.starts_with("set-climb") => 100,
            "set-first-weapon-off-a-ledge" | "set-stand-landings" => 2,
            // The body also turns as the first run of these scenes begins.
            name if name.starts_with("inventory") || name.starts_with("set-release") => 3,
            _ => 1,
        };
        assert!(
            turned * 100 <= steps.len() * allowed,
            "{name}: {turned} steps face elsewhere"
        );
    }
}

/// What the owner's body had under it as it went from one state to the next.
fn support(before: u16, now: u16) -> Support {
    const JUMP: u16 = 13;
    match (before, now) {
        (_, 10) => Support::Ledge,
        (_, 12) | (JUMP, JUMP) => Support::Air,
        _ => Support::Ground,
    }
}

fn turn_between(one: f32, other: f32) -> f32 {
    ((one - other + PI).rem_euclid(TAU) - PI).abs()
}

fn play(steps: &[(&[InputAction], u32)]) -> Vec<Motion> {
    let look = Look {
        yaw: 0.0,
        pitch: 0.0,
    };
    let mut animator = Animator::new(
        look,
        0,
        [WeaponKind::Greatsword, WeaponKind::Hatchet],
        [false; 2],
        EquipLoad::Normal,
    );
    let mut seen = vec![Motion::Idle];
    let mut now_ms = 0;
    for &(actions, count) in steps {
        for _ in 0..count {
            now_ms += STEP_MS;
            let pose = animator.pose();
            let jumping = matches!(pose.motion, Motion::Jump(_))
                && now_ms - pose.full_body.sequence_since_ms < 900;
            let support = if jumping {
                Support::Air
            } else {
                Support::Ground
            };
            animator.step(
                &InputActions::of(actions),
                look,
                support,
                now_ms,
                &SequenceTable::default(),
            );
            let motion = animator.pose().motion;
            if seen.last() != Some(&motion) {
                seen.push(motion);
            }
        }
    }
    seen
}

#[test]
fn a_small_step_never_becomes_a_run() {
    assert_eq!(
        play(&[(&[InputAction::Forward], 2), (&[], 30)]),
        [
            Motion::Idle,
            Motion::RunStart,
            Motion::StepStop,
            Motion::Idle
        ]
    );
}

#[test]
fn an_attack_is_not_a_run_even_with_a_movement_key() {
    let forward = InputAction::Forward;
    let seen = play(&[
        (&[InputAction::AttackPressed, forward], 1),
        (&[forward], 20),
        (&[], 40),
    ]);
    assert_eq!(
        seen,
        [
            Motion::Idle,
            Motion::WindUp(0),
            Motion::Strike(0),
            Motion::Idle
        ]
    );
}

#[test]
fn dodges_chain_until_the_player_is_tired() {
    let dodge: &[InputAction] = &[InputAction::Dodge];
    let row = [(dodge, 1), (&[][..], 14)];
    let seen = play(&[row, row, row, row].concat());
    let rolls = seen
        .iter()
        .filter(|motion| matches!(motion, Motion::Dodge(_)))
        .count();
    assert_eq!(rolls, 3, "{seen:?}");
}

#[test]
fn a_running_jump_goes_on_as_a_run() {
    let forward = InputAction::Forward;
    let ahead = Some(Way::Ahead);
    assert_eq!(
        play(&[
            (&[forward], 10),
            (&[forward, InputAction::Jump], 1),
            (&[forward], 25),
            (&[], 30),
        ]),
        [
            Motion::Idle,
            Motion::RunStart,
            Motion::Jump(ahead),
            Motion::Land(ahead),
            Motion::Run,
            Motion::RunStop,
            Motion::Idle,
        ]
    );
}

#[test]
fn a_dodge_freezes_the_load_class_it_started_with() {
    let look = Look {
        yaw: 0.0,
        pitch: 0.0,
    };
    let table = SequenceTable::parse(
        "sword\tdodge_fast_ahead\t111\nsword\tdodge_ahead\t222\nsword\tdodge_slow_ahead\t333\n",
    );
    let mut animator = Animator::new(
        look,
        0,
        [WeaponKind::Sword, WeaponKind::Sword],
        [false; 2],
        EquipLoad::Fast,
    );
    animator.stance.drawn = true;
    let dodge_ahead = InputActions::of(&[InputAction::Dodge, InputAction::Forward]);
    animator.step(&dodge_ahead, look, Support::Ground, 50, &table);
    assert!(matches!(animator.pose().motion, Motion::Dodge(Way::Ahead)));
    assert_eq!(animator.pose().full_body.sequence, Some(111));
    animator.wear(
        [WeaponKind::Sword, WeaponKind::Sword],
        [false; 2],
        EquipLoad::Slow,
    );
    // Exhaust the dodge and spend the stamina, so the stance changes on the next
    // step and the sequence is selected again: it must still use the frozen load.
    let _ = animator.stamina.dodge(0, 100.0);
    animator.step(&InputActions::of(&[]), look, Support::Ground, 100, &table);
    assert!(matches!(animator.pose().motion, Motion::Dodge(Way::Ahead)));
    assert_eq!(
        animator.pose().full_body.sequence,
        Some(111),
        "changing gear mid-dodge waits for the next dodge"
    );
}

#[test]
fn an_overburdened_player_cannot_dodge_or_jump() {
    let look = Look {
        yaw: 0.0,
        pitch: 0.0,
    };
    let mut animator = Animator::new(
        look,
        0,
        [WeaponKind::Greatsword, WeaponKind::Hatchet],
        [false; 2],
        EquipLoad::Overburdened,
    );
    animator.step(
        &InputActions::of(&[InputAction::Dodge]),
        look,
        Support::Ground,
        50,
        &SequenceTable::default(),
    );
    assert_eq!(animator.pose().motion, Motion::Idle, "no dodge");
    animator.step(
        &InputActions::of(&[InputAction::Jump]),
        look,
        Support::Ground,
        100,
        &SequenceTable::default(),
    );
    assert_eq!(animator.pose().motion, Motion::Idle, "no jump");
}

#[test]
fn the_normal_and_slow_loads_still_dodge_and_jump() {
    let look = Look {
        yaw: 0.0,
        pitch: 0.0,
    };
    for load in [EquipLoad::Fast, EquipLoad::Normal, EquipLoad::Slow] {
        let mut animator = Animator::new(
            look,
            0,
            [WeaponKind::Greatsword, WeaponKind::Hatchet],
            [false; 2],
            load,
        );
        animator.step(
            &InputActions::of(&[InputAction::Dodge, InputAction::Forward]),
            look,
            Support::Ground,
            50,
            &SequenceTable::default(),
        );
        assert!(
            matches!(animator.pose().motion, Motion::Dodge(Way::Ahead)),
            "{load:?} dodges"
        );
        let mut jumper = Animator::new(
            look,
            0,
            [WeaponKind::Greatsword, WeaponKind::Hatchet],
            [false; 2],
            load,
        );
        jumper.step(
            &InputActions::of(&[InputAction::Jump]),
            look,
            Support::Ground,
            50,
            &SequenceTable::default(),
        );
        assert!(
            matches!(jumper.pose().motion, Motion::Jump(_)),
            "{load:?} jumps"
        );
    }
}
