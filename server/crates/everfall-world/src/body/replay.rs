//! The keys and the camera of a recording, and where they put the player.
//!
//! A file holds scenes. Each is `# name weapon1 weapon2 drawn load`, with a `+` behind it when
//! the player goes on from the scene before, then a line per input frame: number, keys, camera
//! yaw, pitch and place, the owner's own feet, and if known what the frame tells of a velocity and
//! where the owner's body faces.

use std::fmt::Write as _;

use everfall_wire::{InputAction, InputActions};

use super::*;
use crate::animation::Weapon;
use crate::owner_steps::action;

pub(super) struct Step {
    pub(super) frame: InputFrame,
    pub(super) feet: PlanarPoint,
    pub(super) height: f32,
    pub(super) facing: Option<f32>,
}

pub(super) struct Scene {
    pub(super) name: String,
    kinds: [WeaponKind; 2],
    drawn: Option<Weapon>,
    load: EquipLoad,
    goes_on: bool,
    pub(super) steps: Vec<Step>,
}

pub(super) fn parse(text: &str) -> Vec<Scene> {
    let mut scenes: Vec<Scene> = Vec::new();
    for line in text.lines() {
        let words: Vec<&str> = line.split(' ').collect();
        if words[0] == "#" {
            let kind = |index: usize| WeaponKind::parse_name(words[index]).expect("a weapon");
            scenes.push(Scene {
                name: words[1].to_owned(),
                kinds: [kind(2), kind(3)],
                drawn: match words[4] {
                    "1" => Some(Weapon::First),
                    "2" => Some(Weapon::Second),
                    _ => None,
                },
                load: if words[5] == "fast" {
                    EquipLoad::Fast
                } else {
                    EquipLoad::Normal
                },
                goes_on: words.contains(&"+"),
                steps: Vec::new(),
            });
            continue;
        }
        let number = |index: usize| -> f32 { words[index].parse().expect("a number") };
        let keys: Vec<InputAction> = words[1]
            .chars()
            .filter(|&key| key != '.')
            .map(action)
            .collect();
        scenes.last_mut().expect("a scene first").steps.push(Step {
            frame: InputFrame {
                id: words[0].parse().expect("a number"),
                actions: InputActions::of(&keys),
                yaw: number(2),
                pitch: number(3),
                camera: [number(4), number(5), number(6)],
                velocity: if words.len() > 10 {
                    [number(10), number(11), 0.0]
                } else {
                    [0.0; 3]
                },
            },
            feet: PlanarPoint::new(number(7), number(8)),
            height: number(9),
            facing: (words.len() > 12).then(|| number(12)),
        });
    }
    scenes
}

impl Scene {
    /// A body that stands where the owner does as the scene begins.
    pub(super) fn body(&self) -> Body {
        let first = &self.steps[0];
        let look = Look {
            yaw: first.frame.yaw,
            pitch: first.frame.pitch,
        };
        let mut body = Body::new(first.feet, look, 0, self.kinds, [false; 2], self.load);
        if let Some(weapon) = self.drawn {
            body.animator.draw_at_once(weapon);
        }
        if let Some(facing) = first.facing {
            body.animator.face(facing);
        }
        body
    }

    /// Play the scene, and tell what the body did in each step.
    pub(super) fn play(
        &self,
        body: &mut Body,
        table: &SequenceTable,
        mut ground: impl FnMut(PlanarPoint, &Step) -> Option<f32>,
        mut told: impl FnMut(&Body, &Step),
    ) {
        for step in &self.steps {
            let gone = body
                .frame_id
                .map_or(1, |last| step.frame.id.wrapping_sub(last));
            let now_ms = body.at_ms() + u32::from(gone) * STEP_MS;
            body.observe(&[step.frame], now_ms, table, |place| ground(place, step));
            told(body, step);
        }
    }
}

/// The ground around the recordings: west, south, samples in a row, then the rows northwards.
struct Ground {
    west: f32,
    south: f32,
    rows: Vec<Vec<f32>>,
}

impl Ground {
    fn parse(text: &str) -> Self {
        let mut lines = text.lines().map(|line| {
            line.split(' ')
                .map(|word| word.parse().expect("a number"))
                .collect::<Vec<f32>>()
        });
        let first = lines.next().expect("a header");
        Self {
            west: first[0],
            south: first[1],
            rows: lines.collect(),
        }
    }

    /// As `Terrain::height` of the server.
    fn height(&self, place: PlanarPoint) -> Option<f32> {
        let (east, north) = (place.x - self.west, place.y - 0.25 - self.south);
        if east < 0.0 || north < 0.0 {
            return None;
        }
        let (column, row) = (east as usize, north as usize);
        let at = |row: usize| {
            let row = self.rows.get(row)?;
            let part = east.fract();
            Some(row.get(column)? * (1.0 - part) + row.get(column + 1)? * part)
        };
        Some(at(row)? * (1.0 - north.fract()) + at(row + 1)? * north.fract())
    }
}

/// A few scenes of both live runs in which others once saw the player elsewhere: a wall behind
/// them, a dodge out of an aim, one scene after the other, a swing before a rest.
#[test]
fn others_see_the_player_go_where_the_owner_does() {
    /// One step goes less far than this against the owner, and four less than this when the
    /// owner stands. A correction is slower.
    const TURNS_BACK: f32 = 0.05;
    const SLIPS: f32 = 0.3;
    /// Steps after which an owner who stands has come to rest.
    const RESTS: usize = 20;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../research/fixtures/weapons/owner-moves.txt");
    let text = std::fs::read_to_string(path).expect("the scenes");
    let mut wrong = Vec::new();
    let mut before: Option<Body> = None;
    for scene in parse(&text) {
        let mut body = before.take().filter(|_| scene.goes_on);
        let body = body.get_or_insert_with(|| scene.body());
        body.wear(scene.kinds, [false; 2], scene.load);
        let mut places: Vec<(PlanarPoint, PlanarPoint)> = Vec::new();
        let mut still = 0;
        scene.play(
            body,
            &SequenceTable::default(),
            // The ground is flat there, and as high as the owner's feet.
            |_, step| Some(step.height),
            |body, step| {
                let mut tell = |what: &str, by: f32| {
                    wrong.push(format!("{} {}: {what} {by:.2}", scene.name, step.frame.id));
                };
                places.push((body.feet(), step.feet));
                if places.len() > 4 {
                    let (seen, own) = places[places.len() - 5];
                    let (seen, own) = (minus(body.feet(), seen), minus(step.feet, own));
                    let gone = length(own);
                    if gone > 0.2 && dot(seen, own) / gone < -TURNS_BACK {
                        tell("goes back", dot(seen, own) / gone);
                    }
                    still = if gone < 0.02 { still + 1 } else { 0 };
                    if still > 0 && length(seen) > SLIPS {
                        tell("slips", length(seen));
                    }
                }
                let off = length(minus(body.feet(), step.feet));
                if still > RESTS && off > 0.5 {
                    tell("rests elsewhere", off);
                }
                let up = (body.height() - step.height).abs();
                if still > RESTS && up > 0.2 {
                    tell("rests higher or lower", up);
                }
            },
        );
        before = Some(body.clone());
    }
    assert!(
        wrong.is_empty(),
        "{} steps: {:?}",
        wrong.len(),
        &wrong[..wrong.len().min(9)]
    );
}

/// Every recording of a run, which is too large for the repository. `EVERFALL_REPLAY_BODIES`
/// is the file of scenes, `EVERFALL_REPLAY_GROUND` the ground, and `EVERFALL_REPLAY_OUT` takes
/// a line per step: number, feet, height, motion, posture and camera distance.
#[test]
#[ignore = "needs the recordings in .azoth"]
fn every_recorded_step() {
    let read = |path: Option<&str>| {
        std::fs::read_to_string(path.expect("a path when compiling")).expect("the file")
    };
    let ground = Ground::parse(&read(option_env!("EVERFALL_REPLAY_GROUND")));
    let mut out = String::new();
    let mut before: Option<Body> = None;
    for scene in parse(&read(option_env!("EVERFALL_REPLAY_BODIES"))) {
        let mut body = before.take().filter(|_| scene.goes_on);
        let body = body.get_or_insert_with(|| scene.body());
        body.wear(scene.kinds, [false; 2], scene.load);
        let _ = writeln!(out, "# {}", scene.name);
        scene.play(
            body,
            &SequenceTable::default(),
            |place, _| ground.height(place),
            |body, step| {
                let (feet, pose) = (body.feet(), body.pose());
                let _ = writeln!(
                    out,
                    "{} {:.3} {:.3} {:.3} {:?} {:?} {:.2}",
                    step.frame.id,
                    feet.x,
                    feet.y,
                    body.height(),
                    pose.motion,
                    pose.posture,
                    body.distance,
                );
            },
        );
        before = Some(body.clone());
    }
    std::fs::write(option_env!("EVERFALL_REPLAY_OUT").unwrap_or_default(), out).expect("out");
}
