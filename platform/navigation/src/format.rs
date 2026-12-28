//! Versioned binary format per 2048 m region, with a 32 m tile index.
//!
//! A region file is a header, a fixed-size index of tiles, and compressed tile
//! payloads. A tile is a 128 x 128 grid of 0.25 m cells; each cell holds zero or
//! more floors with a quantized height and flags. Heights are stored in 1/64 m
//! ticks and delta coded; flags and cell states are stored as palettes, with
//! adaptive run-length or raw streams for each section.

use std::fmt;

/// Side of a tile in metres.
pub const TILE_SIZE: f32 = 32.0;
/// Side of a cell in metres.
pub const CELL_SIZE: f32 = 0.25;
/// Cells along one side of a tile.
pub const TILE_CELLS: usize = 128;
/// Cells in one tile.
pub const TILE_CELL_COUNT: usize = TILE_CELLS * TILE_CELLS;
/// Side of a region in metres.
pub const REGION_SIZE: f32 = 2048.0;
/// Tiles along one side of a region.
pub const TILES_PER_REGION: i32 = 64;
/// Height ticks per metre in the file and in baked tiles.
pub const HEIGHT_SCALE: f32 = 64.0;
/// Upper bound for floors in one cell, in bake and in the reader.
pub const MAX_FLOORS_PER_CELL: usize = 32;

const MAGIC: [u8; 4] = *b"EVNV";
const VERSION: u16 = 1;
const ENTRY_LEN: usize = 14;
const HEADER_LEN: usize = 4 + 2 + 4 + 4 + 4;

/// Format version of the region files this crate writes.
pub const FORMAT_VERSION: u16 = VERSION;

/// A group of 64 x 64 tiles, covering 2048 m.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct RegionId {
    /// Region x index, west to east.
    pub x: i32,
    /// Region y index, south to north.
    pub y: i32,
}

/// A 32 m tile, named in world tile coordinates.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct TileId {
    /// Tile x index, west to east.
    pub x: i32,
    /// Tile y index, south to north.
    pub y: i32,
}

impl RegionId {
    /// Region that owns a tile.
    pub const fn of_tile(tile: TileId) -> Self {
        Self {
            x: tile.x.div_euclid(TILES_PER_REGION),
            y: tile.y.div_euclid(TILES_PER_REGION),
        }
    }

    /// Region that owns a world point.
    pub fn of_point(x: f32, y: f32) -> Self {
        let side = REGION_SIZE;
        Self {
            x: (x / side).floor() as i32,
            y: (y / side).floor() as i32,
        }
    }

    /// File name of this region's collision file.
    pub fn file_name(self) -> String {
        format!("r_{:+03}_{:+03}.nav", self.x, self.y)
    }
}

impl TileId {
    /// Tile containing a world point.
    pub fn of_point(x: f32, y: f32) -> Self {
        Self {
            x: (x / TILE_SIZE).floor() as i32,
            y: (y / TILE_SIZE).floor() as i32,
        }
    }

    /// Region that owns this tile.
    pub const fn region(self) -> RegionId {
        RegionId::of_tile(self)
    }

    /// Position inside its region, 0..64 on each side.
    pub const fn local(self) -> (u8, u8) {
        (
            self.x.rem_euclid(TILES_PER_REGION) as u8,
            self.y.rem_euclid(TILES_PER_REGION) as u8,
        )
    }

    /// World position of the tile's south-west corner.
    pub fn origin(self) -> (f32, f32) {
        (self.x as f32 * TILE_SIZE, self.y as f32 * TILE_SIZE)
    }
}

/// Floor flags stored with each floor.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FloorFlags(u8);

impl FloorFlags {
    /// The floor can be stood on; clear of walls for the body radius.
    pub const WALKABLE: Self = Self(1);
    /// A door triangle crosses this floor; passable but callers may close it.
    pub const DOOR: Self = Self(2);
    /// The floor came from terrain (height source or terrain triangles).
    pub const TERRAIN: Self = Self(4);
    /// A wall is within one cell (used to prefer walking away from walls).
    pub const CLOSE1: Self = Self(8);
    /// A wall is within two cells.
    pub const CLOSE2: Self = Self(16);

    /// Raw bits.
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// Build from raw bits.
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits)
    }

    /// Whether all bits of `other` are set.
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Whether the floor is walkable.
    pub const fn is_walkable(self) -> bool {
        self.contains(Self::WALKABLE)
    }

    /// Whether a door crosses the floor.
    pub const fn is_door(self) -> bool {
        self.contains(Self::DOOR)
    }
}

/// One floor level in a cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Floor {
    /// Height above z = 0, in metres, quantized to 1/64 m.
    pub height: f32,
    /// Walkability, door and wall-distance flags.
    pub flags: FloorFlags,
}

impl Floor {
    /// Height in 1/64 m ticks.
    pub fn ticks(self) -> i32 {
        height_ticks(self.height)
    }
}

/// Convert metres to height ticks, rounding to nearest.
pub fn height_ticks(height: f32) -> i32 {
    (height * HEIGHT_SCALE).round() as i32
}

/// Convert height ticks to metres.
pub fn height_from_ticks(ticks: i32) -> f32 {
    ticks as f32 / HEIGHT_SCALE
}

/// One 32 m tile: a dense cell index into a list of floors.
#[derive(Clone, Debug)]
pub struct Tile {
    id: TileId,
    starts: Vec<u32>,
    floors: Vec<Floor>,
}

impl Tile {
    pub(crate) fn from_floors(id: TileId, cells: &[Vec<(i32, u8)>]) -> Result<Self, FormatError> {
        if cells.len() != TILE_CELL_COUNT {
            return Err(FormatError::Data);
        }
        let mut starts = Vec::with_capacity(TILE_CELL_COUNT + 1);
        let mut floors = Vec::new();
        for cell in cells {
            if cell.len() > MAX_FLOORS_PER_CELL {
                return Err(FormatError::Data);
            }
            starts.push(floors.len() as u32);
            for &(ticks, flags) in cell {
                floors.push(Floor {
                    height: height_from_ticks(ticks),
                    flags: FloorFlags::from_bits(flags),
                });
            }
        }
        starts.push(floors.len() as u32);
        Ok(Self { id, starts, floors })
    }

    /// The tile's world id.
    pub const fn id(&self) -> TileId {
        self.id
    }

    /// Floors in one cell, sorted by height. Out-of-range cells are empty.
    pub fn cell_floors(&self, cx: usize, cy: usize) -> &[Floor] {
        if cx >= TILE_CELLS || cy >= TILE_CELLS {
            return &[];
        }
        let cell = cy * TILE_CELLS + cx;
        let start = self.starts[cell] as usize;
        let end = self.starts[cell + 1] as usize;
        &self.floors[start..end]
    }

    /// Approximate heap bytes held by this tile.
    pub fn memory_bytes(&self) -> usize {
        size_of::<Self>() + self.starts.capacity() * size_of::<u32>() + self.floors.capacity() * size_of::<Floor>()
    }

    fn encode_payload(&self) -> Result<Vec<u8>, FormatError> {
        let mut out = Vec::new();
        let mut palette: Vec<u8> = Vec::new();
        for floor in &self.floors {
            let bits = floor.flags.bits();
            if !palette.contains(&bits) {
                palette.push(bits);
            }
        }
        palette.sort_unstable();
        if palette.len() > 255 {
            return Err(FormatError::Data);
        }
        let palette_index = |bits: u8| palette.binary_search(&bits).map(|index| index as u8).map_err(|_| FormatError::Data);

        let multi = self.starts.windows(2).any(|pair| pair[1] - pair[0] > 1);
        out.push(u8::from(multi));
        put_varint(&mut out, palette.len() as u64);
        out.extend_from_slice(&palette);

        if !multi {
            let mut states = Vec::with_capacity(TILE_CELL_COUNT);
            let mut heights = Vec::new();
            let mut deltas = Vec::new();
            let mut present = vec![false; TILE_CELL_COUNT];
            for cy in 0..TILE_CELLS {
                for cx in 0..TILE_CELLS {
                    let cell = cy * TILE_CELLS + cx;
                    let floors = self.cell_floors(cx, cy);
                    if let Some(floor) = floors.first() {
                        present[cell] = true;
                        states.push(palette_index(floor.flags.bits())? + 1);
                        let ticks = height_ticks(floor.height);
                        heights.push(ticks);
                        let left = if cx > 0 && present[cell - 1] {
                            height_ticks(self.cell_floors(cx - 1, cy)[0].height)
                        } else if cy > 0 && present[cell - TILE_CELLS] {
                            height_ticks(self.cell_floors(cx, cy - 1)[0].height)
                        } else {
                            0
                        };
                        deltas.push(ticks - left);
                    } else {
                        states.push(0);
                    }
                }
            }
            put_blob(&mut out, &states);
            if deltas.len() != heights.len() {
                return Err(FormatError::Data);
            }
            put_ints(&mut out, &deltas);
        } else {
            let mut counts = Vec::with_capacity(TILE_CELL_COUNT);
            let mut flags = Vec::new();
            let mut deltas = Vec::new();
            for cy in 0..TILE_CELLS {
                for cx in 0..TILE_CELLS {
                    let floors = self.cell_floors(cx, cy);
                    counts.push(floors.len() as u8);
                    let base = if cx > 0 && !self.cell_floors(cx - 1, cy).is_empty() {
                        height_ticks(self.cell_floors(cx - 1, cy)[0].height)
                    } else if cy > 0 && !self.cell_floors(cx, cy - 1).is_empty() {
                        height_ticks(self.cell_floors(cx, cy - 1)[0].height)
                    } else {
                        0
                    };
                    let mut previous = base;
                    for floor in floors {
                        flags.push(palette_index(floor.flags.bits())?);
                        let ticks = height_ticks(floor.height);
                        deltas.push(ticks - previous);
                        previous = ticks;
                    }
                }
            }
            put_blob(&mut out, &counts);
            put_blob(&mut out, &flags);
            put_ints(&mut out, &deltas);
        }
        Ok(out)
    }

    fn decode_payload(id: TileId, bytes: &[u8]) -> Result<Self, FormatError> {
        let mut cur = Cursor::new(bytes);
        let mode = cur.byte()?;
        let palette_len = cur.varint()?;
        if palette_len > 255 {
            return Err(FormatError::Data);
        }
        let palette = cur.take(palette_len as usize)?;
        let palette = palette.to_vec();
        let mut raw_floors: Vec<(usize, i32, u8)> = Vec::new();

        if mode == 0 {
            let states = get_blob(&mut cur, TILE_CELL_COUNT)?;
            let mut cells: Vec<Vec<(i32, u8)>> = Vec::with_capacity(TILE_CELL_COUNT);
            let mut present = vec![false; TILE_CELL_COUNT];
            let mut cells_floors: Vec<(i32, u8)> = vec![(0, 0); TILE_CELL_COUNT];
            let mut states_iter = states.iter();
            // Heights are decoded in a second pass after the state stream.
            let present_count = states.iter().filter(|&&state| state != 0).count();
            let mut deltas = get_ints(&mut cur, present_count)?;
            let mut delta_iter = deltas.drain(..);
            for cy in 0..TILE_CELLS {
                for cx in 0..TILE_CELLS {
                    let cell = cy * TILE_CELLS + cx;
                    let state = *states_iter.next().ok_or(FormatError::Data)?;
                    if state == 0 {
                        cells.push(Vec::new());
                        continue;
                    }
                    let index = (state - 1) as usize;
                    let flags = *palette.get(index).ok_or(FormatError::Data)?;
                    let delta = delta_iter.next().ok_or(FormatError::Data)?;
                    let left = if cx > 0 && present[cell - 1] {
                        cells_floors[cell - 1].0
                    } else if cy > 0 && present[cell - TILE_CELLS] {
                        cells_floors[cell - TILE_CELLS].0
                    } else {
                        0
                    };
                    let ticks = left.checked_add(delta).ok_or(FormatError::Data)?;
                    let floor = (ticks, flags);
                    cells_floors[cell] = floor;
                    present[cell] = true;
                    cells.push(vec![floor]);
                }
            }
            if delta_iter.next().is_some() {
                return Err(FormatError::Data);
            }
            let mut starts = Vec::with_capacity(TILE_CELL_COUNT + 1);
            let mut floors = Vec::new();
            for cell in &cells {
                starts.push(floors.len() as u32);
                for &(ticks, flags) in cell {
                    floors.push(Floor {
                        height: height_from_ticks(ticks),
                        flags: FloorFlags::from_bits(flags),
                    });
                }
            }
            starts.push(floors.len() as u32);
            Ok(Self { id, starts, floors })
        } else if mode == 1 {
            let counts = get_blob(&mut cur, TILE_CELL_COUNT)?;
            let mut total: usize = 0;
            for &count in &counts {
                let count = usize::from(count);
                if count > MAX_FLOORS_PER_CELL {
                    return Err(FormatError::Data);
                }
                total = total.checked_add(count).ok_or(FormatError::Data)?;
            }
            let flags = get_blob(&mut cur, total)?;
            for &index in &flags {
                if usize::from(index) >= palette.len() {
                    return Err(FormatError::Data);
                }
            }
            let deltas = get_ints(&mut cur, total)?;
            let mut starts = Vec::with_capacity(TILE_CELL_COUNT + 1);
            let mut floors = Vec::with_capacity(total);
            let mut first_ticks: Vec<Option<i32>> = vec![None; TILE_CELL_COUNT];
            let mut delta_iter = deltas.into_iter();
            let mut flag_iter = flags.iter();
            for cy in 0..TILE_CELLS {
                for cx in 0..TILE_CELLS {
                    let cell = cy * TILE_CELLS + cx;
                    starts.push(floors.len() as u32);
                    let count = usize::from(counts[cell]);
                    let base = if cx > 0 && first_ticks[cell - 1].is_some() {
                        first_ticks[cell - 1].unwrap_or(0)
                    } else if cy > 0 && first_ticks[cell - TILE_CELLS].is_some() {
                        first_ticks[cell - TILE_CELLS].unwrap_or(0)
                    } else {
                        0
                    };
                    let mut previous = base;
                    for _ in 0..count {
                        let delta = delta_iter.next().ok_or(FormatError::Data)?;
                        let ticks = previous.checked_add(delta).ok_or(FormatError::Data)?;
                        previous = ticks;
                        if first_ticks[cell].is_none() {
                            first_ticks[cell] = Some(ticks);
                        }
                        let index = usize::from(*flag_iter.next().ok_or(FormatError::Data)?);
                        floors.push(Floor {
                            height: height_from_ticks(ticks),
                            flags: FloorFlags::from_bits(palette[index]),
                        });
                    }
                }
            }
            starts.push(floors.len() as u32);
            if delta_iter.next().is_some() || flag_iter.next().is_some() {
                return Err(FormatError::Data);
            }
            raw_floors.clear();
            Ok(Self { id, starts, floors })
        } else {
            Err(FormatError::Data)
        }
    }
}

/// Format error from a region or tile.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FormatError {
    /// Not an Everfall navigation file.
    Header,
    /// Unknown format version.
    Version,
    /// Region or index is wrong.
    Index,
    /// File ended early.
    Truncated,
    /// Tile checksum failed.
    Checksum,
    /// Tile payload did not decode.
    Data,
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Header => "navigation: bad header",
            Self::Version => "navigation: unsupported version",
            Self::Index => "navigation: bad tile index",
            Self::Truncated => "navigation: file is truncated",
            Self::Checksum => "navigation: tile checksum mismatch",
            Self::Data => "navigation: bad tile data",
        })
    }
}

impl std::error::Error for FormatError {}

/// Encode one region file from its tiles. Tiles must all belong to `region`.
pub fn encode_region(region: RegionId, tiles: &[Tile]) -> Result<Vec<u8>, FormatError> {
    let mut sorted: Vec<&Tile> = tiles.iter().collect();
    sorted.sort_by_key(|tile| tile.id.local());
    let mut previous: Option<(u8, u8)> = None;
    let mut payloads: Vec<((u8, u8), Vec<u8>, u32)> = Vec::with_capacity(sorted.len());
    for tile in sorted {
        if tile.id.region() != region {
            return Err(FormatError::Index);
        }
        let local = tile.id.local();
        if previous == Some(local) {
            return Err(FormatError::Index);
        }
        previous = Some(local);
        let payload = tile.encode_payload()?;
        let crc = crc32(&payload);
        payloads.push((local, payload, crc));
    }
    let mut out = Vec::with_capacity(HEADER_LEN + payloads.len() * ENTRY_LEN);
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&region.x.to_le_bytes());
    out.extend_from_slice(&region.y.to_le_bytes());
    out.extend_from_slice(&(payloads.len() as u32).to_le_bytes());
    let data_start = HEADER_LEN + payloads.len() * ENTRY_LEN;
    let mut offset = data_start;
    for ((lx, ly), payload, crc) in &payloads {
        out.push(*lx);
        out.push(*ly);
        out.extend_from_slice(&(offset as u32).to_le_bytes());
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        offset = offset.checked_add(payload.len()).ok_or(FormatError::Index)?;
    }
    for (_, payload, _) in &payloads {
        out.extend_from_slice(payload);
    }
    Ok(out)
}

/// Read-only view of one encoded region file, with a lazy tile index.
#[derive(Clone, Debug)]
pub struct RegionReader {
    region: RegionId,
    bytes: Vec<u8>,
    tiles: Vec<Option<(usize, usize, u32)>>,
}

impl RegionReader {
    /// Validate the header and index of a region file.
    pub fn open(region: RegionId, bytes: Vec<u8>) -> Result<Self, FormatError> {
        let mut cur = Cursor::new(&bytes);
        if cur.take(4)? != MAGIC {
            return Err(FormatError::Header);
        }
        let version = cur.u16()?;
        if version != VERSION {
            return Err(FormatError::Version);
        }
        let x = cur.i32()?;
        let y = cur.i32()?;
        if (x, y) != (region.x, region.y) {
            return Err(FormatError::Index);
        }
        let count = cur.u32()? as usize;
        if count > (TILES_PER_REGION as usize) * (TILES_PER_REGION as usize) {
            return Err(FormatError::Index);
        }
        let table_len = count.checked_mul(ENTRY_LEN).ok_or(FormatError::Index)?;
        let data_start = HEADER_LEN.checked_add(table_len).ok_or(FormatError::Index)?;
        if data_start > bytes.len() {
            return Err(FormatError::Truncated);
        }
        let mut tiles: Vec<Option<(usize, usize, u32)>> = vec![None; (TILES_PER_REGION as usize) * (TILES_PER_REGION as usize)];
        for _ in 0..count {
            let lx = cur.byte()?;
            let ly = cur.byte()?;
            let offset = cur.u32()? as usize;
            let len = cur.u32()? as usize;
            let crc = cur.u32()?;
            if i32::from(lx) >= TILES_PER_REGION || i32::from(ly) >= TILES_PER_REGION {
                return Err(FormatError::Index);
            }
            let slot = usize::from(ly) * (TILES_PER_REGION as usize) + usize::from(lx);
            if tiles[slot].is_some() || offset < data_start {
                return Err(FormatError::Index);
            }
            let end = offset.checked_add(len).ok_or(FormatError::Index)?;
            if end > bytes.len() || len == 0 {
                return Err(FormatError::Truncated);
            }
            tiles[slot] = Some((offset, len, crc));
        }
        Ok(Self { region, bytes, tiles })
    }

    /// The region this file belongs to.
    pub const fn region(&self) -> RegionId {
        self.region
    }

    /// Raw file byte length.
    pub fn byte_len(&self) -> usize {
        self.bytes.len()
    }

    /// Tiles baked in this file.
    pub fn tile_ids(&self) -> Vec<TileId> {
        let mut ids = Vec::new();
        for ly in 0..TILES_PER_REGION {
            for lx in 0..TILES_PER_REGION {
                let slot = ly as usize * TILES_PER_REGION as usize + lx as usize;
                if self.tiles[slot].is_some() {
                    ids.push(TileId {
                        x: self.region.x * TILES_PER_REGION + lx,
                        y: self.region.y * TILES_PER_REGION + ly,
                    });
                }
            }
        }
        ids
    }

    /// Whether a tile is in the file's index.
    pub fn contains(&self, id: TileId) -> bool {
        if id.region() != self.region {
            return false;
        }
        let (lx, ly) = id.local();
        self.tiles[ly as usize * TILES_PER_REGION as usize + lx as usize].is_some()
    }

    /// Check the checksum and decode one tile.
    pub fn load_tile(&self, id: TileId) -> Result<Tile, FormatError> {
        if id.region() != self.region {
            return Err(FormatError::Index);
        }
        let (lx, ly) = id.local();
        let (offset, len, crc) = self.tiles[ly as usize * TILES_PER_REGION as usize + lx as usize].ok_or(FormatError::Index)?;
        let payload = self.bytes.get(offset..offset + len).ok_or(FormatError::Truncated)?;
        if crc32(payload) != crc {
            return Err(FormatError::Checksum);
        }
        Tile::decode_payload(id, payload)
    }
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffff_u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

fn zigzag(value: i32) -> u64 {
    ((value << 1) ^ (value >> 31)) as u32 as u64
}

fn unzigzag(value: u64) -> Result<i32, FormatError> {
    let value = u32::try_from(value).map_err(|_| FormatError::Data)?;
    Ok(((value >> 1) as i32) ^ -((value & 1) as i32))
}

fn put_varint(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push((value as u8) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn put_blob(out: &mut Vec<u8>, data: &[u8]) {
    let mut raw = Vec::with_capacity(data.len() + 4);
    put_varint(&mut raw, data.len() as u64);
    raw.extend_from_slice(data);

    let mut runs: Vec<(u8, u64)> = Vec::new();
    for &value in data {
        if let Some(last) = runs.last_mut()
            && last.0 == value
        {
            last.1 += 1;
            continue;
        }
        runs.push((value, 1));
    }
    let mut rle = Vec::new();
    rle.push(1);
    put_varint(&mut rle, runs.len() as u64);
    for (value, count) in &runs {
        rle.push(*value);
        put_varint(&mut rle, *count);
    }
    let mut encoded = Vec::new();
    if rle.len() < raw.len() + 1 {
        encoded.extend_from_slice(&rle);
    } else {
        encoded.push(0);
        encoded.extend_from_slice(&raw);
    }
    out.extend_from_slice(&encoded);
}

fn get_blob(cur: &mut Cursor<'_>, expected: usize) -> Result<Vec<u8>, FormatError> {
    let mode = cur.byte()?;
    if mode == 0 {
        let len = cur.varint()? as usize;
        if len != expected {
            return Err(FormatError::Data);
        }
        Ok(cur.take(len)?.to_vec())
    } else if mode == 1 {
        let runs = cur.varint()? as usize;
        if runs > expected {
            return Err(FormatError::Data);
        }
        let mut out = Vec::with_capacity(expected);
        for _ in 0..runs {
            let value = cur.byte()?;
            let count = cur.varint()? as usize;
            let remaining = expected.checked_sub(out.len()).ok_or(FormatError::Data)?;
            if count > remaining {
                return Err(FormatError::Data);
            }
            out.extend(std::iter::repeat_n(value, count));
        }
        if out.len() != expected {
            return Err(FormatError::Data);
        }
        Ok(out)
    } else {
        Err(FormatError::Data)
    }
}

fn put_ints(out: &mut Vec<u8>, values: &[i32]) {
    let mut raw = Vec::new();
    for &value in values {
        put_varint(&mut raw, zigzag(value));
    }
    let mut runs: Vec<(i32, u64)> = Vec::new();
    for &value in values {
        if let Some(last) = runs.last_mut()
            && last.0 == value
        {
            last.1 += 1;
            continue;
        }
        runs.push((value, 1));
    }
    let mut rle = Vec::new();
    rle.push(1);
    put_varint(&mut rle, runs.len() as u64);
    for (value, count) in &runs {
        put_varint(&mut rle, zigzag(*value));
        put_varint(&mut rle, *count);
    }
    if rle.len() < raw.len() + 1 {
        out.extend_from_slice(&rle);
    } else {
        out.push(0);
        out.extend_from_slice(&raw);
    }
}

fn get_ints(cur: &mut Cursor<'_>, expected: usize) -> Result<Vec<i32>, FormatError> {
    let mode = cur.byte()?;
    let mut out = Vec::with_capacity(expected);
    if mode == 0 {
        for _ in 0..expected {
            out.push(unzigzag(cur.varint()?)?);
        }
    } else if mode == 1 {
        let runs = cur.varint()? as usize;
        if runs > expected {
            return Err(FormatError::Data);
        }
        for _ in 0..runs {
            let value = unzigzag(cur.varint()?)?;
            let count = cur.varint()? as usize;
            let remaining = expected.checked_sub(out.len()).ok_or(FormatError::Data)?;
            if count > remaining {
                return Err(FormatError::Data);
            }
            out.extend(std::iter::repeat_n(value, count));
        }
        if out.len() != expected {
            return Err(FormatError::Data);
        }
    } else {
        return Err(FormatError::Data);
    }
    Ok(out)
}

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], FormatError> {
        let end = self.at.checked_add(len).ok_or(FormatError::Truncated)?;
        let slice = self.bytes.get(self.at..end).ok_or(FormatError::Truncated)?;
        self.at = end;
        Ok(slice)
    }

    fn byte(&mut self) -> Result<u8, FormatError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, FormatError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().map_err(|_| FormatError::Truncated)?))
    }

    fn u32(&mut self) -> Result<u32, FormatError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().map_err(|_| FormatError::Truncated)?))
    }

    fn i32(&mut self) -> Result<i32, FormatError> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().map_err(|_| FormatError::Truncated)?))
    }

    fn varint(&mut self) -> Result<u64, FormatError> {
        let mut value = 0_u64;
        for shift in (0..64).step_by(7) {
            let byte = self.byte()?;
            let part = u64::from(byte & 0x7f);
            if shift == 63 && part > 1 {
                return Err(FormatError::Data);
            }
            value |= part << shift;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(FormatError::Data)
    }
}
