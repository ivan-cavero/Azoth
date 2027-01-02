//! One server-owned test creature that stands in its zone, walks a short route and can be reset.
//!
//! It is pure state: no I/O, no wire identity and no damage rules yet. The world tick advances it
//! and the world server shows it to nearby observers as an entity.

use crate::movement::PlanarPoint;

/// How far from the zone origin an observer still sees the test creature. Measured from the
/// movement-kit open ground; the world server passes this to the usual interest check.
pub const TEST_CREATURE_ZONE_RADIUS: f64 = 20.0;
/// How long the creature stands still before its first move and after a reset.
pub const TEST_CREATURE_STAND_MS: u32 = 3_000;
/// How long it stands at each end of its route before walking back.
pub const TEST_CREATURE_STAND_AGAIN_MS: u32 = 1_500;
/// Walking speed along its route, in world units per second.
pub const TEST_CREATURE_SPEED_MPS: f32 = 1.5;
/// Maximum and starting health of the test creature.
pub(crate) const TEST_CREATURE_MAX_HEALTH: u32 = 100;

/// One repeatable server-owned test creature with a fixed route.
#[derive(Debug, Clone, PartialEq)]
pub struct TestCreature {
    route: Vec<PlanarPoint>,
    /// First route point; also the centre of the zone and the reset place.
    origin: PlanarPoint,
    position: PlanarPoint,
    /// The route point the creature last stood on.
    waypoint: usize,
    /// The route point it walks to while moving.
    target: usize,
    /// +1 walks toward the end of the route, -1 back toward its start.
    direction: i8,
    moving: bool,
    remaining_ms: u32,
    health: u32,
    dead: bool,
}

impl TestCreature {
    /// A creature standing at the first point of `route`, with no movement until the first
    /// stand time passes. An empty route keeps it at the origin forever.
    #[must_use]
    pub fn new(route: Vec<PlanarPoint>) -> Self {
        let origin = route.first().copied().unwrap_or(PlanarPoint::new(0.0, 0.0));
        Self {
            route,
            origin,
            position: origin,
            waypoint: 0,
            target: 0,
            direction: 1,
            moving: false,
            remaining_ms: TEST_CREATURE_STAND_MS,
            health: TEST_CREATURE_MAX_HEALTH,
            dead: false,
        }
    }

    /// Put the creature back at the origin behind its first stand; same identity, alive with full health.
    pub fn reset(&mut self) {
        self.position = self.origin;
        self.waypoint = 0;
        self.target = 0;
        self.direction = 1;
        self.moving = false;
        self.remaining_ms = TEST_CREATURE_STAND_MS;
        self.health = TEST_CREATURE_MAX_HEALTH;
        self.dead = false;
    }

    /// Current health, from 0 to the maximum.
    #[must_use]
    pub const fn health(&self) -> u32 {
        self.health
    }

    /// Maximum health.
    #[must_use]
    pub const fn max_health(&self) -> u32 {
        TEST_CREATURE_MAX_HEALTH
    }

    /// Whether health reached zero.
    #[must_use]
    pub const fn is_dead(&self) -> bool {
        self.dead
    }

    /// Take damage; returns true when this hit kills it. A dead creature takes no more damage.
    pub fn damage(&mut self, amount: u32) -> bool {
        if self.dead || amount == 0 {
            return self.dead;
        }
        self.health = self.health.saturating_sub(amount);
        if self.health == 0 {
            self.dead = true;
            self.moving = false;
        }
        self.dead
    }

    /// Where the creature stands now, in feet coordinates.
    #[must_use]
    pub const fn position(&self) -> PlanarPoint {
        self.position
    }

    /// Centre of the creature's zone.
    #[must_use]
    pub const fn zone_center(&self) -> PlanarPoint {
        self.origin
    }

    /// Whether it is walking right now.
    #[must_use]
    pub const fn is_moving(&self) -> bool {
        self.moving
    }

    /// Advance by one tick, in milliseconds. A dead creature stands still.
    pub fn step(&mut self, dt_ms: u32) {
        if self.dead || self.route.len() < 2 || dt_ms == 0 {
            return;
        }
        let mut left = dt_ms;
        while left > 0 {
            if !self.moving {
                if left < self.remaining_ms {
                    self.remaining_ms -= left;
                    return;
                }
                left -= self.remaining_ms;
                self.remaining_ms = 0;
                let mut next =
                    i32::try_from(self.waypoint).unwrap_or(0) + i32::from(self.direction);
                let len = i32::try_from(self.route.len()).unwrap_or(i32::MAX);
                if next < 0 || next >= len {
                    self.direction = -self.direction;
                    next = i32::try_from(self.waypoint).unwrap_or(0) + i32::from(self.direction);
                }
                if let Ok(target) = usize::try_from(next) {
                    self.target = target;
                    self.moving = true;
                } else {
                    return;
                }
                continue;
            }
            let target = self.route[self.target];
            let dx = f64::from(target.x) - f64::from(self.position.x);
            let dy = f64::from(target.y) - f64::from(self.position.y);
            let distance = dx.hypot(dy);
            let travel = f64::from(TEST_CREATURE_SPEED_MPS) * f64::from(left) / 1000.0;
            if distance <= travel || distance < 1e-4 {
                self.position = target;
                self.waypoint = self.target;
                self.moving = false;
                self.remaining_ms = TEST_CREATURE_STAND_AGAIN_MS;
                left = 0;
            } else {
                let part = (travel / distance) as f32;
                self.position = PlanarPoint::new(
                    self.position.x + (target.x - self.position.x) * part,
                    self.position.y + (target.y - self.position.y) * part,
                );
                left = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route() -> Vec<PlanarPoint> {
        vec![PlanarPoint::new(0.0, 0.0), PlanarPoint::new(3.0, 4.0)]
    }

    #[test]
    fn it_stands_then_walks_then_stands_and_returns() {
        let mut creature = TestCreature::new(route());
        assert_eq!(creature.position(), PlanarPoint::new(0.0, 0.0));
        assert!(!creature.is_moving());
        creature.step(TEST_CREATURE_STAND_MS - 1);
        assert_eq!(creature.position(), PlanarPoint::new(0.0, 0.0));
        creature.step(1);
        assert!(creature.is_moving());
        creature.step(1_000);
        let at = creature.position();
        assert!(
            (at.x - 0.9).abs() < 0.01 && (at.y - 1.2).abs() < 0.01,
            "{at:?}"
        );
        // 5 m at 1.5 m/s takes 3333 ms; after the first 1000 ms another 2400 arrives.
        creature.step(2_400);
        assert_eq!(creature.position(), PlanarPoint::new(3.0, 4.0));
        assert!(!creature.is_moving());
        creature.step(TEST_CREATURE_STAND_AGAIN_MS);
        assert!(creature.is_moving());
        creature.step(4_000);
        assert_eq!(creature.position(), PlanarPoint::new(0.0, 0.0));
    }

    #[test]
    fn reset_returns_to_origin_and_stands_again() {
        let mut creature = TestCreature::new(route());
        creature.step(6_000);
        assert_ne!(creature.position(), PlanarPoint::new(0.0, 0.0));
        creature.reset();
        assert_eq!(creature.position(), PlanarPoint::new(0.0, 0.0));
        assert!(!creature.is_moving());
        creature.step(TEST_CREATURE_STAND_MS - 1);
        assert_eq!(creature.position(), PlanarPoint::new(0.0, 0.0));
    }

    #[test]
    fn damage_lowers_health_kills_and_reset_restores() {
        let mut creature = TestCreature::new(route());
        assert_eq!(creature.health(), TEST_CREATURE_MAX_HEALTH);
        assert!(!creature.damage(20));
        assert_eq!(creature.health(), 80);
        assert!(!creature.is_dead());
        assert!(creature.damage(200));
        assert_eq!(creature.health(), 0);
        assert!(creature.is_dead());
        creature.step(10_000);
        assert_eq!(creature.position(), PlanarPoint::new(0.0, 0.0));
        creature.reset();
        assert_eq!(creature.health(), TEST_CREATURE_MAX_HEALTH);
        assert!(!creature.is_dead());
    }
}
