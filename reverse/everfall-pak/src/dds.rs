//! Decode a New World UI DDS texture to RGBA8 and PNG.
//!
//! Measured 2026-11-01 on 1,007 of 54,334 lyshineui .dds headers: BC3 (78),
//! BC1 (72), BC7 (99), R8G8B8A8 sRGB (29) and R8G8B8A8 UNORM (28). The decoder
//! handles RGBA8/BGRA8, BC1-BC5 and BC7, base mip only. BC7 partition, anchor
//! and interpolation tables were recovered from the block layout and are
//! pinned in dds_tables.rs. Extracted PNGs are private artifacts: with no
//! --out they go under .azoth/tmp/ (gitignored).

#![expect(clippy::doc_markdown, reason = "format names in module documentation")]

use std::fs;
use std::path::{Path, PathBuf};

use crate::dds_tables::{BC7_ANCHOR2, BC7_ANCHOR3, BC7_MODES, BC7_PART2, BC7_PART3_1, BC7_PART3_2};
use crate::error::{Error, Result};
use crate::paths;
use crate::png;
use crate::pyjson::{self, Json};
use crate::zip;

fn pixel_format(dxgi: u32) -> Option<&'static str> {
    match dxgi {
        28 | 29 => Some("RGBA8"),
        87 | 88 => Some("BGRA8"),
        71 | 72 => Some("BC1"),
        74 | 75 => Some("BC2"),
        77 | 78 => Some("BC3"),
        80 | 81 => Some("BC4"),
        82 | 83 => Some("BC5"),
        98 | 99 => Some("BC7"),
        _ => None,
    }
}

fn fourcc_format(fourcc: u32) -> Option<&'static str> {
    match &fourcc.to_le_bytes() {
        b"DXT1" => Some("BC1"),
        b"DXT3" => Some("BC2"),
        b"DXT5" => Some("BC3"),
        b"ATI1" | b"BC4U" => Some("BC4"),
        b"ATI2" | b"BC5U" => Some("BC5"),
        _ => None,
    }
}

fn block_size(format: &str) -> Option<usize> {
    match format {
        "BC1" | "BC4" => Some(8),
        "BC2" | "BC3" | "BC5" | "BC7" => Some(16),
        _ => None,
    }
}

fn le_u32(data: &[u8], offset: usize) -> Result<u32> {
    let bytes = data
        .get(offset..offset + 4)
        .ok_or_else(|| Error::invalid("truncated DDS header"))?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// Decode one DDS file to RGBA8.
#[derive(Debug, Clone)]
pub(crate) struct Image {
    /// Width in pixels.
    pub(crate) width: u32,
    /// Height in pixels.
    pub(crate) height: u32,
    /// Format name.
    pub(crate) format: &'static str,
    /// Row-major RGBA8 pixels.
    pub(crate) pixels: Vec<[u8; 4]>,
}

/// Parse the DDS header; returns (width, height, format, base_offset).
pub(crate) fn parse_header(data: &[u8]) -> Result<(u32, u32, &'static str, usize)> {
    if data.len() < 128 || &data[0..4] != b"DDS " {
        return Err(Error::invalid("not a DDS file (missing 'DDS ' magic)"));
    }
    let size = le_u32(data, 4)?;
    let height = le_u32(data, 12)?;
    let width = le_u32(data, 16)?;
    if size != 124 {
        return Err(Error::invalid(format!(
            "bad DDS_HEADER size {size}, expected 124"
        )));
    }
    if width == 0 || height == 0 {
        return Err(Error::invalid(format!(
            "bad DDS dimensions {width}x{height}"
        )));
    }
    let pf_size = le_u32(data, 76)?;
    let pf_flags = le_u32(data, 80)?;
    let fourcc = le_u32(data, 84)?;
    let bits = le_u32(data, 88)?;
    if pf_size != 32 {
        return Err(Error::invalid(format!(
            "bad DDS pixel format size {pf_size}, expected 32"
        )));
    }
    let name = fourcc.to_le_bytes();
    if &name == b"DX10" {
        if data.len() < 148 {
            return Err(Error::invalid(
                "DX10 DDS is truncated (missing extended header)",
            ));
        }
        let dxgi = le_u32(data, 128)?;
        let format = pixel_format(dxgi)
            .ok_or_else(|| Error::invalid(format!("unsupported DXGI format {dxgi}")))?;
        return Ok((width, height, format, 148));
    }
    if let Some(format) = fourcc_format(fourcc) {
        return Ok((width, height, format, 128));
    }
    if fourcc == 0 && (pf_flags & 0x40) != 0 && bits == 32 {
        let masks = [
            le_u32(data, 92)?,
            le_u32(data, 96)?,
            le_u32(data, 100)?,
            le_u32(data, 104)?,
        ];
        if masks == [0x0000_00ff, 0x0000_ff00, 0x00ff_0000, 0xff00_0000] {
            return Ok((width, height, "RGBA8", 128));
        }
        if masks == [0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000] {
            return Ok((width, height, "BGRA8", 128));
        }
        return Err(Error::invalid(format!(
            "unsupported 32-bit RGBA masks {masks:?}"
        )));
    }
    if bits == 32 && fourcc == 0 {
        return Err(Error::invalid("unsupported uncompressed DDS pixel format"));
    }
    let shown = if name.iter().all(|&byte| (32..127).contains(&byte)) {
        format!("{:?}", String::from_utf8_lossy(&name))
    } else {
        format!("0x{fourcc:08x}")
    };
    Err(Error::invalid(format!("unsupported DDS FourCC {shown}")))
}

fn expand(value: u32, bits: u32) -> u32 {
    if bits >= 8 {
        value & 0xff
    } else {
        ((value << (8 - bits)) | (value >> (2 * bits).saturating_sub(8))) & 0xff
    }
}

fn rgb565(value: u32) -> [u32; 3] {
    [
        expand(value >> 11, 5),
        expand((value >> 5) & 0x3f, 6),
        expand(value & 0x1f, 5),
    ]
}

#[derive(Clone, Copy)]
enum Bc1Mode {
    ThreeColour,
    FourColour,
}

fn bc1_colors(block: &[u8], mode: Bc1Mode) -> ([[u32; 3]; 4], [u8; 4]) {
    let c0 = u32::from(block[0]) | (u32::from(block[1]) << 8);
    let c1 = u32::from(block[2]) | (u32::from(block[3]) << 8);
    let e0 = rgb565(c0);
    let e1 = rgb565(c1);
    if c0 > c1 || matches!(mode, Bc1Mode::FourColour) {
        let e2 = [
            (2 * e0[0] + e1[0]) / 3,
            (2 * e0[1] + e1[1]) / 3,
            (2 * e0[2] + e1[2]) / 3,
        ];
        let e3 = [
            (e0[0] + 2 * e1[0]) / 3,
            (e0[1] + 2 * e1[1]) / 3,
            (e0[2] + 2 * e1[2]) / 3,
        ];
        ([e0, e1, e2, e3], [255, 255, 255, 255])
    } else {
        let e2 = [
            e0[0].midpoint(e1[0]),
            e0[1].midpoint(e1[1]),
            e0[2].midpoint(e1[2]),
        ];
        ([e0, e1, e2, [0, 0, 0]], [255, 255, 255, 0])
    }
}

fn read_u32_le(block: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        block[offset],
        block[offset + 1],
        block[offset + 2],
        block[offset + 3],
    ])
}

fn read_u64_le(block: &[u8], offset: usize) -> u64 {
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&block[offset..offset + 8]);
    u64::from_le_bytes(bytes)
}

fn bc1_block(block: &[u8]) -> Vec<[u8; 4]> {
    let (colors, alphas) = bc1_colors(block, Bc1Mode::ThreeColour);
    let indices = read_u32_le(block, 4);
    let mut out = Vec::with_capacity(16);
    for i in 0..16 {
        let color = colors[((indices >> (2 * i)) & 3) as usize];
        out.push([
            color[0] as u8,
            color[1] as u8,
            color[2] as u8,
            alphas[((indices >> (2 * i)) & 3) as usize],
        ]);
    }
    out
}

fn bc2_block(block: &[u8]) -> Vec<[u8; 4]> {
    let (colors, _) = bc1_colors(&block[8..16], Bc1Mode::FourColour);
    let alpha = read_u64_le(block, 0);
    let indices = read_u32_le(block, 12);
    let mut out = Vec::with_capacity(16);
    for i in 0..16 {
        let nibble = ((alpha >> (4 * i)) & 0xf) as u8;
        let color = colors[((indices >> (2 * i)) & 3) as usize];
        out.push([color[0] as u8, color[1] as u8, color[2] as u8, nibble * 17]);
    }
    out
}

fn bc3_alpha(block: &[u8]) -> Vec<u8> {
    let a0 = u32::from(block[0]);
    let a1 = u32::from(block[1]);
    let mut values = vec![a0 as u8, a1 as u8];
    if a0 > a1 {
        for k in 1..7 {
            values.push((((7 - k) * a0 + k * a1) / 7) as u8);
        }
    } else {
        for k in 1..5 {
            values.push((((5 - k) * a0 + k * a1) / 5) as u8);
        }
        values.push(0);
        values.push(255);
    }
    let indices = read_u64_le(block, 2);
    let mut out = Vec::with_capacity(16);
    for i in 0..16 {
        out.push(values[((indices >> (3 * i)) & 7) as usize]);
    }
    out
}

fn bc3_block(block: &[u8]) -> Vec<[u8; 4]> {
    let alphas = bc3_alpha(block);
    let (colors, _) = bc1_colors(&block[8..16], Bc1Mode::FourColour);
    let indices = read_u32_le(block, 12);
    let mut out = Vec::with_capacity(16);
    for i in 0..16 {
        let color = colors[((indices >> (2 * i)) & 3) as usize];
        out.push([color[0] as u8, color[1] as u8, color[2] as u8, alphas[i]]);
    }
    out
}

fn bc4_block(block: &[u8]) -> Vec<[u8; 4]> {
    bc3_alpha(block)
        .into_iter()
        .map(|value| [value, 0, 0, 255])
        .collect()
}

fn bc5_block(block: &[u8]) -> Vec<[u8; 4]> {
    let red = bc3_alpha(&block[0..8]);
    let green = bc3_alpha(&block[8..16]);
    let mut out = Vec::with_capacity(16);
    for i in 0..16 {
        out.push([red[i], green[i], 0, 255]);
    }
    out
}

fn weights(bits: u8) -> Vec<u32> {
    let top = (1u32 << bits) - 1;
    (0..=top)
        .map(|value| (value * 64 + top / 2) / top)
        .collect()
}

fn mix(e0: u32, e1: u32, weight: u32) -> u8 {
    ((e0 * (64 - weight) + e1 * weight + 32) >> 6) as u8
}

fn read_bc7_bits(value: u128, pos: &mut usize, width: u8) -> u32 {
    if width == 0 {
        return 0;
    }
    let out = if *pos >= 128 {
        0
    } else {
        let mask = (1u128 << width) - 1;
        ((value >> *pos) & mask) as u32
    };
    *pos += usize::from(width);
    out
}

fn read_bc7_indices(value: u128, pos: &mut usize, width: u8, anchors: &[u8]) -> Vec<u32> {
    (0..16)
        .map(|index| {
            let is_anchor = anchors.contains(&(index as u8));
            read_bc7_bits(value, pos, if is_anchor { width - 1 } else { width })
        })
        .collect()
}

fn subset_ids(nsub: usize, partition: usize) -> Vec<usize> {
    match nsub {
        1 => vec![0; 16],
        2 => {
            let mask = BC7_PART2[partition];
            (0..16).map(|i| usize::from((mask >> i) & 1 != 0)).collect()
        }
        _ => {
            let mask1 = BC7_PART3_1[partition];
            let mask2 = BC7_PART3_2[partition];
            (0..16)
                .map(|i| {
                    if (mask2 >> i) & 1 != 0 {
                        2
                    } else {
                        usize::from((mask1 >> i) & 1 != 0)
                    }
                })
                .collect()
        }
    }
}

#[expect(
    clippy::too_many_lines,
    clippy::many_single_char_names,
    reason = "ported BC7 decoder block"
)]
fn bc7_block(block: &[u8]) -> Result<Vec<[u8; 4]>> {
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(block);
    let value = u128::from_le_bytes(bytes);
    if value == 0 {
        return Err(Error::invalid("BC7 block has no mode bit"));
    }
    let mode = value.trailing_zeros() as usize;
    if mode > 7 {
        return Err(Error::invalid(format!("BC7 block mode {mode} is invalid")));
    }
    let (nsub, partition_bits, rgb_bits, alpha_bits, epb, spb, rot_bits, widths, alpha_rule) =
        BC7_MODES[mode];
    let nsub = usize::from(nsub);
    let mut pos = mode + 1;
    let partition = read_bc7_bits(value, &mut pos, partition_bits) as usize;
    let rotation = read_bc7_bits(value, &mut pos, rot_bits);
    let index_selection = if alpha_rule == 1 {
        read_bc7_bits(value, &mut pos, 1)
    } else {
        0
    };
    if partition >= 64 {
        return Err(Error::invalid("BC7 partition index out of range"));
    }
    let channels = [rgb_bits, rgb_bits, rgb_bits, alpha_bits];
    let mut endpoints = [[0u32; 6]; 4];
    for (channel, &width) in channels.iter().enumerate() {
        if width != 0 {
            for slot in endpoints[channel].iter_mut().take(nsub * 2) {
                *slot = read_bc7_bits(value, &mut pos, width);
            }
        }
    }
    let pbits: Option<Vec<u32>> = if epb != 0 {
        Some(
            (0..nsub * 2)
                .map(|_| read_bc7_bits(value, &mut pos, 1))
                .collect(),
        )
    } else if spb != 0 {
        Some(
            (0..nsub)
                .map(|_| read_bc7_bits(value, &mut pos, 1))
                .collect(),
        )
    } else {
        None
    };
    let mut expanded = [[0u32; 6]; 4];
    for (channel, &width) in channels.iter().enumerate() {
        if width == 0 {
            continue;
        }
        for (endpoint, raw) in endpoints[channel]
            .iter()
            .take(nsub * 2)
            .copied()
            .enumerate()
        {
            let (value_bits, bits) = if let Some(pbits) = &pbits {
                if epb != 0 {
                    ((raw << 1) | pbits[endpoint], u32::from(width) + 1)
                } else {
                    ((raw << 1) | pbits[endpoint / 2], u32::from(width) + 1)
                }
            } else {
                (raw, u32::from(width))
            };
            expanded[channel][endpoint] = expand(value_bits, bits);
        }
    }
    let anchors: Vec<u8> = match nsub {
        1 => vec![0],
        2 => BC7_ANCHOR2[partition].to_vec(),
        _ => BC7_ANCHOR3[partition].to_vec(),
    };
    let (colour, colour_weight, alpha_values, alpha_weight) = if alpha_rule == 0 {
        let indices = read_bc7_indices(value, &mut pos, widths[0], &anchors);
        (indices, weights(widths[0]), None, Vec::new())
    } else if alpha_rule == 1 {
        let first = read_bc7_indices(value, &mut pos, widths[0], &anchors);
        let second = read_bc7_indices(value, &mut pos, widths[1], &anchors);
        if index_selection != 0 {
            (second, weights(widths[1]), Some(first), weights(widths[0]))
        } else {
            (first, weights(widths[0]), Some(second), weights(widths[1]))
        }
    } else {
        let colour = read_bc7_indices(value, &mut pos, widths[0], &anchors);
        let alpha_values = read_bc7_indices(value, &mut pos, widths[1], &anchors);
        (
            colour,
            weights(widths[0]),
            Some(alpha_values),
            weights(widths[1]),
        )
    };
    let subset_ids = subset_ids(nsub, partition);
    let mut out = Vec::with_capacity(16);
    for i in 0..16 {
        let subset = subset_ids[i];
        let w = colour_weight[colour[i] as usize];
        let r = mix(expanded[0][2 * subset], expanded[0][2 * subset + 1], w);
        let g = mix(expanded[1][2 * subset], expanded[1][2 * subset + 1], w);
        let b = mix(expanded[2][2 * subset], expanded[2][2 * subset + 1], w);
        let a = if alpha_bits == 0 {
            255
        } else if let Some(alpha_values) = &alpha_values {
            mix(
                expanded[3][2 * subset],
                expanded[3][2 * subset + 1],
                alpha_weight[alpha_values[i] as usize],
            )
        } else {
            mix(expanded[3][2 * subset], expanded[3][2 * subset + 1], w)
        };
        out.push([r, g, b, a]);
    }
    if rotation != 0 {
        let swap = match rotation {
            1 => 0,
            2 => 1,
            3 => 2,
            _ => return Err(Error::invalid("invalid BC7 rotation")),
        };
        for pixel in &mut out {
            pixel.swap(3, swap);
        }
    }
    Ok(out)
}

/// Decode the base level (mip 0) of a DDS file to RGBA8.
pub(crate) fn decode(data: &[u8]) -> Result<Image> {
    let (width, height, format, offset) = parse_header(data)?;
    let pixel_count = usize::try_from(width)
        .ok()
        .and_then(|w| usize::try_from(height).ok().and_then(|h| w.checked_mul(h)))
        .ok_or_else(|| Error::invalid("DDS dimensions overflow"))?;
    if format == "RGBA8" || format == "BGRA8" {
        let needed = pixel_count
            .checked_mul(4)
            .ok_or_else(|| Error::invalid("DDS payload size overflow"))?;
        let end = offset
            .checked_add(needed)
            .ok_or_else(|| Error::invalid("DDS payload offset overflow"))?;
        if data.len() < end {
            return Err(Error::invalid(format!(
                "truncated {format} payload: {} of {needed} bytes",
                data.len().saturating_sub(offset)
            )));
        }
        let payload = &data[offset..end];
        let mut pixels = Vec::with_capacity(pixel_count);
        for chunk in payload.as_chunks::<4>().0 {
            if format == "RGBA8" {
                pixels.push(*chunk);
            } else {
                pixels.push([chunk[2], chunk[1], chunk[0], chunk[3]]);
            }
        }
        return Ok(Image {
            width,
            height,
            format,
            pixels,
        });
    }
    let block = block_size(format)
        .ok_or_else(|| Error::invalid(format!("unsupported DDS format {format}")))?;
    let blocks_wide = width.div_ceil(4);
    let blocks_high = height.div_ceil(4);
    let needed = (blocks_wide as usize)
        .checked_mul(blocks_high as usize)
        .and_then(|value| value.checked_mul(block))
        .ok_or_else(|| Error::invalid("DDS block payload overflow"))?;
    if data.len().saturating_sub(offset) < needed {
        return Err(Error::invalid(format!(
            "truncated {format} payload: {} of {needed} bytes",
            data.len().saturating_sub(offset)
        )));
    }
    let mut pixels = vec![[0u8, 0, 0, 255]; pixel_count];
    for by in 0..blocks_high as usize {
        for bx in 0..blocks_wide as usize {
            let start = offset + (by * blocks_wide as usize + bx) * block;
            let chunk = &data[start..start + block];
            let decoded = match format {
                "BC1" => bc1_block(chunk),
                "BC2" => bc2_block(chunk),
                "BC3" => bc3_block(chunk),
                "BC4" => bc4_block(chunk),
                "BC5" => bc5_block(chunk),
                "BC7" => bc7_block(chunk)?,
                _ => return Err(Error::invalid("unsupported DDS block format")),
            };
            for yy in 0..4usize {
                let y = by * 4 + yy;
                if y >= height as usize {
                    break;
                }
                for xx in 0..4usize {
                    let x = bx * 4 + xx;
                    if x < width as usize {
                        pixels[y * width as usize + x] = decoded[yy * 4 + xx];
                    }
                }
            }
        }
    }
    Ok(Image {
        width,
        height,
        format,
        pixels,
    })
}

fn default_out(name: &str, paths: &paths::Paths) -> PathBuf {
    paths.state.join("tmp").join(format!("{name}.png"))
}

fn write_image(data: &[u8], out: Option<&str>, name: &str, paths: &paths::Paths) -> Result<i32> {
    let image = decode(data)?;
    let target = out.map_or_else(|| default_out(name, paths), PathBuf::from);
    if let Some(parent) = target.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::write(
        &target,
        png::png_bytes(image.width, image.height, &image.pixels),
    )?;
    let report = Json::object(vec![
        ("format", Json::Str(image.format.to_owned())),
        ("width", Json::from(image.width)),
        ("height", Json::from(image.height)),
        ("out", Json::Str(target.display().to_string())),
    ]);
    println!("{}", pyjson::dumps_indent(&report, 1, true));
    Ok(0)
}

fn decode_command(pak: &str, entry: &str, out: Option<&str>, paths: &paths::Paths) -> Result<i32> {
    let (data, _) = crate::pakread::read_entry(pak, entry)?;
    let stem = Path::new(entry)
        .file_stem()
        .map_or_else(String::new, |name| name.to_string_lossy().to_string());
    write_image(&data, out, &stem, paths)
}

fn decode_file_command(file: &str, out: Option<&str>, paths: &paths::Paths) -> Result<i32> {
    let data = fs::read(file)?;
    let stem = Path::new(file)
        .file_stem()
        .map_or_else(String::new, |name| name.to_string_lossy().to_string());
    write_image(&data, out, &stem, paths)
}

fn check_synthetic(checks: &mut Vec<(String, bool)>) {
    let rgba = [10u8, 20, 30, 40].repeat(4);
    let mut header = Vec::new();
    header.extend_from_slice(&124u32.to_le_bytes());
    header.extend_from_slice(&0x81007u32.to_le_bytes());
    header.extend_from_slice(&2u32.to_le_bytes());
    header.extend_from_slice(&2u32.to_le_bytes());
    header.extend_from_slice(&16u32.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    header.extend_from_slice(&1u32.to_le_bytes());
    header.extend_from_slice(&[0u8; 44]);
    header.extend_from_slice(&32u32.to_le_bytes());
    header.extend_from_slice(&4u32.to_le_bytes());
    header.extend_from_slice(b"DX10");
    header.extend_from_slice(&[0u8; 20]);
    header.extend_from_slice(&0x1000u32.to_le_bytes());
    header.extend_from_slice(&[0u8; 16]);
    header.extend_from_slice(&28u32.to_le_bytes());
    header.extend_from_slice(&3u32.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    header.extend_from_slice(&1u32.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes());
    let mut blob = b"DDS ".to_vec();
    blob.extend_from_slice(&header);
    blob.extend_from_slice(&rgba);
    checks.push((
        "uncompressed RGBA8 decodes".to_owned(),
        decode(&blob).is_ok_and(|image| image.pixels[0] == [10, 20, 30, 40]),
    ));
    let make_fourcc = |fourcc: &[u8], width: u32, height: u32, data: &[u8]| -> Vec<u8> {
        let mut head = Vec::new();
        head.extend_from_slice(&124u32.to_le_bytes());
        head.extend_from_slice(&0x81007u32.to_le_bytes());
        head.extend_from_slice(&height.to_le_bytes());
        head.extend_from_slice(&width.to_le_bytes());
        head.extend_from_slice(&(data.len() as u32).to_le_bytes());
        head.extend_from_slice(&0u32.to_le_bytes());
        head.extend_from_slice(&1u32.to_le_bytes());
        head.extend_from_slice(&[0u8; 44]);
        head.extend_from_slice(&32u32.to_le_bytes());
        head.extend_from_slice(&4u32.to_le_bytes());
        head.extend_from_slice(fourcc);
        head.extend_from_slice(&[0u8; 20]);
        head.extend_from_slice(&0x1000u32.to_le_bytes());
        head.extend_from_slice(&[0u8; 16]);
        let mut out = b"DDS ".to_vec();
        out.extend_from_slice(&head);
        out.extend_from_slice(data);
        out
    };
    let mut block = Vec::new();
    block.extend_from_slice(&0xf800u16.to_le_bytes());
    block.extend_from_slice(&0x07e0u16.to_le_bytes());
    block.extend_from_slice(&[0xe4; 4]);
    checks.push((
        "BC1 decodes".to_owned(),
        decode(&make_fourcc(b"DXT1", 4, 4, &block))
            .is_ok_and(|image| image.pixels[2] == [170, 85, 0, 255]),
    ));
    let mut bc3 = vec![255, 0, 0, 0, 0, 0, 0, 0];
    bc3.extend_from_slice(&[0u8; 8]);
    checks.push((
        "BC3 decodes".to_owned(),
        decode(&make_fourcc(b"DXT5", 4, 4, &bc3))
            .is_ok_and(|image| image.pixels[0] == [0, 0, 0, 255]),
    ));
}

fn selftest_assets(assets: Option<&Path>) -> Result<i32> {
    let mut checks = Vec::new();
    check_synthetic(&mut checks);
    let Some(assets) = assets else {
        println!("selftest: SKIP real decode - no index");
        for (name, value) in &checks {
            println!("{} {name}", if *value { "PASS" } else { "FAIL" });
        }
        let ok = checks.iter().all(|(_, value)| *value);
        println!("selftest: {}", if ok { "OK" } else { "FAIL" });
        return Ok(i32::from(!ok));
    };
    if !assets.exists() {
        println!(
            "selftest: SKIP real decode - no index at {}",
            assets.display()
        );
        for (name, value) in &checks {
            println!("{} {name}", if *value { "PASS" } else { "FAIL" });
        }
        let ok = checks.iter().all(|(_, value)| *value);
        println!("selftest: {}", if ok { "OK" } else { "FAIL" });
        return Ok(i32::from(!ok));
    }
    let paks = paths::list_paks(assets)?;
    let mut best: Option<(String, String, u64)> = None;
    for pak in paks {
        let entries = zip::read_central_directory(&pak)?;
        let pak_rel = paths::pak_relative(assets, &pak);
        for entry in entries {
            let lower = entry.name.to_ascii_lowercase();
            if lower.starts_with("lyshineui/")
                && lower.as_bytes().ends_with(b".dds")
                && best.as_ref().is_none_or(|(_, _, size)| entry.usize < *size)
            {
                best = Some((pak_rel.clone(), entry.name.clone(), entry.usize));
            }
        }
    }
    match best {
        None => println!("selftest: SKIP real decode - no lyshineui .dds"),
        Some((pak, entry, _)) => {
            let decoded =
                crate::pakread::read_entry(&pak, &entry).and_then(|(data, _)| decode(&data));
            match decoded {
                Ok(image) => {
                    let png_data = png::png_bytes(image.width, image.height, &image.pixels);
                    let ok =
                        png_data.starts_with(b"\x89PNG") && image.width > 0 && image.height > 0;
                    checks.push((
                        format!(
                            "real decode {pak}::{entry} -> {} {}x{}",
                            image.format, image.width, image.height
                        ),
                        ok,
                    ));
                }
                Err(error) => {
                    println!("  real decode failed: {error}");
                    checks.push((format!("real decode {pak}::{entry}"), false));
                }
            }
        }
    }
    let ok = checks.iter().all(|(_, value)| *value);
    for (name, value) in &checks {
        println!("{} {name}", if *value { "PASS" } else { "FAIL" });
    }
    println!("selftest: {}", if ok { "OK" } else { "FAIL" });
    Ok(i32::from(!ok))
}

fn selftest() -> Result<i32> {
    let paths = paths::default_paths();
    let assets = paths::assets_dir(&paths);
    selftest_assets(Some(&assets))
}

const USAGE: &str = r"Usage:
    everfall-pak dds decode <pak> <entry> [--out FILE.png]
    everfall-pak dds decode-file <in.dds> [--out FILE.png]
    everfall-pak dds selftest";

/// Run the `dds` command.
pub(crate) fn run(args: &[String]) -> i32 {
    if args.is_empty() {
        println!("{USAGE}");
        return 2;
    }
    let command = args[0].as_str();
    let out = args
        .iter()
        .position(|arg| arg == "--out")
        .and_then(|index| args.get(index + 1))
        .map(String::as_str);
    let paths = paths::default_paths();
    let result = match command {
        "selftest" => selftest(),
        "decode" if args.len() >= 3 => decode_command(&args[1], &args[2], out, &paths),
        "decode-file" if args.len() >= 2 => decode_file_command(&args[1], out, &paths),
        _ => {
            println!("{USAGE}");
            return 2;
        }
    };
    match result {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    fn make_dx10(dxgi: u32, width: u32, height: u32, data: &[u8]) -> Vec<u8> {
        let mut header = Vec::new();
        header.extend_from_slice(&124u32.to_le_bytes());
        header.extend_from_slice(&0x81007u32.to_le_bytes());
        header.extend_from_slice(&height.to_le_bytes());
        header.extend_from_slice(&width.to_le_bytes());
        header.extend_from_slice(&(data.len() as u32).to_le_bytes());
        header.extend_from_slice(&0u32.to_le_bytes());
        header.extend_from_slice(&1u32.to_le_bytes());
        header.extend_from_slice(&[0u8; 44]);
        header.extend_from_slice(&32u32.to_le_bytes());
        header.extend_from_slice(&4u32.to_le_bytes());
        header.extend_from_slice(b"DX10");
        header.extend_from_slice(&[0u8; 20]);
        header.extend_from_slice(&0x1000u32.to_le_bytes());
        header.extend_from_slice(&[0u8; 16]);
        let mut out = b"DDS ".to_vec();
        out.extend_from_slice(&header);
        out.extend_from_slice(&dxgi.to_le_bytes());
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(data);
        out
    }

    fn make_fourcc(fourcc: &[u8], width: u32, height: u32, data: &[u8]) -> Vec<u8> {
        let mut header = Vec::new();
        header.extend_from_slice(&124u32.to_le_bytes());
        header.extend_from_slice(&0x81007u32.to_le_bytes());
        header.extend_from_slice(&height.to_le_bytes());
        header.extend_from_slice(&width.to_le_bytes());
        header.extend_from_slice(&(data.len() as u32).to_le_bytes());
        header.extend_from_slice(&0u32.to_le_bytes());
        header.extend_from_slice(&1u32.to_le_bytes());
        header.extend_from_slice(&[0u8; 44]);
        header.extend_from_slice(&32u32.to_le_bytes());
        header.extend_from_slice(&4u32.to_le_bytes());
        header.extend_from_slice(fourcc);
        header.extend_from_slice(&[0u8; 20]);
        header.extend_from_slice(&0x1000u32.to_le_bytes());
        header.extend_from_slice(&[0u8; 16]);
        let mut out = b"DDS ".to_vec();
        out.extend_from_slice(&header);
        out.extend_from_slice(data);
        out
    }

    fn color_block() -> Vec<u8> {
        let mut block = Vec::new();
        block.extend_from_slice(&0xf800u16.to_le_bytes());
        block.extend_from_slice(&0x07e0u16.to_le_bytes());
        block.extend_from_slice(&[0xe4; 4]);
        block
    }

    fn color_expected() -> Vec<[u8; 4]> {
        let row = [
            [255u8, 0, 0, 255],
            [0, 255, 0, 255],
            [170, 85, 0, 255],
            [85, 170, 0, 255],
        ];
        row.iter().copied().cycle().take(16).collect()
    }

    #[test]
    fn bc1_four_colour_block_decodes_to_known_pixels() {
        let image = decode(&make_fourcc(b"DXT1", 4, 4, &color_block())).expect("bc1");
        assert_eq!((image.width, image.height), (4, 4));
        assert_eq!(image.format, "BC1");
        assert_eq!(image.pixels, color_expected());
    }

    #[test]
    fn bc1_three_colour_mode_makes_index_three_transparent() {
        let mut block = Vec::new();
        block.extend_from_slice(&0x0000u16.to_le_bytes());
        block.extend_from_slice(&0xffffu16.to_le_bytes());
        block.extend_from_slice(&[0xe4; 4]);
        let image = decode(&make_fourcc(b"DXT1", 4, 4, &block)).expect("bc1");
        assert_eq!(image.pixels[0], [0, 0, 0, 255]);
        assert_eq!(image.pixels[1], [255, 255, 255, 255]);
        assert_eq!(image.pixels[2], [127, 127, 127, 255]);
        assert_eq!(image.pixels[3], [0, 0, 0, 0]);
    }

    #[test]
    fn bc3_decodes_known_pixels_and_alpha() {
        let mut block = vec![255, 0, 0, 0, 0, 0, 0, 0];
        block.extend_from_slice(&color_block());
        let image = decode(&make_fourcc(b"DXT5", 4, 4, &block)).expect("bc3");
        assert_eq!(image.format, "BC3");
        assert_eq!(image.pixels, color_expected());
        let mut alpha = vec![0, 255];
        alpha.extend_from_slice(&[0xff; 6]);
        alpha.extend_from_slice(&[0u8; 8]);
        let image = decode(&make_fourcc(b"DXT5", 4, 4, &alpha)).expect("bc3");
        assert_eq!(image.pixels[0], [0, 0, 0, 255]);
    }

    #[test]
    fn uncompressed_rgba8_2x2_decodes_exactly() {
        let source: [[u8; 4]; 4] = [
            [1, 2, 3, 4],
            [5, 6, 7, 8],
            [9, 10, 11, 12],
            [13, 14, 15, 16],
        ];
        let payload: Vec<u8> = source.iter().flat_map(|px| *px).collect();
        let image = decode(&make_dx10(28, 2, 2, &payload)).expect("rgba8");
        assert_eq!((image.width, image.height), (2, 2));
        assert_eq!(image.format, "RGBA8");
        assert_eq!(image.pixels, source.to_vec());
    }

    #[test]
    fn bc7_mode6_block_decodes_to_known_pixels() {
        let mut bits = 0u128;
        let mut pos = 0u32;
        let mut put = |value: u32, width: u32| {
            let mask = (1u128 << width) - 1;
            bits |= (u128::from(value) & mask) << pos;
            pos += width;
        };
        put(1 << 6, 7);
        for channel in [64u32, 0, 0, 0, 0, 0, 127, 0] {
            put(channel, 7);
        }
        put(0, 1);
        put(0, 1);
        for _ in 0..16 {
            put(0, 4);
        }
        let block = bits.to_le_bytes();
        let image = decode(&make_dx10(98, 4, 4, &block)).expect("bc7");
        assert_eq!(image.format, "BC7");
        assert_eq!(image.pixels, vec![[128, 0, 0, 254]; 16]);
    }

    #[test]
    fn png_has_signature_and_ihdr_dimensions() {
        let payload = [1u8, 2, 3, 4].repeat(4);
        let image = decode(&make_dx10(28, 2, 2, &payload)).expect("rgba8");
        let data = crate::png::png_bytes(image.width, image.height, &image.pixels);
        assert!(data.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert_eq!(&data[12..16], b"IHDR");
        let width = u32::from_be_bytes([data[16], data[17], data[18], data[19]]);
        let height = u32::from_be_bytes([data[20], data[21], data[22], data[23]]);
        assert_eq!((width, height), (2, 2));
        assert!(data.windows(4).any(|window| window == b"IDAT"));
        assert!(data.ends_with(b"IEND\xaeB\x60\x82"));
    }

    #[test]
    fn truncated_header_and_unsupported_dxgi_fail() {
        assert!(decode(&[b'D', b'D', b'S', b' ', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]).is_err());
        let unsupported = make_dx10(1, 2, 2, &[0u8; 64]);
        assert!(decode(&unsupported).is_err());
    }

    #[test]
    fn cli_fails_closed_without_writing_a_file() {
        let temp = TempDir::new("dds-cli");
        let source = temp.path().join("bad.dds");
        std::fs::write(&source, make_dx10(1, 4, 4, &[0u8; 256])).expect("write");
        let out = temp.path().join("bad.png");
        let result = decode_file_command(
            &source.to_string_lossy(),
            Some(&out.to_string_lossy()),
            &paths::default_paths(),
        );
        assert!(result.is_err());
        assert!(!out.exists());
    }

    #[test]
    fn absent_index_skips_gracefully() {
        assert_eq!(selftest_assets(None).expect("selftest"), 0);
        assert_eq!(
            selftest_assets(Some(std::path::Path::new("definitely-absent-index")))
                .expect("selftest"),
            0
        );
    }
}
