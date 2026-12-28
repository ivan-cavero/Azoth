use everfall_wire::InputActions;

use super::view::RIGHT;
use super::*;
use crate::owner_steps::{OwnerStep, scenes};

/// How far the feet are from the owner's own. The camera of a step was placed from where the
/// player stood in it or in the step before, whichever the client had drawn.
fn off(body: &Body, before: &OwnerStep, step: &OwnerStep) -> f32 {
    let from = |own: PlanarPoint| length(minus(body.feet(), own));
    from(before.feet).min(from(step.feet))
}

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
            aside.push(off(&body, before, step));
            above.push((body.height() - before.height).abs());
            before = step;
        }
        aside.sort_by(f32::total_cmp);
        above.sort_by(f32::total_cmp);
        let at = |sorted: &[f32], part: usize| sorted[(sorted.len() - 1) * part / 100];
        // The rest are the steps in which something holds the camera close.
        let (usual, worst) = if name == "drawn" || name == "attacks" {
            (0.7, 0.7)
        } else if name == "second-weapon" {
            // Nobody measured how far a hatchet takes them, so the camera tells it.
            (0.15, 0.25)
        } else {
            (0.15, 0.15)
        };
        // Two steps pass before a player whose way is blocked is seen to stay, and this is short.
        let (half, usual, worst) = if name == "against-a-post" {
            (0.1, 0.2, 0.2)
        } else {
            (0.03, usual, worst)
        };
        assert!(at(&aside, 50) < half, "{name}: {}", at(&aside, 50));
        assert!(at(&aside, 95) < usual, "{name}: {}", at(&aside, 95));
        assert!(at(&aside, 100) < worst, "{name}: {}", at(&aside, 100));
        // The camera height lags on a slope.
        assert!(at(&above, 95) < 0.25, "{name}: {}", at(&above, 95));
        assert!(at(&above, 100) < 0.4, "{name}: {}", at(&above, 100));
    }
}

/// The part of the steps, in percent, in which others see another animation than the owner.
fn wrong_animations(steps: &[OwnerStep], lost: Option<InputAction>) -> usize {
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
        // A client's own yaw ends at half a circle.
        yaw: sin.atan2(cos),
        pitch: 0.0,
        camera: [
            100.0 + distance * sin + RIGHT * cos,
            100.0 - distance * cos + RIGHT * sin,
            50.0 + STANDING,
        ],
        velocity: [0.0; 3],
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

/// Where a player is 28 steps after they ran for `runs` and did `key`, who tells `velocity` and a
/// camera that goes `camera` metres ahead in each of those.
fn goes_ahead(runs: u16, key: InputAction, velocity: f32, camera: impl Fn(u16) -> f32) -> f32 {
    let mut body = standing_body();
    let mut ahead = 0.0;
    let begins = 10 + runs;
    for id in 1..=begins + 28 {
        let keys: &[InputAction] = match id {
            _ if id == begins => &[InputAction::Forward, key],
            _ if id >= 10 && id < begins => &[InputAction::Forward],
            _ => &[],
        };
        let mut frame = frame(id, 0.0, DEFAULT_DISTANCE, keys);
        if id > begins {
            ahead += camera(id - begins);
        } else if id > 10 {
            ahead += RUN_STEP;
        }
        frame.camera[1] += ahead;
        frame.velocity = [velocity, velocity, velocity];
        body.observe(
            &[frame],
            u32::from(id) * STEP_MS,
            &SequenceTable::default(),
            |_| None,
        );
    }
    let feet = body.feet();
    assert!((feet.x - 100.0).abs() < 0.05, "aside: {}", feet.x);
    feet.y - 100.0
}

#[test]
fn a_forged_velocity_or_camera_takes_an_attack_no_further() {
    // The whole way of the first swing of a greatsword, and the 3 cm any camera may creep before.
    const SWING: f32 = 2.06;
    // What is left of a run gets 0.02 less in each step.
    let left: f32 = (1..14_u8)
        .map(|step| (RUN_STEP - 0.02 * f32::from(step)).max(0.0))
        .sum();
    let attack = InputAction::AttackPressed;
    for camera in [0.0, 0.3, 2.0] {
        for velocity in [-60_000.0, 0.0, 5.0, 60_000.0] {
            let standing = goes_ahead(0, attack, velocity, |_| camera);
            assert!(
                (-0.05..SWING).contains(&standing),
                "{camera} {velocity}: {standing}"
            );
            let running = goes_ahead(6, attack, velocity, |_| camera);
            let most = 6.0 * RUN_STEP + left + SWING;
            assert!(
                (-0.05..most).contains(&running),
                "{camera} {velocity}: {running}"
            );
        }
    }
}

#[test]
fn a_dodge_into_a_wall_stops_there() {
    for free in [0, 2, 4] {
        let step = |step: u16| match step {
            _ if step > free => 0.0,
            1 => 0.24,
            _ => 0.36,
        };
        let wall: f32 = (1..=free).map(step).sum();
        let gone = goes_ahead(0, InputAction::Dodge, 0.0, step);
        assert!((gone - wall).abs() < 0.1, "{gone} at a wall {wall} ahead");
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

/// Numbers that are the same in every run.
struct Random(u32);

impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    fn below(&mut self, end: u32) -> u32 {
        (self.next() >> 8) % end
    }

    /// Mostly one near `usual`, now and then any bits at all.
    fn number(&mut self, usual: f32, spread: f32) -> f32 {
        const WILD: [f32; 6] = [3e38, -3e38, f32::NAN, f32::INFINITY, 65_536.0, 0.0];
        match self.below(40) {
            0 => WILD[self.below(6) as usize],
            1 => f32::from_bits(self.next()),
            _ => usual + spread * (f32::from(self.below(2_001) as u16) / 1_000.0 - 1.0),
        }
    }
}

#[test]
fn no_frame_makes_the_body_panic_or_puts_the_player_nowhere() {
    const KEYS: [InputAction; 17] = [
        InputAction::Forward,
        InputAction::Back,
        InputAction::Left,
        InputAction::Right,
        InputAction::AttackPressed,
        InputAction::AttackPressed,
        InputAction::AttackHeld,
        InputAction::Block,
        InputAction::Dodge,
        InputAction::Jump,
        InputAction::Crouch,
        InputAction::Prone,
        InputAction::ZoomIn,
        InputAction::ZoomOut,
        InputAction::FirstWeapon,
        InputAction::SecondWeapon,
        InputAction::Sheathe,
    ];
    for (seed, kinds) in [
        [WeaponKind::Greatsword, WeaponKind::Bow],
        [WeaponKind::GreatAxe, WeaponKind::Musket],
        [WeaponKind::Spear, WeaponKind::Blunderbuss],
        [WeaponKind::FireStaff, WeaponKind::Hatchet],
    ]
    .into_iter()
    .enumerate()
    {
        let mut random = Random(seed as u32 + 1);
        let mut body = standing_body();
        body.wear(kinds, [false; 2], EquipLoad::Fast);
        let (mut id, mut now_ms) = (0_u16, u32::MAX - 100_000);
        let mut keys = InputActions::NONE;
        for _ in 0..40_000 {
            now_ms = now_ms.wrapping_add(match random.below(200) {
                0 => random.next() >> 8,
                1..20 => 0,
                _ => random.below(100),
            });
            id = id.wrapping_add(match random.below(200) {
                0 => random.next() as u16,
                1..10 => 2,
                _ => 1,
            });
            if random.below(6) == 0 {
                let count = random.below(4) as usize;
                let pressed = [(); 3].map(|()| KEYS[random.below(17) as usize]);
                keys = InputActions::of(&pressed[..count]);
            }
            let frame = InputFrame {
                id,
                actions: keys,
                yaw: random.number(0.0, 3.1),
                pitch: random.number(0.0, 0.5),
                camera: [
                    random.number(100.0, 6.0),
                    random.number(100.0, 6.0),
                    random.number(52.0, 3.0),
                ],
                velocity: [(); 3].map(|()| random.number(0.0, 6.0)),
            };
            let ground = (random.below(9) > 0).then_some(50.0);
            body.observe(&[frame], now_ms, &SequenceTable::default(), |_| ground);
            let place = [body.feet().x, body.feet().y, body.height()];
            assert!(
                place.iter().all(|part| part.abs() < 1e5),
                "{kinds:?} at {place:?} after {frame:?}"
            );
        }
    }
}

/// Where a player is in each step of a swing and of a dodge, when each frame comes `late` ms
/// after its time.
fn places(mut late: impl FnMut() -> u32) -> Vec<(PlanarPoint, Motion)> {
    let mut body = standing_body();
    let mut places = Vec::new();
    for id in 1..200_u16 {
        let keys: &[InputAction] = match id {
            10 => &[InputAction::FirstWeapon],
            60 | 80 => &[InputAction::AttackPressed],
            140 => &[InputAction::Back, InputAction::Dodge],
            _ => &[],
        };
        body.observe(
            &[frame(id, 0.0, DEFAULT_DISTANCE, keys)],
            10_000 + u32::from(id) * STEP_MS + late(),
            &SequenceTable::default(),
            |_| None,
        );
        places.push((body.feet(), body.pose().motion));
    }
    places
}

#[test]
fn a_move_goes_as_far_and_as_long_however_late_its_frames_come() {
    let even = places(|| 0);
    assert!(even.iter().any(|(_, motion)| motion.is_attack()));
    for spread in [16, 20, 40, 60, 100] {
        for seed in 1..=5 {
            let mut random = Random(seed);
            let uneven = places(|| random.below(spread + 1));
            for (step, (even, uneven)) in even.iter().zip(&uneven).enumerate() {
                assert_eq!(even.1, uneven.1, "{spread} ms, seed {seed}, step {step}");
                let off = length(minus(even.0, uneven.0));
                assert!(off < 0.001, "{spread} ms, seed {seed}, step {step}: {off}");
            }
        }
    }
}

/// The client counts its steps, the server the time they can have taken.
#[test]
fn a_client_that_counts_faster_gains_no_time() {
    // Frames twice as often, and numbers that leave nine of ten out.
    for (every_ms, counts) in [(25, 1), (50, 10)] {
        let mut body = standing_body();
        let start = 10_000;
        let mut taken = 0;
        let mut last = body.at_ms();
        for step in 1..=400_u16 {
            let now_ms = start + u32::from(step) * every_ms;
            body.observe(
                &[frame(step * counts, 0.0, DEFAULT_DISTANCE, &[])],
                now_ms,
                &SequenceTable::default(),
                |_| None,
            );
            taken += u32::from(body.at_ms() != last);
            last = body.at_ms();
            assert!(last <= now_ms + 250, "{} ms ahead", last - now_ms);
        }
        let real = 400 * every_ms / STEP_MS;
        assert!(taken <= real + 6, "{taken} steps in the time of {real}");
    }
}

/// A client that pauses, or whose number of steps leaps, is soon in time again.
#[test]
fn a_pause_and_a_leap_in_the_numbers_do_not_stop_the_player() {
    for (paused_ms, leaps) in [(700, 1), (5_000, 100), (15_000, 1), (50, 20_000)] {
        let mut body = standing_body();
        let mut late = 0;
        let (mut id, mut now_ms) = (7_u16, 1_000_000_u32);
        for step in 0..100 {
            let pause = step == 40;
            id = id.wrapping_add(if pause { leaps } else { 1 });
            now_ms += if pause { paused_ms } else { 50 };
            body.observe(
                &[frame(id, 0.0, DEFAULT_DISTANCE, &[])],
                now_ms,
                &SequenceTable::default(),
                |_| None,
            );
            late = now_ms.wrapping_sub(body.at_ms()).cast_signed();
        }
        assert!((-100..=100).contains(&late), "{paused_ms} {leaps}: {late}");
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
        aside.push(off(&body, before, step));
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
        aside.push(off(&body, before, step));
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
