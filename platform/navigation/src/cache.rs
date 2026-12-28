//! Zone files, the least-recently-used tile cache, obstacles and queries.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::format::{Floor, FormatError, RegionId, RegionReader, Tile, TileId};
use crate::objects::{FoundObject, ObjectCache};
use crate::search::{Point, Route, RouteError, SearchOptions};
use crate::Body;

/// Things that can go wrong reading map files.
#[derive(Debug)]
pub enum NavError {
    /// Filesystem error.
    Io(std::io::Error),
    /// Corrupt or unsupported file.
    Format(FormatError),
    /// The region file is missing.
    NotBaked(RegionId),
}

impl std::fmt::Display for NavError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "navigation: {error}"),
            Self::Format(error) => write!(f, "{error}"),
            Self::NotBaked(region) => write!(f, "navigation: region r_{:+03}_{:+03} is not baked", region.x, region.y),
        }
    }
}

impl std::error::Error for NavError {}

/// A runtime blocking shape, in world coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ObstacleShape {
    /// Upright cylinder between bottom and top.
    Cylinder {
        /// Centre x.
        x: f32,
        /// Centre y.
        y: f32,
        /// Radius in metres.
        radius: f32,
        /// Bottom height.
        bottom: f32,
        /// Top height.
        top: f32,
    },
    /// Box rotated about the vertical axis, between bottom and top.
    Box {
        /// Centre x.
        x: f32,
        /// Centre y.
        y: f32,
        /// Half size along its local x axis.
        half_x: f32,
        /// Half size along its local y axis.
        half_y: f32,
        /// Rotation of the local x axis, radians.
        yaw: f32,
        /// Bottom height.
        bottom: f32,
        /// Top height.
        top: f32,
    },
}

/// A runtime obstacle with its id.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obstacle {
    /// Caller's id for removal.
    pub id: u64,
    /// Blocking shape.
    pub shape: ObstacleShape,
}

/// The baked map with its tile cache and runtime obstacles.
#[derive(Debug)]
pub struct NavMap {
    dir: PathBuf,
    body: Body,
    pub(crate) tiles: TileStore,
    pub(crate) objects: ObjectCache,
    pub(crate) obstacles: Vec<Obstacle>,
}

impl NavMap {
    /// Open a map directory. Files are loaded lazily by zone.
    pub fn open(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            body: Body::default(),
            tiles: TileStore::new(),
            objects: ObjectCache::new(),
            obstacles: Vec::new(),
        }
    }

    /// Body used by baking and searches.
    pub const fn body(&self) -> &Body {
        &self.body
    }

    /// Set the body used by searches.
    pub fn set_body(&mut self, body: Body) {
        self.body = body;
    }

    /// Limit decoded tile memory per cache, in bytes.
    pub fn set_memory_limit(&mut self, bytes: usize) {
        self.tiles.cache.set_limit(bytes);
        self.objects.set_limit(bytes);
    }

    /// Add or replace a runtime obstacle by id.
    pub fn add_obstacle(&mut self, obstacle: Obstacle) {
        if let Some(existing) = self.obstacles.iter_mut().find(|item| item.id == obstacle.id) {
            *existing = obstacle;
        } else {
            self.obstacles.push(obstacle);
        }
    }

    /// Remove an obstacle by id; true if it was there.
    pub fn remove_obstacle(&mut self, id: u64) -> bool {
        let before = self.obstacles.len();
        self.obstacles.retain(|item| item.id != id);
        self.obstacles.len() != before
    }

    /// Decoded tiles in cache.
    pub fn cached_tiles(&self) -> usize {
        self.tiles.cache.len()
    }

    /// Decoded tile bytes in cache.
    pub fn cached_bytes(&self) -> usize {
        self.tiles.cache.bytes()
    }

    /// Tiles baked in a region.
    pub fn tile_ids(&mut self, region: RegionId) -> Result<Vec<TileId>, NavError> {
        Ok(self.tiles.reader(&self.dir, region)?.tile_ids())
    }

    /// One decoded tile, loading it and its region if needed.
    pub fn tile(&mut self, id: TileId) -> Result<&Tile, NavError> {
        self.tiles.get(&self.dir, id)
    }

    /// Floors under a point: the highest walkable floor at or below z within tolerance.
    pub fn floor_below(&mut self, x: f32, y: f32, z: f32) -> Result<Option<Floor>, NavError> {
        self.floor_below_inner(x, y, z)
    }

    /// Nearest walkable point within max_distance, respecting obstacles.
    pub fn nearest_walkable(&mut self, point: Point, max_distance: f32) -> Result<Option<Point>, NavError> {
        self.nearest_walkable_inner(point, max_distance)
    }

    /// Whether a straight line can be walked on the same floors, respecting obstacles.
    pub fn straight_walk(&mut self, from: Point, to: Point) -> Result<bool, NavError> {
        self.straight_walk_inner(from, to)
    }

    /// Route from one point to another with default options.
    pub fn route(&mut self, from: Point, to: Point) -> Result<Route, RouteError> {
        self.route_with(from, to, SearchOptions::default())
    }

    /// Route from one point to another.
    pub fn route_with(&mut self, from: Point, to: Point, options: SearchOptions) -> Result<Route, RouteError> {
        self.route_inner(from, to, options)
    }

    /// World objects near a point, optionally only one kind name.
    pub fn objects_near(&mut self, x: f32, y: f32, radius: f32, kind: Option<&str>) -> Result<Vec<FoundObject>, NavError> {
        crate::objects::objects_near(&mut self.objects, &self.dir, x, y, radius, kind)
    }
}

pub(crate) struct TileStore {
    regions: HashMap<RegionId, RegionReader>,
    cache: Cache<TileId, Tile>,
}

impl std::fmt::Debug for TileStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TileStore").field("regions", &self.regions.len()).field("cache", &self.cache.len()).finish()
    }
}

impl TileStore {
    fn new() -> Self {
        Self {
            regions: HashMap::new(),
            cache: Cache::new(),
        }
    }

    fn reader(&mut self, dir: &std::path::Path, region: RegionId) -> Result<&RegionReader, NavError> {
        if !self.regions.contains_key(&region) {
            let path = dir.join(region.file_name());
            let bytes = match std::fs::read(&path) {
                Ok(bytes) => bytes,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Err(NavError::NotBaked(region)),
                Err(error) => return Err(NavError::Io(error)),
            };
            let reader = RegionReader::open(region, bytes).map_err(NavError::Format)?;
            self.regions.insert(region, reader);
        }
        Ok(self.regions.get(&region).expect("region was just inserted"))
    }

    pub(crate) fn get(&mut self, dir: &std::path::Path, id: TileId) -> Result<&Tile, NavError> {
        if self.cache.get(&id).is_none() {
            let region = id.region();
            let tile = self.reader(dir, region)?.load_tile(id).map_err(NavError::Format)?;
            let bytes = tile.memory_bytes();
            self.cache.insert(id, tile, bytes);
        }
        Ok(self.cache.get(&id).expect("tile was just inserted"))
    }
}

/// Least-recently-used cache bounded by approximate heap bytes.
pub(crate) struct Cache<K, V> {
    map: HashMap<K, (V, u64, usize)>,
    tick: u64,
    bytes: usize,
    limit: usize,
}

impl<K, V> std::fmt::Debug for Cache<K, V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cache").field("len", &self.map.len()).field("bytes", &self.bytes).field("limit", &self.limit).finish()
    }
}

impl<K: Eq + std::hash::Hash + Copy, V> Cache<K, V> {
    fn new() -> Self {
        Self {
            map: HashMap::new(),
            tick: 0,
            bytes: 0,
            limit: 64 * 1024 * 1024,
        }
    }

    fn set_limit(&mut self, limit: usize) {
        self.limit = limit;
        self.evict();
    }

    fn len(&self) -> usize {
        self.map.len()
    }

    fn bytes(&self) -> usize {
        self.bytes
    }

    fn get(&mut self, key: &K) -> Option<&V> {
        self.tick = self.tick.wrapping_add(1);
        let (value, used, _) = self.map.get_mut(key)?;
        *used = self.tick;
        Some(value)
    }

    fn insert(&mut self, key: K, value: V, bytes: usize) {
        if let Some((_, _, old_bytes)) = self.map.remove(&key) {
            self.bytes = self.bytes.saturating_sub(old_bytes);
        }
        self.tick = self.tick.wrapping_add(1);
        self.map.insert(key, (value, self.tick, bytes));
        self.bytes += bytes;
        self.evict();
    }

    fn evict(&mut self) {
        while self.bytes > self.limit && !self.map.is_empty() {
            let Some(oldest) = self.map.iter().min_by_key(|(_, (_, used, _))| *used).map(|(key, _)| *key) else {
                break;
            };
            if let Some((_, _, old_bytes)) = self.map.remove(&oldest) {
                self.bytes = self.bytes.saturating_sub(old_bytes);
            }
        }
    }
}
