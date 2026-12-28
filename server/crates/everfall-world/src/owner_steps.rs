//! What a player's own client did, step by step, for the tests of [`crate::body`] and
//! [`crate::animation`]. Recorded in `run-20261224-input-timeline` and
//! `run-20261224-movement-set`.

use everfall_sim::PlanarPoint;
use everfall_wire::{InputAction, InputActions, InputFrame};

/// One 50 ms step of the player's own client.
pub(crate) struct OwnerStep {
    /// What the client sent.
    pub(crate) frame: InputFrame,
    /// Where its own body stood.
    pub(crate) feet: PlanarPoint,
    pub(crate) height: f32,
    /// Where its own body pointed.
    pub(crate) facing: f32,
    /// State and sequence of its full-body and upper-body layers.
    pub(crate) full_body: (u16, Option<u16>),
    pub(crate) upper_body: (u16, Option<u16>),
}

pub(crate) fn action(letter: char) -> InputAction {
    match letter {
        'f' => InputAction::Forward,
        'b' => InputAction::Back,
        'l' => InputAction::Left,
        'r' => InputAction::Right,
        'a' => InputAction::AttackPressed,
        'h' => InputAction::AttackHeld,
        'g' => InputAction::Block,
        'c' => InputAction::Crouch,
        'p' => InputAction::Prone,
        'w' => InputAction::Walk,
        'i' => InputAction::Inventory,
        's' => InputAction::Sheathe,
        '1' => InputAction::FirstWeapon,
        '2' => InputAction::SecondWeapon,
        'j' => InputAction::Jump,
        'd' => InputAction::Dodge,
        '+' => InputAction::ZoomIn,
        '-' => InputAction::ZoomOut,
        _ => unreachable!("unknown action {letter}"),
    }
}

fn layer(text: &str) -> (u16, Option<u16>) {
    let (state, sequence) = text.split_once('/').expect("state/sequence");
    (state.parse().expect("state"), sequence.parse().ok())
}

/// The recorded scenes, by name.
pub(crate) fn scenes() -> Vec<(String, Vec<OwnerStep>)> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../research/fixtures/input/owner-steps.txt");
    let text = std::fs::read_to_string(path).expect("owner steps");
    let mut scenes: Vec<(String, Vec<OwnerStep>)> = Vec::new();
    for line in text.lines().skip(1) {
        if let Some(name) = line.strip_prefix("# ") {
            scenes.push((name.to_owned(), Vec::new()));
            continue;
        }
        let (name, steps) = scenes.last_mut().expect("a scene name first");
        let columns: Vec<&str> = line.split(' ').collect();
        let number = |index: usize| -> f32 { columns[index].parse().expect("number") };
        let mut actions: Vec<InputAction> = columns
            .get(11)
            .map_or_default(|letters| letters.chars().map(action).collect());
        // This player carried too much, and then the game walks them backwards.
        let overloaded = ["moves", "drawn", "attacks", "second-weapon"].contains(&name.as_str());
        if overloaded && actions.contains(&InputAction::Back) {
            actions.push(InputAction::Walk);
        }
        steps.push(OwnerStep {
            frame: InputFrame {
                id: steps.len() as u16,
                actions: InputActions::of(&actions),
                yaw: number(0),
                pitch: number(1),
                camera: [number(2), number(3), number(4)],
                velocity: [0.0; 3],
            },
            feet: PlanarPoint::new(number(5), number(6)),
            height: number(7),
            facing: number(8),
            full_body: layer(columns[9]),
            upper_body: layer(columns[10]),
        });
    }
    scenes
}
