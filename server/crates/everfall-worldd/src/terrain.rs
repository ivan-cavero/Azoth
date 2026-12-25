//! The height of the ground, from the files `everfall-pak terrain export` writes.

use std::collections::HashMap;
use std::path::PathBuf;
use std::{env, fs};

use everfall_world::PlanarPoint;

const FOLDER_ENV: &str = "EVERFALL_TERRAIN_DIR";
const DEFAULT_FOLDER: &str = ".azoth/terrain";
/// Units, and height samples, along one side of a region.
const SIDE: u16 = 2048;
/// Height of one step of a sample.
const STEP: f32 = 1.0 / 32.0;
/// How far north of the place its sample is taken. Measured: with it the ground is 2 cm from the
/// feet of a player on bare ground, in the median of 390 places.
const ROW_SHIFT: f32 = -0.25;

/// The ground of the open world. A region is read when a player first stands in it.
#[derive(Debug, Default)]
pub(crate) struct Terrain {
    folder: PathBuf,
    /// The samples of each region from its north-west corner; `None` has no file.
    regions: HashMap<(i32, i32), Option<Vec<u8>>>,
}

impl Terrain {
    pub(crate) fn from_env() -> Self {
        Self {
            folder: env::var_os(FOLDER_ENV).map_or_else(|| DEFAULT_FOLDER.into(), PathBuf::from),
            regions: HashMap::new(),
        }
    }

    /// Whether there is any ground to read.
    pub(crate) fn is_present(&self) -> bool {
        self.folder.is_dir()
    }

    /// The height of the ground at a place, or `None` where it is not known.
    pub(crate) fn height(&mut self, place: PlanarPoint) -> Option<f32> {
        let (west, north) = (place.x, place.y + ROW_SHIFT);
        let (column, row) = (west.floor(), north.floor());
        let (east_part, north_part) = (west - column, north - row);
        let (column, row) = (column as i32, row as i32);
        let south = self.sample(column, row)? * (1.0 - east_part)
            + self.sample(column + 1, row)? * east_part;
        let north = self.sample(column, row + 1)? * (1.0 - east_part)
            + self.sample(column + 1, row + 1)? * east_part;
        Some((south * (1.0 - north_part) + north * north_part) * STEP)
    }

    fn sample(&mut self, column: i32, row: i32) -> Option<f32> {
        let side = i32::from(SIDE);
        let region = (column.div_euclid(side), row.div_euclid(side));
        let samples = self
            .regions
            .entry(region)
            .or_insert_with(|| {
                let file = format!("r_{:+03}_{:+03}.raw", region.0, region.1);
                let samples = fs::read(self.folder.join(file)).ok()?;
                (samples.len() == usize::from(SIDE) * usize::from(SIDE) * 2).then_some(samples)
            })
            .as_deref()?;
        let column = column.rem_euclid(side).unsigned_abs() as usize;
        let from_north = (side - 1 - row.rem_euclid(side)).unsigned_abs() as usize;
        let at = (from_north * usize::from(SIDE) + column) * 2;
        let bytes = samples.get(at..)?.first_chunk()?;
        Some(f32::from(u16::from_le_bytes(*bytes)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A region that rises 1 u per unit to the east and 2 u per unit to the north.
    fn slope() -> Terrain {
        let mut samples = Vec::new();
        for from_north in 0..SIDE {
            for column in 0..SIDE {
                let north = SIDE - 1 - from_north;
                let height = u32::from(column % 100) + 2 * u32::from(north % 100);
                samples.extend((height as u16 * 32).to_le_bytes());
            }
        }
        Terrain {
            folder: PathBuf::new(),
            regions: HashMap::from([((4, 1), Some(samples)), ((5, 1), None)]),
        }
    }

    #[test]
    fn heights_come_from_the_region_a_place_is_in() {
        let mut terrain = slope();
        let at = |x: f32, y: f32| PlanarPoint::new(8192.0 + x, 2048.0 + y);
        let near = |height: Option<f32>, expected: f32| {
            assert!((height.expect("ground") - expected).abs() < 0.01);
        };
        near(terrain.height(at(10.0, 20.0 - ROW_SHIFT)), 50.0);
        near(terrain.height(at(10.5, 20.5 - ROW_SHIFT)), 51.5);
        assert_eq!(terrain.height(at(2050.0, 20.0)), None);
        assert_eq!(terrain.height(PlanarPoint::new(-5.0, -5.0)), None);
    }
}
