//! Points, route search, floor lookups and straight walking.

use crate::body::Body;
use crate::cache::{NavError, NavMap};
use crate::format::{Floor, RegionId};

/// A place in the world, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    /// World x.
    pub x: f32,
    /// World y.
    pub y: f32,
    /// World z.
    pub z: f32,
}

/// How a route reaches a point.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Step {
    /// Walk.
    Walk,
    /// Jump over a low obstacle.
    Jump,
    /// Drop to a lower floor.
    Drop,
    /// Pass through a door.
    Door,
}

/// One point of a route and the step used to reach it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoutePoint {
    /// Place.
    pub point: Point,
    /// How this point is reached from the previous one.
    pub step: Step,
}

/// A complete route.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    /// Short list of waypoints; the first is the start.
    pub points: Vec<RoutePoint>,
    /// Graph cost, in metre units; lower is better.
    pub cost: f32,
    /// The floor height the route starts on.
    pub start_floor: f32,
    /// The floor height the route ends on.
    pub goal_floor: f32,
}

/// Why a route could not be found.
#[derive(Debug)]
pub enum RouteError {
    /// Start point is not on a walkable floor.
    StartNotOnFloor,
    /// Goal point is not on a walkable floor.
    GoalNotOnFloor,
    /// Region file is missing.
    NotBaked(RegionId),
    /// Corrupt file while searching.
    Format(crate::format::FormatError),
    /// Filesystem error while searching.
    Io(std::io::Error),
    /// No walkable connection between start and goal.
    NoRoute,
    /// Search expansion limit reached.
    LimitReached,
}

impl std::fmt::Display for RouteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::StartNotOnFloor => f.write_str("route: start is not on a floor"),
            Self::GoalNotOnFloor => f.write_str("route: goal is not on a floor"),
            Self::NotBaked(region) => write!(f, "route: region r_{:+03}_{:+03} is not baked", region.x, region.y),
            Self::Format(error) => write!(f, "{error}"),
            Self::Io(error) => write!(f, "navigation: {error}"),
            Self::NoRoute => f.write_str("route: no route"),
            Self::LimitReached => f.write_str("route: search limit reached"),
        }
    }
}

impl std::error::Error for RouteError {}

impl From<NavError> for RouteError {
    fn from(error: NavError) -> Self {
        match error {
            NavError::Io(error) => Self::Io(error),
            NavError::Format(error) => Self::Format(error),
            NavError::NotBaked(region) => Self::NotBaked(region),
        }
    }
}

/// Limits for a route search.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SearchOptions {
    /// Maximum A* expansions before returning LimitReached.
    pub max_expansions: usize,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self { max_expansions: 500_000 }
    }
}

impl NavMap {
    pub(crate) fn floor_below_inner(&mut self, _x: f32, _y: f32, _z: f32) -> Result<Option<Floor>, NavError> {
        Ok(None)
    }

    pub(crate) fn nearest_walkable_inner(&mut self, _point: Point, _max_distance: f32) -> Result<Option<Point>, NavError> {
        Ok(None)
    }

    pub(crate) fn straight_walk_inner(&mut self, _from: Point, _to: Point) -> Result<bool, NavError> {
        Ok(false)
    }

    pub(crate) fn route_inner(&mut self, _from: Point, _to: Point, _options: SearchOptions) -> Result<Route, RouteError> {
        Err(RouteError::NoRoute)
    }
}

#[allow(dead_code, reason = "used when search lands")]
fn _body(_: &Body) {}
