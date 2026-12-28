//! World objects in a second file per region, loaded by 32 m tile.

use std::collections::HashSet;

use crate::cache::NavError;
use crate::format::{FormatError, RegionId, TileId};

/// Whether an object blocks walking.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Blocks {
    /// Does not block.
    No,
    /// Blocks walking.
    Yes,
    /// Not known from the data.
    Unknown,
}

/// Whether the object is always there or may spawn.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Certainty {
    /// Always present.
    Fixed,
    /// May be present.
    Possible,
}

/// One placed world object. `kind` indexes the file's name table.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldObject {
    /// Index into the kind name table.
    pub kind: u32,
    /// The game's id of the object.
    pub id: u64,
    /// World x.
    pub x: f32,
    /// World y.
    pub y: f32,
    /// World z.
    pub z: f32,
    /// Yaw in radians.
    pub yaw: f32,
    /// Whether it blocks.
    pub blocks: Blocks,
    /// Whether it is fixed or possible spawn.
    pub certainty: Certainty,
}

/// Names and objects to write to an object file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObjectFile {
    /// Names of kinds; objects index into this.
    pub kinds: Vec<String>,
    /// Objects in the region.
    pub objects: Vec<WorldObject>,
}

/// One near-query hit with its kind name.
#[derive(Clone, Debug, PartialEq)]
pub struct FoundObject {
    /// Kind name from the file.
    pub kind: String,
    /// The object.
    pub object: WorldObject,
}

/// Encode one region's object file.
pub fn encode_objects(region: RegionId, file: &ObjectFile) -> Result<Vec<u8>, FormatError> {
    let _ = (region, file);
    Ok(Vec::new())
}

pub(crate) struct ObjectCache;

impl std::fmt::Debug for ObjectCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ObjectCache")
    }
}

impl ObjectCache {
    pub(crate) fn new() -> Self {
        Self
    }

    pub(crate) fn set_limit(&mut self, _bytes: usize) {}
}

pub(crate) fn objects_near(
    _cache: &mut ObjectCache,
    _dir: &std::path::Path,
    _x: f32,
    _y: f32,
    _radius: f32,
    _kind: Option<&str>,
) -> Result<Vec<FoundObject>, NavError> {
    Ok(Vec::new())
}

#[allow(dead_code, reason = "used when object decoding lands")]
fn _used(_: HashSet<TileId>) {}
