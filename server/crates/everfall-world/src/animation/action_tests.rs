//! The owner's own client in numbers: what its arms played for these buttons
//! (`probe-*.json` of `run-20261227-weapon-parade-live` and `r1` to `r5` of
//! `run-20261225-weapon-animations`, client 97f17df3).

use super::*;

const STEP_MS: u32 = 50;

/// When a button is down, from its first step to its release.
type Held = (u32, u32);

fn input(left: &[Held], right: &[Held], now_ms: u32) -> ActionInput {
    let down = |held: &[Held]| held.iter().any(|&(from, to)| (from..to).contains(&now_ms));
    let pressed = left.iter().any(|&(from, _)| from == now_ms);
    ActionInput {
        secondary: down(right),
        attack_pressed: pressed,
        attack_held: down(left) && !pressed,
    }
}

/// Every sequence of one layer as (when it began, state, sequence, how long it lasted).
fn layer(
    kind: WeaponKind,
    left: &[Held],
    right: &[Held],
    until_ms: u32,
    pick: fn(&ActionOverlay) -> Option<Playing>,
) -> Vec<(u32, u16, u16, u32)> {
    let mut actions = Actions::default();
    let mut seen: Vec<(u32, u16, u16, u32)> = Vec::new();
    for now_ms in (0..until_ms).step_by(STEP_MS as usize) {
        let mut input = input(left, right, now_ms);
        input.secondary &= !actions.holds_secondary(now_ms);
        let overlay = actions.step(Some(kind), input, Hands::Free, now_ms);
        let Some(playing) = pick(&overlay) else {
            continue;
        };
        let since_ms = playing.sequence_since_ms;
        let sequence = playing.sequence.expect("an action has a sequence");
        match seen.last_mut() {
            Some(last) if (last.0, last.2) == (since_ms, sequence) => last.3 += STEP_MS,
            _ => seen.push((since_ms, playing.state, sequence, STEP_MS)),
        }
    }
    seen
}

fn arms(
    kind: WeaponKind,
    left: &[Held],
    right: &[Held],
    until_ms: u32,
) -> Vec<(u32, u16, u16, u32)> {
    layer(kind, left, right, until_ms, |overlay| overlay.upper)
}

#[test]
fn a_light_cast_lasts_as_long_as_the_owners() {
    for (kind, windup, cast, lasts_ms) in [
        (WeaponKind::FireStaff, 131, 3949, 1_200),
        (WeaponKind::LifeStaff, 933, 139, 1_200),
        (WeaponKind::IceGauntlet, 3623, 103, 1_350),
        // The owner's was cut by its next press; this is how much of it was seen.
        (WeaponKind::VoidGauntlet, 115, 118, 1_450),
    ] {
        assert_eq!(
            arms(kind, &[(0, 50)], &[], 3_000),
            [(0, 32, windup, 50), (50, 32, cast, lasts_ms)],
            "{kind:?}"
        );
    }
}

#[test]
fn a_click_seen_as_held_for_one_step_is_still_a_light_cast() {
    assert_eq!(
        arms(WeaponKind::LifeStaff, &[(0, 100)], &[], 3_000),
        [(0, 32, 933, 100), (100, 32, 139, 1_200)]
    );
}

#[test]
fn a_third_light_cast_apart_from_the_others_is_the_same_cast() {
    // The 3575 once written down as fire's third light cast followed a 900 ms hold.
    let seen = arms(
        WeaponKind::FireStaff,
        &[(0, 50), (1_500, 1_550), (3_000, 3_050)],
        &[],
        6_000,
    );
    let casts: Vec<u16> = seen.iter().map(|row| row.2).collect();
    assert_eq!(casts, [131, 3949, 131, 3949, 131, 3949]);
}

#[test]
fn a_held_button_casts_the_heavy_one_after_650_ms() {
    for (kind, windup, heavy, lasts_ms) in [
        (WeaponKind::FireStaff, 131, 3575, 1_100),
        (WeaponKind::LifeStaff, 933, 140, 1_250),
        (WeaponKind::IceGauntlet, 3623, 2617, 1_050),
        (WeaponKind::VoidGauntlet, 115, 2426, 1_650),
    ] {
        assert_eq!(
            arms(kind, &[(0, 1_100)], &[], 4_000),
            [(0, 32, windup, 650), (650, 32, heavy, lasts_ms)],
            "{kind:?}"
        );
    }
}

#[test]
fn a_press_during_a_cast_chains_the_next_one() {
    // r2-A: the button is down again as the chain goes on, so it draws back once more.
    assert_eq!(
        arms(
            WeaponKind::FireStaff,
            &[(0, 50), (500, 600), (1_000, 1_100)],
            &[],
            4_000
        ),
        [
            (0, 32, 131, 50),
            (50, 32, 3949, 950),
            (1_000, 32, 131, 100),
            (1_100, 32, 3949, 1_200)
        ]
    );
    // r2-B and r4-A: the button is up, so the next cast follows at once. The third press
    // comes 100 ms into it and does nothing.
    let clicks = [(0, 50), (550, 600), (1_000, 1_050)];
    assert_eq!(
        arms(WeaponKind::IceGauntlet, &clicks, &[], 4_000),
        [(0, 32, 3623, 50), (50, 32, 103, 900), (950, 32, 103, 1_350)]
    );
    assert_eq!(
        arms(WeaponKind::VoidGauntlet, &clicks, &[], 4_000),
        [(0, 32, 115, 50), (50, 32, 118, 900), (950, 32, 119, 1_700)]
    );
}

#[test]
fn a_press_after_the_chain_begins_a_new_one() {
    let seen = arms(
        WeaponKind::VoidGauntlet,
        &[(0, 50), (1_400, 1_450)],
        &[],
        4_000,
    );
    assert_eq!(
        seen,
        [
            (0, 32, 115, 50),
            (50, 32, 118, 1_350),
            (1_400, 32, 115, 50),
            (1_450, 32, 118, 1_450)
        ]
    );
}

#[test]
fn each_cast_is_a_new_state_and_a_reload_is_one() {
    let mut actions = Actions::default();
    let fire = Some(WeaponKind::FireStaff);
    let windup = actions.step(fire, input(&[(0, 50)], &[], 0), Hands::Free, 0);
    let cast = actions.step(fire, ActionInput::default(), Hands::Free, 50);
    assert_eq!(windup.upper.map(|playing| playing.state_since_ms), Some(0));
    assert_eq!(cast.upper.map(|playing| playing.state_since_ms), Some(50));

    let mut actions = Actions::default();
    let mut states = Vec::new();
    for now_ms in (0..2_600).step_by(STEP_MS as usize) {
        let input = input(&[(0, 50)], &[], now_ms);
        let overlay = actions.step(Some(WeaponKind::Musket), input, Hands::Free, now_ms);
        states.extend(overlay.upper.map(|playing| playing.state_since_ms));
    }
    states.dedup();
    assert_eq!(states, [0, 1_100], "one shot, one reload of two sequences");
}

#[test]
fn the_void_gauntlet_channels_with_the_right_button() {
    assert_eq!(
        arms(WeaponKind::VoidGauntlet, &[], &[(0, 1_300)], 4_000),
        [(0, 32, 120, 1_300), (1_300, 32, 127, 1_350)]
    );
    // After a heavy cast the right button waits.
    assert_eq!(
        arms(
            WeaponKind::VoidGauntlet,
            &[(0, 900)],
            &[(1_400, 1_700)],
            1_700
        ),
        [
            (0, 32, 115, 650),
            (650, 32, 2426, 800),
            (1_450, 32, 120, 250)
        ]
    );
    assert!(!guards(WeaponKind::VoidGauntlet));
    assert!(guards(WeaponKind::FireStaff));
}

#[test]
fn a_musket_shoots_once_and_reloads_whatever_is_pressed() {
    assert_eq!(
        arms(
            WeaponKind::Musket,
            &[(0, 50), (550, 600), (1_450, 1_500), (2_950, 3_000)],
            &[],
            4_000
        ),
        [
            (0, 32, 73, 1_100),
            (1_100, 38, 887, 600),
            (1_700, 38, 1715, 900),
            (2_950, 32, 73, 1_050)
        ]
    );
    let pose = layer(WeaponKind::Musket, &[(0, 50)], &[], 3_000, |overlay| {
        overlay.aim
    });
    assert_eq!(pose, [(100, 45, 415, 1_000)]);
}

#[test]
fn a_musket_aims_and_lowers() {
    let right = [(0, 700)];
    assert_eq!(
        arms(WeaponKind::Musket, &[], &right, 3_000),
        [
            (0, 35, 3543, 250),
            (250, 35, 4248, 450),
            (700, 35, 3526, 1_000)
        ]
    );
    let pose = layer(WeaponKind::Musket, &[], &right, 3_000, |overlay| {
        overlay.aim
    });
    assert_eq!(pose, [(0, 45, 405, 800)]);
}

#[test]
fn aiming_cuts_the_end_of_a_reload_and_a_held_button_shoots() {
    let left = [(0, 50), (1_850, 2_650)];
    let right = [(2_300, 2_600)];
    assert_eq!(
        arms(WeaponKind::Musket, &left, &right, 3_000),
        [
            (0, 32, 73, 1_100),
            (1_100, 38, 887, 600),
            (1_700, 38, 1715, 600),
            (2_300, 35, 3543, 250),
            (2_550, 35, 1534, 300),
            (2_850, 38, 887, 150)
        ]
    );
    let pose = layer(WeaponKind::Musket, &left, &right, 3_000, |overlay| {
        overlay.aim
    });
    assert_eq!(pose, [(100, 45, 415, 1_000), (2_300, 45, 405, 550)]);
}

#[test]
fn a_blunderbuss_reloads_after_its_second_shot() {
    assert_eq!(
        arms(
            WeaponKind::Blunderbuss,
            &[(0, 50), (500, 550), (1_000, 1_050), (4_000, 5_050)],
            &[],
            6_000
        ),
        [
            (0, 32, 96, 900),
            (1_000, 32, 96, 800),
            (1_800, 38, 95, 600),
            (4_000, 32, 96, 900)
        ]
    );
}

#[test]
fn a_bow_chains_its_shots_and_never_reloads() {
    let left = [(0, 50), (500, 550), (1_000, 1_050)];
    assert_eq!(
        arms(WeaponKind::Bow, &left, &[], 4_000),
        [(0, 32, 4719, 950), (950, 32, 4719, 1_600)]
    );
    assert_eq!(
        arms(WeaponKind::Bow, &[], &[(0, 1_300)], 4_000),
        [
            (0, 35, 2224, 400),
            (400, 35, 3301, 900),
            (1_300, 35, 2957, 800)
        ]
    );
}

#[test]
fn a_change_of_weapon_ends_the_action() {
    let mut actions = Actions::default();
    let press = input(&[(0, 50)], &[], 0);
    let fire = Some(WeaponKind::FireStaff);
    assert!(actions.step(fire, press, Hands::Free, 0).upper.is_some());
    let none = ActionInput::default();
    let life = Some(WeaponKind::LifeStaff);
    assert_eq!(
        actions.step(life, none, Hands::Free, 50),
        ActionOverlay::default()
    );
    assert_eq!(
        actions.step(fire, none, Hands::Free, 100),
        ActionOverlay::default()
    );
}
