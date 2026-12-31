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
pub(super) fn support(before: u16, now: u16) -> Support {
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
fn a_run_key_after_a_dodge_skips_the_run_start() {
    let look = Look {
        yaw: 0.0,
        pitch: 0.0,
    };
    let mut animator = Animator::new(
        look,
        0,
        [WeaponKind::Unarmed; 2],
        [false; 2],
        EquipLoad::Normal,
    );
    let mut now = 0;
    now += STEP_MS;
    animator.step(
        &InputActions::of(&[InputAction::Dodge]),
        look,
        Support::Ground,
        now,
        &SequenceTable::default(),
    );
    for _ in 0..40 {
        now += STEP_MS;
        animator.step(
            &InputActions::of(&[]),
            look,
            Support::Ground,
            now,
            &SequenceTable::default(),
        );
        if !matches!(animator.pose().motion, Motion::Dodge(_)) {
            break;
        }
    }
    assert!(!matches!(animator.pose().motion, Motion::Dodge(_)));
    now += STEP_MS;
    animator.step(
        &InputActions::of(&[InputAction::Forward]),
        look,
        Support::Ground,
        now,
        &SequenceTable::default(),
    );
    assert_eq!(animator.pose().motion, Motion::Run);
}

#[test]
fn an_aim_pressed_on_the_first_run_step_uses_the_walking_aim_pose() {
    let look = Look {
        yaw: 0.0,
        pitch: 0.0,
    };
    let mut animator = Animator::new(
        look,
        0,
        [WeaponKind::Blunderbuss, WeaponKind::Blunderbuss],
        [false; 2],
        EquipLoad::Normal,
    );
    animator.draw_at_once(Weapon::First);
    animator.step(
        &InputActions::of(&[InputAction::Forward, InputAction::Block]),
        look,
        Support::Ground,
        STEP_MS,
        &SequenceTable::default(),
    );
    let pose = animator.pose();
    assert_eq!(pose.full_body.state, 25);
    assert_eq!(pose.aim.and_then(|aim| aim.sequence), Some(406));
}

#[test]
fn walking_leaves_the_spear_swing_before_the_next_chain_attack() {
    let look = Look {
        yaw: 0.0,
        pitch: 0.0,
    };
    let mut animator = Animator::new(
        look,
        0,
        [WeaponKind::Spear, WeaponKind::Spear],
        [false; 2],
        EquipLoad::Normal,
    );
    animator.draw_at_once(Weapon::First);
    let mut seen = Vec::new();
    for now in (STEP_MS..=2_450).step_by(STEP_MS as usize) {
        let press = matches!(now, 50 | 550 | 1_150);
        let mut actions = vec![InputAction::Forward];
        if press {
            actions.push(InputAction::AttackPressed);
        }
        animator.step(
            &InputActions::of(&actions),
            look,
            Support::Ground,
            now,
            &SequenceTable::default(),
        );
        let motion = animator.pose().motion;
        if seen.last() != Some(&motion) {
            seen.push(motion);
        }
    }
    assert!(
        seen.windows(2)
            .any(|pair| pair == [Motion::Strike(1), Motion::RunStart]),
        "{seen:?}"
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

#[test]
fn a_musket_aims_shoots_and_reloads_on_the_three_client_layers() {
    let look = Look {
        yaw: 0.0,
        pitch: 0.0,
    };
    let table = SequenceTable::parse("musket\tidle\t604\n");
    let mut animator = Animator::new(
        look,
        0,
        [WeaponKind::Sword, WeaponKind::Musket],
        [false; 2],
        EquipLoad::Fast,
    );
    // Key 2 draws the musket; wait past the draw so the arms are free.
    animator.step(
        &InputActions::of(&[InputAction::SecondWeapon]),
        look,
        Support::Ground,
        50,
        &table,
    );
    for now_ms in (100..=1_000).step_by(50) {
        animator.step(
            &InputActions::of(&[]),
            look,
            Support::Ground,
            now_ms,
            &table,
        );
    }
    assert!(animator.pose().weapon.drawn);
    // Hold the right button: aim on the whole body, arms and AimPose layer.
    animator.step(
        &InputActions::of(&[InputAction::Block]),
        look,
        Support::Ground,
        1_050,
        &table,
    );
    let pose = animator.pose();
    assert_ne!(
        pose.motion,
        Motion::Guard,
        "a musket aims, it does not guard"
    );
    assert_eq!(pose.full_body.sequence, Some(4028));
    assert_eq!(
        (pose.upper_body.state, pose.upper_body.sequence),
        (35, Some(3543))
    );
    let aim = pose.aim.expect("AimPose layer");
    assert_eq!((aim.state, aim.sequence), (45, Some(405)));
    for now_ms in (1_100..=1_300).step_by(50) {
        animator.step(
            &InputActions::of(&[InputAction::Block]),
            look,
            Support::Ground,
            now_ms,
            &table,
        );
    }
    assert_eq!(animator.pose().upper_body.sequence, Some(4248));
    // Fire and then let the auto reload run.
    animator.step(
        &InputActions::of(&[InputAction::Block, InputAction::AttackPressed]),
        look,
        Support::Ground,
        1_350,
        &table,
    );
    let pose = animator.pose();
    assert_eq!(
        (pose.upper_body.state, pose.upper_body.sequence),
        (35, Some(1534))
    );
    assert_eq!(pose.aim.expect("aimed shot AimPose").sequence, Some(405));
    for now_ms in (1_400..=1_700).step_by(50) {
        animator.step(
            &InputActions::of(&[]),
            look,
            Support::Ground,
            now_ms,
            &table,
        );
    }
    let pose = animator.pose();
    assert_eq!(
        (pose.upper_body.state, pose.upper_body.sequence),
        (38, Some(887))
    );
    for now_ms in (1_750..=3_450).step_by(50) {
        animator.step(
            &InputActions::of(&[]),
            look,
            Support::Ground,
            now_ms,
            &table,
        );
    }
    assert_eq!(
        animator.pose().upper_body.state,
        44,
        "back to Free after reload"
    );
}

#[test]
fn sword_and_shield_block_light_and_heavy_use_the_action_bits() {
    let look = Look {
        yaw: 0.0,
        pitch: 0.0,
    };
    let table = SequenceTable::default();
    let mut animator = Animator::new(
        look,
        0,
        [WeaponKind::SwordShield, WeaponKind::Musket],
        [true, false],
        EquipLoad::Normal,
    );
    animator.step(
        &InputActions::of(&[InputAction::FirstWeapon]),
        look,
        Support::Ground,
        50,
        &table,
    );
    for now in (100..=700).step_by(50) {
        animator.step(&InputActions::of(&[]), look, Support::Ground, now, &table);
    }
    assert!(animator.pose().weapon.drawn);
    animator.step(
        &InputActions::of(&[InputAction::Block]),
        look,
        Support::Ground,
        750,
        &table,
    );
    assert_eq!(animator.pose().motion, Motion::Guard);
    animator.step(
        &InputActions::of(&[InputAction::AttackPressed]),
        look,
        Support::Ground,
        800,
        &table,
    );
    assert!(matches!(animator.pose().motion, Motion::WindUp(0)));
    for now in (850..=1_700).step_by(50) {
        animator.step(
            &InputActions::of(&[InputAction::AttackHeld]),
            look,
            Support::Ground,
            now,
            &table,
        );
    }
    assert!(matches!(animator.pose().motion, Motion::Heavy(0)));
    assert_eq!(animator.pose().aim, None);
}

#[test]
fn unknown_action_states_fall_back_to_the_neutral_pose() {
    let look = Look {
        yaw: 0.0,
        pitch: 0.0,
    };
    let good = Pose::standing(look, 100);
    let (same, invalid) = good.checked_action();
    assert!(!invalid);
    assert_eq!(same, good);
    let mut bad = good;
    bad.upper_body = Playing {
        state: 99,
        state_since_ms: 100,
        sequence: Some(123),
        sequence_since_ms: 100,
    };
    let (fixed, invalid) = bad.checked_action();
    assert!(invalid);
    assert_eq!(fixed.upper_body.state, 44);
    assert_eq!(fixed.upper_body.sequence, None);
    assert_eq!(fixed.aim, None);
    let mut bad_aim = good;
    bad_aim.aim = Some(Playing {
        state: 45,
        state_since_ms: 100,
        sequence: None,
        sequence_since_ms: 100,
    });
    let (fixed, invalid) = bad_aim.checked_action();
    assert!(invalid);
    assert_eq!(fixed.upper_body.state, 44);
    assert_eq!(fixed.aim, None);
}

/// A player with this weapon drawn in the first slot, and the time of the last step.
fn armed(kind: WeaponKind) -> (Animator, u32) {
    let look = Look {
        yaw: 0.0,
        pitch: 0.0,
    };
    let kinds = [kind, WeaponKind::Hatchet];
    let mut animator = Animator::new(look, 0, kinds, [false; 2], EquipLoad::Normal);
    let mut now_ms = 0;
    press(&mut animator, &mut now_ms, &[InputAction::FirstWeapon], 1);
    press(&mut animator, &mut now_ms, &[], 40);
    assert_eq!(animator.pose().upper_body.state, 44, "the draw is over");
    (animator, now_ms)
}

fn press(animator: &mut Animator, now_ms: &mut u32, keys: &[InputAction], steps: u32) {
    let look = animator.pose().look;
    for _ in 0..steps {
        *now_ms += STEP_MS;
        animator.step(
            &InputActions::of(keys),
            look,
            Support::Ground,
            *now_ms,
            &SequenceTable::default(),
        );
    }
}

fn upper(animator: &Animator) -> (u16, Option<u16>) {
    let playing = animator.pose().upper_body;
    (playing.state, playing.sequence)
}

#[test]
fn an_action_keeps_the_time_it_began() {
    // The observer's client held every shot, aim and reload at 0.04 to 0.14 s while the
    // server began them again each step (`live2-B-sees-musket.json`).
    let (mut animator, mut now_ms) = armed(WeaponKind::Musket);
    press(&mut animator, &mut now_ms, &[InputAction::AttackPressed], 1);
    let shot_ms = now_ms;
    for _ in 0..20 {
        press(&mut animator, &mut now_ms, &[], 1);
        assert_eq!(upper(&animator), (32, Some(73)));
        assert_eq!(animator.pose().upper_body.sequence_since_ms, shot_ms);
    }
}

#[test]
fn a_cast_plays_on_the_arms_until_its_end() {
    let (mut animator, mut now_ms) = armed(WeaponKind::FireStaff);
    press(&mut animator, &mut now_ms, &[InputAction::AttackPressed], 1);
    assert_eq!(upper(&animator), (32, Some(131)));
    press(&mut animator, &mut now_ms, &[], 24);
    assert_eq!(upper(&animator), (32, Some(3949)), "1,150 ms in");
    assert_eq!(animator.pose().motion, Motion::Idle, "the body stands");
    press(&mut animator, &mut now_ms, &[], 1);
    assert_eq!(upper(&animator), (44, None));
}

#[test]
fn a_dodge_and_another_weapon_end_a_cast_after_its_time_and_a_sheathe_does_not() {
    for (keys, waits_ms, state) in [
        (InputAction::Dodge, 700, 44),
        (InputAction::SecondWeapon, 900, 43),
        (InputAction::Sheathe, 1_350, 44),
    ] {
        let (mut animator, mut now_ms) = armed(WeaponKind::IceGauntlet);
        press(&mut animator, &mut now_ms, &[InputAction::AttackPressed], 1);
        press(&mut animator, &mut now_ms, &[], 4);
        assert_eq!(upper(&animator), (32, Some(103)));
        // The key falls 200 ms into the cast.
        press(&mut animator, &mut now_ms, &[keys], 1);
        press(&mut animator, &mut now_ms, &[], waits_ms / STEP_MS - 5);
        assert_eq!(upper(&animator), (32, Some(103)), "{keys:?}");
        press(&mut animator, &mut now_ms, &[], 1);
        assert_eq!(upper(&animator).0, state, "{keys:?}");
        for _ in 0..60 {
            press(&mut animator, &mut now_ms, &[], 1);
            assert_ne!(upper(&animator).0, 32, "{keys:?}: the cast came back");
        }
    }
}

#[test]
fn a_guard_cuts_a_windup_at_once_and_a_heavy_cast_after_its_time() {
    let guard: &[InputAction] = &[InputAction::Block];
    let (mut animator, mut now_ms) = armed(WeaponKind::FireStaff);
    press(&mut animator, &mut now_ms, &[InputAction::AttackPressed], 1);
    let both = [InputAction::AttackHeld, InputAction::Block];
    press(&mut animator, &mut now_ms, &both, 1);
    assert_eq!(upper(&animator).0, 36);

    let (mut animator, mut now_ms) = armed(WeaponKind::FireStaff);
    press(&mut animator, &mut now_ms, &[InputAction::AttackPressed], 1);
    press(&mut animator, &mut now_ms, &[InputAction::AttackHeld], 13);
    assert_eq!(upper(&animator), (32, Some(3575)));
    press(&mut animator, &mut now_ms, guard, 17);
    assert_eq!(upper(&animator), (32, Some(3575)), "850 ms in");
    press(&mut animator, &mut now_ms, guard, 1);
    assert_eq!(upper(&animator).0, 36);
}

#[test]
fn a_click_just_after_a_draw_is_an_attack() {
    for (kind, draw_ms, sequence) in [
        (WeaponKind::LifeStaff, 500, 933),
        (WeaponKind::IceGauntlet, 1_000, 3623),
        (WeaponKind::VoidGauntlet, 1_000, 115),
        (WeaponKind::Bow, 550, 4719),
        (WeaponKind::Musket, 700, 73),
        (WeaponKind::Blunderbuss, 700, 96),
    ] {
        for (kinds, key) in [
            ([kind, WeaponKind::Hatchet], InputAction::FirstWeapon),
            ([WeaponKind::Hatchet, kind], InputAction::SecondWeapon),
        ] {
            let look = Look {
                yaw: 0.0,
                pitch: 0.0,
            };
            let mut animator = Animator::new(look, 0, kinds, [false; 2], EquipLoad::Normal);
            let mut now_ms = 0;
            press(&mut animator, &mut now_ms, &[key], 1);
            press(&mut animator, &mut now_ms, &[], draw_ms / STEP_MS - 1);
            assert_eq!(upper(&animator).0, 43, "{kind:?} {key:?}: still drawing");
            press(&mut animator, &mut now_ms, &[InputAction::AttackPressed], 1);
            assert_eq!(upper(&animator), (32, Some(sequence)), "{kind:?} {key:?}");
        }
    }
}

#[test]
fn a_draw_and_a_sheathe_take_the_time_of_the_weapon() {
    let look = Look {
        yaw: 0.0,
        pitch: 0.0,
    };
    // A draw or a sheathe of `None` was not measured.
    for (kind, draw_ms, sheathe_ms) in [
        (WeaponKind::SwordShield, Some(850), None),
        (WeaponKind::FlailShield, Some(900), None),
        (WeaponKind::Flail, None, Some(600)),
        (WeaponKind::Rapier, Some(1_000), None),
        (WeaponKind::Hatchet, Some(850), Some(400)),
        (WeaponKind::Greatsword, Some(1_500), Some(800)),
        (WeaponKind::GreatAxe, Some(1_000), None),
        (WeaponKind::Warhammer, Some(1_000), None),
        (WeaponKind::Spear, Some(700), None),
        (WeaponKind::Bow, Some(550), Some(1_000)),
        (WeaponKind::Musket, Some(700), Some(1_000)),
        (WeaponKind::Blunderbuss, Some(700), Some(1_000)),
        (WeaponKind::FireStaff, Some(500), Some(950)),
        (WeaponKind::LifeStaff, Some(500), Some(950)),
        (WeaponKind::IceGauntlet, Some(1_000), Some(900)),
        (WeaponKind::VoidGauntlet, Some(1_000), Some(900)),
    ] {
        for key in [InputAction::FirstWeapon, InputAction::SecondWeapon] {
            let mut animator = Animator::new(look, 0, [kind; 2], [false; 2], EquipLoad::Normal);
            let mut now_ms = 0;
            for (key, measured_ms) in [(key, draw_ms), (InputAction::Sheathe, sheathe_ms)] {
                press(&mut animator, &mut now_ms, &[key], 1);
                let mut lasts_ms = 0;
                while upper(&animator).0 == 43 {
                    lasts_ms += STEP_MS;
                    press(&mut animator, &mut now_ms, &[], 1);
                }
                if let Some(measured_ms) = measured_ms {
                    assert_eq!(lasts_ms, measured_ms, "{kind:?} {key:?}");
                }
            }
        }
    }
}

#[test]
fn a_fire_staff_drawn_in_a_crouch_takes_its_own_time() {
    let look = Look {
        yaw: 0.0,
        pitch: 0.0,
    };
    let kinds = [WeaponKind::Hatchet, WeaponKind::FireStaff];
    let mut animator = Animator::new(look, 0, kinds, [false; 2], EquipLoad::Normal);
    animator.hold(Posture::Crouch);
    let mut now_ms = 0;
    press(&mut animator, &mut now_ms, &[InputAction::SecondWeapon], 1);
    press(&mut animator, &mut now_ms, &[], 24);
    assert_eq!(upper(&animator).0, 43, "1,200 ms in");
    press(&mut animator, &mut now_ms, &[], 1);
    assert_eq!(upper(&animator).0, 44);
}

#[test]
fn a_dodge_leaves_an_aim_at_once_unless_it_shoots_or_goes_up() {
    // The recordings of the shot and of a weapon on its way up are in `replay`.
    let aim: &[InputAction] = &[InputAction::Block];
    let shoot: &[InputAction] = &[InputAction::Block, InputAction::AttackPressed];
    for (kind, ready, after_shot) in [
        (WeaponKind::Bow, 2224, 2205),
        (WeaponKind::Blunderbuss, 4224, 4247),
        (WeaponKind::Musket, 3543, 887),
    ] {
        for (part, steps) in [
            ("aiming", vec![(aim, 12)]),
            ("after the shot", vec![(aim, 12), (shoot, 1), (aim, 16)]),
            ("lowering", vec![(aim, 12), (&[], 1)]),
        ] {
            for way in [
                None,
                Some(InputAction::Forward),
                Some(InputAction::Left),
                Some(InputAction::Right),
                Some(InputAction::Back),
            ] {
                let (mut animator, mut now_ms) = armed(kind);
                for &(keys, count) in &steps {
                    press(&mut animator, &mut now_ms, keys, count);
                }
                if part == "after the shot" {
                    assert_eq!(upper(&animator).1, Some(after_shot), "{kind:?}");
                }
                let mut keys = vec![InputAction::Dodge];
                keys.extend(way);
                if part != "lowering" {
                    keys.push(InputAction::Block);
                }
                press(&mut animator, &mut now_ms, &keys, 1);
                if part == "lowering" && kind != WeaponKind::Blunderbuss {
                    // It comes down for 100 ms first.
                    let motion = animator.pose().motion;
                    assert!(!matches!(motion, Motion::Dodge(_)), "{kind:?} {way:?}");
                    press(&mut animator, &mut now_ms, &[], 2);
                }
                let pose = animator.pose();
                assert!(
                    matches!(pose.motion, Motion::Dodge(_)),
                    "{kind:?} {part} {way:?}"
                );
                assert_eq!((pose.upper_body.state, pose.aim), (44, None), "{kind:?}");
                // The button is still down: 250 ms later the aim is on its way again, or the
                // empty weapon reloads in the last step of the whole dodge.
                let empty = kind == WeaponKind::Musket && part == "after the shot";
                let (steps, next) = if empty { (9, 887) } else { (5, ready) };
                press(&mut animator, &mut now_ms, aim, steps);
                assert_eq!(upper(&animator).1, Some(next), "{kind:?} {part} {way:?}");
            }
        }
    }
}

#[test]
fn an_aim_asked_for_during_a_dodge_begins_as_one_that_was_held() {
    // Not measured: this is what a held button does.
    for (kind, ready) in [
        (WeaponKind::Bow, 2224),
        (WeaponKind::Blunderbuss, 4224),
        (WeaponKind::Musket, 3543),
    ] {
        let (mut animator, mut now_ms) = armed(kind);
        press(&mut animator, &mut now_ms, &[InputAction::Dodge], 1);
        press(&mut animator, &mut now_ms, &[], 1);
        press(&mut animator, &mut now_ms, &[InputAction::Block], 3);
        assert_eq!(upper(&animator).0, 44, "{kind:?}");
        press(&mut animator, &mut now_ms, &[InputAction::Block], 1);
        assert_eq!(upper(&animator).1, Some(ready), "{kind:?}");
    }
}
