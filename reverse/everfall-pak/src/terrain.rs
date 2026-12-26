//! The ground of the open world: one TIFF of heights per region, written out raw.
//!
//! A region is 2048 u wide with one 16-bit height per unit, LZW with horizontal
//! differencing, first row at the north edge. The server reads the raw files. They
//! are game data and stay in `.azoth/`.

use std::fs;

use crate::error::{Error, Result};
use crate::pakread;
use crate::paths;
use crate::zip;

const USAGE: &str = r"Write the ground heights of the open world for the server.

Usage:
    everfall-pak terrain export    to .azoth/terrain/r_+XX_+YY.raw";

const PAK: &str = "CoatlicueStrm.pak";
const REGIONS: &str = "sharedassets/coatlicue/newworld_vitaeeterna/regions/";
const FILE: &str = "/region.heightmap";
/// Samples along one side of a region.
const SIDE: usize = 2048;

const WIDTH: u16 = 256;
const HEIGHT: u16 = 257;
const BITS: u16 = 258;
const COMPRESSION: u16 = 259;
const STRIP_OFFSETS: u16 = 273;
const STRIP_SIZES: u16 = 279;
const PREDICTOR: u16 = 317;

fn cut() -> Error {
    Error::invalid("heightmap: the file is cut")
}

fn u16_at(data: &[u8], at: usize) -> Result<u16> {
    let bytes = data.get(at..).and_then(|rest| rest.first_chunk());
    bytes
        .map(|bytes| u16::from_le_bytes(*bytes))
        .ok_or_else(cut)
}

fn u32_at(data: &[u8], at: usize) -> Result<usize> {
    let bytes = data.get(at..).and_then(|rest| rest.first_chunk());
    bytes
        .map(|bytes| u32::from_le_bytes(*bytes) as usize)
        .ok_or_else(cut)
}

/// The values of one TIFF field of 16-bit or 32-bit numbers.
fn field(data: &[u8], wanted: u16) -> Result<Vec<usize>> {
    let directory = u32_at(data, 4)?;
    for index in 0..usize::from(u16_at(data, directory)?) {
        let entry = directory + 2 + index * 12;
        if u16_at(data, entry)? != wanted {
            continue;
        }
        let long = u16_at(data, entry + 2)? == 4;
        let size = if long { 4 } else { 2 };
        let count = u32_at(data, entry + 4)?;
        if count > data.len() {
            return Err(cut());
        }
        let values = if count * size <= 4 {
            entry + 8
        } else {
            u32_at(data, entry + 8)?
        };
        return (0..count)
            .map(|index| {
                let at = values + index * size;
                if long {
                    u32_at(data, at)
                } else {
                    u16_at(data, at).map(usize::from)
                }
            })
            .collect();
    }
    Err(Error::invalid(format!("heightmap: no field {wanted}")))
}

/// Undo the LZW of TIFF: codes grow from 9 to 12 bits, most significant bit first.
fn unpack(packed: &[u8], size: usize) -> Result<Vec<u8>> {
    const CLEAR: usize = 256;
    const END: usize = 257;
    let mut out: Vec<u8> = Vec::with_capacity(size);
    // Where in `out` the text of each code after `END` begins, and its length.
    let mut texts: Vec<(usize, usize)> = Vec::new();
    let mut previous: Option<(usize, usize)> = None;
    let (mut bits, mut held, mut width) = (0_usize, 0, 9);
    for &byte in packed {
        bits = (bits << 8) | usize::from(byte);
        held += 8;
        if held < width {
            continue;
        }
        // Some writers give the end code the wrong width.
        if out.len() >= size {
            break;
        }
        held -= width;
        let code = bits >> held;
        bits &= (1 << held) - 1;
        if code == END {
            break;
        }
        if code == CLEAR {
            texts.clear();
            previous = None;
            width = 9;
            continue;
        }
        let start = out.len();
        if let Ok(literal) = u8::try_from(code) {
            out.push(literal);
        } else {
            // The code after the last one is the previous text and its first byte.
            let (from, length) = match texts.get(code - END - 1) {
                Some(&text) => text,
                None if code - END - 1 == texts.len() => previous
                    .map(|(from, length)| (from, length + 1))
                    .ok_or_else(cut)?,
                None => return Err(Error::invalid("heightmap: unknown LZW code")),
            };
            for index in from..from + length {
                out.push(out[index]);
            }
        }
        if let Some((from, length)) = previous {
            texts.push((from, length + 1));
        }
        previous = Some((start, out.len() - start));
        width = match END + 1 + texts.len() {
            ..511 => 9,
            511..1023 => 10,
            1023..2047 => 11,
            _ => 12,
        };
    }
    if out.len() == size {
        Ok(out)
    } else {
        Err(cut())
    }
}

/// The heights of one region, row by row from the north, little-endian.
fn heights(data: &[u8]) -> Result<Vec<u8>> {
    for (name, expected) in [
        (WIDTH, SIDE),
        (HEIGHT, SIDE),
        (BITS, 16),
        (COMPRESSION, 5),
        (PREDICTOR, 2),
    ] {
        if field(data, name)? != [expected] {
            return Err(Error::invalid(format!(
                "heightmap: field {name} is not {expected}"
            )));
        }
    }
    let offsets = field(data, STRIP_OFFSETS)?;
    let sizes = field(data, STRIP_SIZES)?;
    let whole = SIDE * SIDE * 2;
    if offsets.is_empty() || offsets.len() != sizes.len() || !whole.is_multiple_of(offsets.len()) {
        return Err(cut());
    }
    let mut out = Vec::with_capacity(whole);
    for (&offset, &size) in offsets.iter().zip(&sizes) {
        let strip = data.get(offset..offset + size).ok_or_else(cut)?;
        out.extend(unpack(strip, whole / offsets.len())?);
    }
    for row in out.as_chunks_mut::<{ SIDE * 2 }>().0 {
        let mut height = 0_u16;
        for sample in row.as_chunks_mut::<2>().0 {
            height = height.wrapping_add(u16::from_le_bytes(*sample));
            *sample = height.to_le_bytes();
        }
    }
    Ok(out)
}

fn export() -> Result<()> {
    let paths = paths::default_paths();
    let pak = paths::assets_dir(&paths).join(PAK);
    let folder = paths.state.join("terrain");
    fs::create_dir_all(&folder)?;
    let mut written = 0;
    for entry in &zip::read_central_directory(&pak)? {
        let region = entry
            .name
            .strip_prefix(REGIONS)
            .and_then(|rest| rest.strip_suffix(FILE));
        let Some(region) = region.filter(|region| !region.contains('/')) else {
            continue;
        };
        let payload = zip::read_payload(&pak, entry)?;
        let data = pakread::decode(&payload, entry.method, entry.usize, entry.crc, &entry.name)?;
        fs::write(folder.join(format!("{region}.raw")), heights(&data)?)?;
        written += 1;
    }
    println!("{written} regions in {}", folder.display());
    Ok(())
}

/// Run the `terrain` command.
pub(crate) fn run(args: &[String]) -> i32 {
    if args != ["export"] {
        eprintln!("{USAGE}");
        return 2;
    }
    match export() {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("{error}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lzw_reads_literals_repeats_and_the_code_it_is_about_to_define() {
        // Clear, 7, 258 (defined by this very code), 8, end: 9 bits each.
        let mut packed = Vec::new();
        let (mut bits, mut held) = (0_u32, 0);
        for code in [256_u32, 7, 258, 8, 257] {
            bits = (bits << 9) | code;
            held += 9;
            while held >= 8 {
                held -= 8;
                packed.push((bits >> held) as u8);
                bits &= (1 << held) - 1;
            }
        }
        packed.push((bits << (8 - held)) as u8);
        assert_eq!(unpack(&packed, 4).expect("text"), [7, 7, 7, 8]);
        assert!(unpack(&packed, 5).is_err());
    }
}
