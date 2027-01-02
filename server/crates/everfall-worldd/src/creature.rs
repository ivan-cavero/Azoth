//! The server-owned test creature: one fixed actor in the spawn zone, driven by the world tick.

use std::sync::Arc;

use everfall_world::{
    CreatureVitals, Look, Motion, PlanarPoint, Playing, Pose, RemotePlayer,
    TEST_CREATURE_ZONE_RADIUS, TestCreature,
};

use crate::terrain::Terrain;

/// Fixed actor GUID of the test creature; the same for every observer and every reset.
pub(crate) const TEST_CREATURE_ACTOR: [u8; 16] = *b"TESTCREATURE0001";
/// Fixed character UUID used by the remote-actor record; not a player character.
pub(crate) const TEST_CREATURE_CHARACTER: [u8; 16] = *b"TESTCREATURE_CH1";
/// Body slice GUID: `slices/characters/turkey.dynamicslice` in the asset catalog.
const TEST_CREATURE_SLICE: [u8; 16] = [
    0xac, 0x1b, 0xa4, 0x60, 0xb4, 0xd7, 0x53, 0xa3, 0xad, 0x65, 0x2c, 0xa0, 0xcd, 0xe8, 0x56, 0x24,
];
/// CRC32 of `turkey_11`: localized name "Turkey" and its vitals row.
const VITALS_ROW: u32 = 0x01b4_5e36;
/// CRC32 of `turkey`: the creature's vitals category.
const VITALS_CATEGORY: u32 = 0xa4a4_9b67;
/// Level shown in the creature's Vitals state.
const LEVEL: u32 = 11;
/// Turkey fragment index of `r_Death` in `turkey_anims.adb` (FragmentList order).
const DEATH_SEQUENCE: u16 = 3;
/// Turkey fragment index of `Dead`, the looping `turkey_death_idle` fragment.
const DEAD_SEQUENCE: u16 = 5;
/// How long the one-shot death fragment plays before the dead loop starts.
const DEATH_TO_DEAD_MS: u32 = 1200;
/// Ground height used when the terrain files do not cover the zone.
const FALLBACK_HEIGHT: f32 = 87.487;
/// Open ground measured in the 2026-12-31 movement kit at spawn.
const ZONE_ROUTE: [PlanarPoint; 2] = [
    PlanarPoint::new(9343.6, 2789.3),
    PlanarPoint::new(9347.5, 2789.5),
];

/// One test creature as the server sees it: simulation, identity, height and pose.
#[derive(Debug)]
pub(crate) struct TestCreatureState {
    pub(crate) creature: TestCreature,
    pub(crate) player: Arc<RemotePlayer>,
    pub(crate) height: f32,
    pub(crate) pose: Pose,
    pub(crate) at_ms: u32,
    look: Look,
    moving: bool,
    dead_since_ms: Option<u32>,
    last_position: PlanarPoint,
    last_now_ms: Option<u64>,
    last_clock_ms: u32,
}

impl TestCreatureState {
    /// Build the creature at the origin, standing still.
    pub(crate) fn new() -> Self {
        let creature = TestCreature::new(ZONE_ROUTE.to_vec());
        let look = Look {
            yaw: 0.0,
            pitch: 0.0,
        };
        let position = creature.position();
        let vitals = creature_vitals(&creature);
        Self {
            creature,
            player: Arc::new(RemotePlayer {
                character_id: TEST_CREATURE_CHARACTER,
                name: "Test Creature".to_owned(),
                outfit: None,
                slice_guid: Some(TEST_CREATURE_SLICE),
                vitals: Some(vitals),
            }),
            height: FALLBACK_HEIGHT,
            pose: standing_pose(look, 0),
            at_ms: 0,
            look,
            moving: false,
            dead_since_ms: None,
            last_position: position,
            last_now_ms: None,
            last_clock_ms: 0,
        }
    }

    /// How far an observer still sees the creature; the zone is centred on its origin.
    #[must_use]
    pub(crate) fn in_zone(&self, feet: PlanarPoint, radius: f64) -> bool {
        let center = self.creature.zone_center();
        let dx = f64::from(feet.x - center.x);
        let dy = f64::from(feet.y - center.y);
        dx.hypot(dy) <= radius.min(TEST_CREATURE_ZONE_RADIUS)
    }

    /// Put it back at the origin, standing, with the same identity and no damage.
    pub(crate) fn reset(&mut self, ground: &mut Terrain) {
        self.creature.reset();
        self.refresh_vitals();
        let position = self.creature.position();
        self.height = ground.height(position).unwrap_or(FALLBACK_HEIGHT);
        self.moving = false;
        self.dead_since_ms = None;
        self.pose = standing_pose(self.look, self.last_clock_ms);
        self.touch();
        self.last_position = position;
    }

    /// Lower health by `amount`; returns `(health, max, dead)`.
    pub(crate) fn damage(&mut self, amount: u32) -> (u32, u32, bool) {
        let before = (self.creature.health(), self.creature.is_dead());
        let dead = self.creature.damage(amount);
        if before != (self.creature.health(), dead) {
            self.refresh_vitals();
            if dead {
                self.dead_since_ms = Some(self.last_clock_ms);
                self.pose.full_body = Playing {
                    state: 30,
                    state_since_ms: self.last_clock_ms,
                    sequence: Some(DEATH_SEQUENCE),
                    sequence_since_ms: self.last_clock_ms,
                };
            }
            self.touch();
        }
        (self.creature.health(), self.creature.max_health(), dead)
    }

    /// Force one full-body pose for a live pose experiment; returns the pose was set.
    pub(crate) fn set_pose(&mut self, state: u16, sequence: Option<u16>) {
        self.pose.full_body = Playing {
            state,
            state_since_ms: self.last_clock_ms,
            sequence,
            sequence_since_ms: self.last_clock_ms,
        };
        self.touch();
    }

    fn refresh_vitals(&mut self) {
        let vitals = creature_vitals(&self.creature);
        if self.player.vitals == Some(vitals) {
            return;
        }
        let old = &*self.player;
        self.player = Arc::new(RemotePlayer {
            character_id: old.character_id,
            name: old.name.clone(),
            outfit: old.outfit.clone(),
            slice_guid: old.slice_guid,
            vitals: Some(vitals),
        });
    }

    /// Give the next remote state a fresh time even while standing still.
    fn touch(&mut self) {
        self.at_ms = if self.at_ms == self.last_clock_ms {
            self.at_ms.wrapping_add(1)
        } else {
            self.last_clock_ms
        };
    }

    /// Advance one world tick and keep height, facing and pose in step with the route.
    pub(crate) fn step(&mut self, now_ms: u64, clock_ms: u32, ground: &mut Terrain) {
        self.last_clock_ms = clock_ms;
        let dt = match self.last_now_ms {
            Some(previous) => now_ms.saturating_sub(previous).min(250) as u32,
            None => 0,
        };
        let first = self.last_now_ms.is_none();
        self.last_now_ms = Some(now_ms);
        if dt > 0 {
            self.creature.step(dt);
        }
        if self.creature.is_dead()
            && let Some(since) = self.dead_since_ms
            && clock_ms.wrapping_sub(since) >= DEATH_TO_DEAD_MS
            && self.pose.full_body.sequence != Some(DEAD_SEQUENCE)
        {
            self.pose.full_body = Playing {
                state: 30,
                state_since_ms: self.last_clock_ms,
                sequence: Some(DEAD_SEQUENCE),
                sequence_since_ms: self.last_clock_ms,
            };
            self.touch();
        }
        let position = self.creature.position();
        let moved = position != self.last_position;
        if moved {
            let dx = position.x - self.last_position.x;
            let dy = position.y - self.last_position.y;
            if dx.hypot(dy) > 1e-4 {
                self.look.yaw = (-dx).atan2(dy);
            }
            docs_height(self, position, ground);
            self.last_position = position;
        } else if first {
            docs_height(self, position, ground);
        }
        let moving = self.creature.is_moving();
        if first || moving != self.moving {
            self.pose = if moving {
                moving_pose(self.look, clock_ms)
            } else {
                standing_pose(self.look, clock_ms)
            };
            self.moving = moving;
            self.at_ms = clock_ms;
        } else if moving || moved {
            self.pose.yaw = self.look.yaw;
            self.pose.look = self.look;
            self.at_ms = clock_ms;
        }
    }
}

fn creature_vitals(creature: &TestCreature) -> CreatureVitals {
    let health = u16::try_from(creature.health()).unwrap_or(u16::MAX);
    let max_health = u16::try_from(creature.max_health()).unwrap_or(u16::MAX);
    CreatureVitals {
        health,
        max_health,
        level: LEVEL,
        vitals_row: VITALS_ROW,
        category: VITALS_CATEGORY,
        dead: creature.is_dead(),
    }
}

fn docs_height(state: &mut TestCreatureState, position: PlanarPoint, ground: &mut Terrain) {
    if let Some(height) = ground.height(position) {
        state.height = height;
    }
}

fn standing_pose(look: Look, now_ms: u32) -> Pose {
    Pose::standing(look, now_ms)
}

fn moving_pose(look: Look, now_ms: u32) -> Pose {
    let mut pose = Pose::standing(look, now_ms);
    pose.motion = Motion::Run;
    pose.full_body = Playing {
        state: 25,
        state_since_ms: now_ms,
        sequence: Some(3049),
        sequence_since_ms: now_ms,
    };
    pose
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn death_plays_r_death_then_the_dead_loop_and_reset_stands() {
        let mut state = TestCreatureState::new();
        let mut ground = Terrain::default();
        state.step(0, 100, &mut ground);
        assert_eq!(state.damage(100), (0, 100, true));
        assert_eq!(state.pose.full_body.sequence, Some(DEATH_SEQUENCE));
        assert_eq!(state.pose.full_body.state, 30);

        state.step(500, 600, &mut ground);
        assert_eq!(state.pose.full_body.sequence, Some(DEATH_SEQUENCE));
        state.step(1_400, 1_500, &mut ground);
        assert_eq!(state.pose.full_body.sequence, Some(DEAD_SEQUENCE));

        state.reset(&mut ground);
        assert!(!state.creature.is_dead());
        assert_eq!(state.creature.health(), 100);
        assert_eq!(state.pose.full_body.sequence, Some(1080));
    }
}
