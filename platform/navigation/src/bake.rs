//! Triangles to floors: terrain height source plus solid and door triangles.

use crate::body::Body;
use crate::format::{FormatError, Tile, TileId};

/// What a triangle represents while baking.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// Ground that is walkable.
    Terrain,
    /// Structure geometry: floors, walls, ceilings, props.
    Solid,
    /// A door: passable by default, flags the floor it crosses.
    Door,
}

/// One triangle in world coordinates, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Triangle {
    /// First vertex.
    pub a: [f32; 3],
    /// Second vertex.
    pub b: [f32; 3],
    /// Third vertex.
    pub c: [f32; 3],
    /// What the triangle is.
    pub kind: Kind,
}

/// Bake one 32 m tile from triangles and an optional terrain height source.
pub fn bake_tile(
    id: TileId,
    triangles: &[Triangle],
    terrain: Option<&dyn Fn(f32, f32) -> Option<f32>>,
    body: &Body,
) -> Result<Tile, FormatError> {
    let _ = (triangles, terrain, body);
    Tile::from_floors(id, &vec![Vec::new(); crate::format::TILE_CELL_COUNT])
}
