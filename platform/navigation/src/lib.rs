//! Where a player can walk: baked tiles, a zone cache, pathfinding and world objects.
//!
//! The map is split into 32 m tiles (128 x 128 cells of 0.25 m) and region
//! files of 64 x 64 tiles (2048 m). Tiles hold floors with heights and flags.
//! Nothing here uses unsafe code or dependencies outside the standard library.

mod bake;
mod body;
mod cache;
mod format;
mod objects;
mod search;

pub use bake::{Kind, Triangle, bake_tile};
pub use body::{Body, MAX_DROP};
pub use cache::{NavError, NavMap, Obstacle, ObstacleShape};
pub use format::{
    CELL_SIZE, FORMAT_VERSION, Floor, FloorFlags, FormatError, HEIGHT_SCALE, MAX_FLOORS_PER_CELL,
    REGION_SIZE, RegionId, RegionReader, TILE_CELLS, TILE_CELL_COUNT, TILE_SIZE, TILES_PER_REGION, Tile, TileId,
    encode_region, height_from_ticks, height_ticks,
};
pub use objects::{Blocks, Certainty, FoundObject, ObjectFile, WorldObject, encode_objects};
pub use search::{Point, Route, RouteError, RoutePoint, SearchOptions, Step};
