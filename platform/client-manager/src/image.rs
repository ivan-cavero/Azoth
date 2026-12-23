//! Small offline picture tools: downscale a capture for reading, measure scene motion.
use crate::{capture, client::Result};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

const MAX_BYTES: u64 = 100 * 1024;
const MAX_PX: u32 = 768;
const QUALITY: u32 = 55;
const STEP: usize = 3;

/// Target size of a thumbnail: no side larger than `max_px`, aspect rounded as Pillow's
/// `Image.thumbnail` does (measured 2026-12-23 against Pillow 13.0.0).
pub(crate) fn fit_dimensions(width: u32, height: u32, max_px: u32) -> (u32, u32) {
    if width == 0 || height == 0 {
        return (width, height);
    }
    let (mut x, mut y) = (max_px, max_px);
    if x >= width && y >= height {
        return (width, height);
    }
    let round_aspect = |number: f64, key: &dyn Fn(i32) -> f64| -> u32 {
        let low = number.floor();
        let high = number.ceil();
        let pick = if key(low as i32) <= key(high as i32) {
            low
        } else {
            high
        };
        (pick as i64).max(1) as u32
    };
    let aspect = f64::from(width) / f64::from(height);
    if f64::from(x) / f64::from(y) >= aspect {
        // Pillow: round_aspect(y * aspect, key=lambda n: abs(aspect - n / y))
        let target_y = y;
        x = round_aspect(f64::from(target_y) * aspect, &|n| {
            (aspect - f64::from(n) / f64::from(target_y)).abs()
        });
    } else {
        // Pillow: round_aspect(x / aspect, key=lambda n: 0 if n == 0 else abs(aspect - x / n))
        let target_x = x;
        y = round_aspect(f64::from(target_x) / aspect, &|n| {
            if n == 0 {
                0.
            } else {
                (aspect - f64::from(target_x) / f64::from(n)).abs()
            }
        });
    }
    (x, y)
}

pub(crate) struct ShrinkOutcome {
    pub path: PathBuf,
    pub shrunk: bool,
    pub width: u32,
    pub height: u32,
}

/// A picture of 100 KB or less is returned as is; others are scaled inside `max_px`
/// and written as a JPEG, quality 55.
pub(crate) fn shrink(source: &Path, out: Option<&Path>, max_px: u32) -> Result<ShrinkOutcome> {
    let bytes = fs::metadata(source)?.len();
    if bytes <= MAX_BYTES {
        let (width, height, _) = capture::image::read(source)?;
        return Ok(ShrinkOutcome {
            path: source.to_owned(),
            shrunk: false,
            width: u32::try_from(width)?,
            height: u32::try_from(height)?,
        });
    }
    let dest = out.map_or_else(
        || {
            let mut path = source.to_owned();
            path.set_extension("small.jpg");
            path
        },
        Path::to_owned,
    );
    if dest == source {
        return Err("Output path must differ from the source".into());
    }
    let (width, height, _) = capture::image::read(source)?;
    let (width, height) = (u32::try_from(width)?, u32::try_from(height)?);
    let (tw, th) = fit_dimensions(width, height, max_px);
    capture::image::thumbnail_jpeg(source, &dest, tw, th, QUALITY)?;
    Ok(ShrinkOutcome {
        path: dest,
        shrunk: true,
        width: tw,
        height: th,
    })
}

pub(crate) const DEFAULT_MAX_PX: u32 = MAX_PX;

struct Pixels {
    width: i32,
    height: i32,
    bytes: Vec<u8>,
    stride: usize,
    channels: usize,
}

/// Old captures are 24-bit BMPs written bottom-up; their rows are read in file order so
/// the numbers match the old BMP tool on the same input. Newer captures are PNG through GDI+.
fn read_pixels(path: &Path) -> Result<Pixels> {
    let data = fs::read(path)?;
    let u32_at = |at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
    };
    let i32_at = |at: usize| -> Option<i32> {
        Some(i32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
    };
    let u16_at = |at: usize| -> Option<u16> {
        Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?))
    };
    if data.starts_with(b"BM") {
        let offset = u32_at(10).ok_or("BMP header is too short")? as usize;
        let width = i32_at(18).ok_or("BMP header is too short")?;
        let height = i32_at(22).ok_or("BMP header is too short")?;
        let bits = u16_at(28).ok_or("BMP header is too short")?;
        if bits != 24 {
            return Err(format!("{}: expected 24bpp, got {bits}", path.display()).into());
        }
        if width <= 0 || height <= 0 {
            return Err(format!("{}: invalid BMP size {width}x{height}", path.display()).into());
        }
        let row_size = (width as usize * 3).div_ceil(4) * 4;
        let end = offset
            .checked_add(row_size * height as usize)
            .ok_or("BMP size overflows")?;
        let bytes = data
            .get(offset..end)
            .ok_or("BMP pixel data is shorter than its header says")?
            .to_vec();
        return Ok(Pixels {
            width,
            height,
            bytes,
            stride: row_size,
            channels: 3,
        });
    }
    let (width, height, bytes) = capture::image::read(path)?;
    if width <= 0 || height <= 0 {
        return Err(format!("{}: invalid picture size {width}x{height}", path.display()).into());
    }
    Ok(Pixels {
        width,
        height,
        stride: width as usize * 4,
        bytes,
        channels: 4,
    })
}

/// Luma at every third pixel: (B*29 + G*150 + R*77) >> 8.
fn luma(pixels: &Pixels) -> Vec<Vec<i32>> {
    let mut grid = Vec::new();
    for y in (0..pixels.height as usize).step_by(STEP) {
        let base = y * pixels.stride;
        let mut row = Vec::new();
        for x in (0..pixels.width as usize).step_by(STEP) {
            let at = base + x * pixels.channels;
            let value = i32::from(pixels.bytes[at]) * 29
                + i32::from(pixels.bytes[at + 1]) * 150
                + i32::from(pixels.bytes[at + 2]) * 77;
            row.push(value >> 8);
        }
        grid.push(row);
    }
    grid
}

#[derive(Debug, PartialEq, Serialize)]
pub(crate) struct SceneDiff {
    pub width: i32,
    pub height: i32,
    pub samples: u64,
    pub changed_gt_8_percent: f64,
    pub changed_gt_40_percent: f64,
    pub mean_abs_diff: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub best_mad: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub best_dx: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub best_dy: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motion_ratio: Option<f64>,
}

#[expect(
    clippy::cast_precision_loss,
    reason = "pixel counts of a screen, far below 2^53"
)]
#[expect(
    clippy::cast_possible_wrap,
    reason = "picture size is capped at 8192, so its grid has at most 2731 columns"
)]
pub(crate) fn diff(before: &Path, after: &Path) -> Result<SceneDiff> {
    let (a, b) = (read_pixels(before)?, read_pixels(after)?);
    if (a.width, a.height) != (b.width, b.height) {
        return Err(format!(
            "size mismatch {}x{} vs {}x{}",
            a.width, a.height, b.width, b.height
        )
        .into());
    }
    let (ga, gb) = (luma(&a), luma(&b));
    if ga.is_empty() || ga[0].is_empty() {
        return Err("Empty picture".into());
    }
    let (mut total, mut changed, mut big) = (0u64, 0u64, 0u64);
    let (mut zero, mut n) = (0i64, 0u64);
    for (ra, rb) in ga.iter().zip(&gb) {
        for (va, vb) in ra.iter().zip(rb) {
            let d = (va - vb).abs();
            total += 1;
            if d > 8 {
                changed += 1;
            }
            if d > 40 {
                big += 1;
            }
            zero += i64::from(d);
            n += 1;
        }
    }
    // Best whole-scene shift over ±24 px in steps of 4.
    let mut best: Option<(f64, i32, i32)> = None;
    let rows = ga.len() as i32;
    let cols = ga[0].len() as i32;
    for dy in (-24..=24).step_by(4) {
        for dx in (-24..=24).step_by(4) {
            if dx == 0 && dy == 0 {
                continue;
            }
            let mut acc = 0i64;
            let mut count = 0u64;
            let y_start = 0.max(dy);
            let y_end = (rows).min(rows + dy);
            if y_start >= y_end {
                continue;
            }
            let x_start = 0.max(dx);
            let x_end = cols.min(cols + dx);
            if x_start >= x_end {
                continue;
            }
            for y in y_start..y_end {
                let ra = &ga[y as usize];
                let rb = &gb[(y - dy) as usize];
                for x in x_start..x_end {
                    acc += i64::from((ra[x as usize] - rb[(x - dx) as usize]).abs());
                    count += 1;
                }
            }
            if count == 0 {
                continue;
            }
            let mad = acc as f64 / count as f64;
            if best.is_none_or(|(current, _, _)| mad < current) {
                best = Some((mad, dx, dy));
            }
        }
    }
    let mean = zero as f64 / n as f64;
    Ok(SceneDiff {
        width: a.width,
        height: a.height,
        samples: total,
        changed_gt_8_percent: changed as f64 / total as f64 * 100.,
        changed_gt_40_percent: big as f64 / total as f64 * 100.,
        mean_abs_diff: mean,
        best_mad: best.map(|b| b.0),
        best_dx: best.map(|b| b.1),
        best_dy: best.map(|b| b.2),
        motion_ratio: best.filter(|_| mean > 0.).map(|b| mean / b.0.max(0.01)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnails_fit_with_pillow_rounding() {
        assert_eq!(fit_dimensions(1440, 900, 768), (768, 480));
        assert_eq!(fit_dimensions(1920, 1080, 768), (768, 432));
        assert_eq!(fit_dimensions(1366, 768, 768), (768, 432));
        assert_eq!(fit_dimensions(900, 1440, 768), (480, 768));
        assert_eq!(fit_dimensions(640, 480, 768), (640, 480));
        assert_eq!(fit_dimensions(1, 1000, 768), (1, 768));
    }

    fn bmp(
        width: i32,
        height: i32,
        color: [u8; 3],
        at: Option<(usize, usize, [u8; 3])>,
    ) -> Vec<u8> {
        let (width, height) = (
            usize::try_from(width).expect("width"),
            usize::try_from(height).expect("height"),
        );
        let row_size = (width * 3).div_ceil(4) * 4;
        let mut data = vec![0u8; 54 + row_size * height];
        data[..2].copy_from_slice(b"BM");
        data[10..14].copy_from_slice(&(54u32).to_le_bytes());
        data[18..22].copy_from_slice(&i32::try_from(width).expect("width").to_le_bytes());
        data[22..26].copy_from_slice(&i32::try_from(height).expect("height").to_le_bytes());
        data[28..30].copy_from_slice(&24u16.to_le_bytes());
        for y in 0..height {
            for x in 0..width {
                let pixel = match at {
                    Some((ax, ay, patch)) if ax == x && ay == y => patch,
                    _ => color,
                };
                let offset = 54 + (height - 1 - y) * row_size + x * 3;
                data[offset..offset + 3].copy_from_slice(&[pixel[2], pixel[1], pixel[0]]);
            }
        }
        data
    }

    #[test]
    #[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
    fn diff_reports_changed_pixels_like_bmp_diff() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("efm-diff-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let before = dir.join("before.bmp");
        let after = dir.join("after.bmp");
        fs::write(&before, bmp(12, 9, [0, 0, 0], None))?;
        fs::write(&after, bmp(12, 9, [0, 0, 0], Some((0, 2, [255, 255, 255]))))?;
        let result = diff(&before, &after);
        let _ = fs::remove_dir_all(&dir);
        let result = result?;
        assert_eq!((result.width, result.height, result.samples), (12, 9, 12));
        assert!((result.changed_gt_8_percent - 100.0 / 12.0).abs() < 1e-9);
        assert!((result.changed_gt_40_percent - 100.0 / 12.0).abs() < 1e-9);
        assert!((result.mean_abs_diff - 255.0 / 12.0).abs() < 1e-9);
        assert_eq!(result.best_mad, None);
        assert_eq!(result.motion_ratio, None);
        Ok(())
    }

    #[test]
    #[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
    fn shrink_scales_a_large_picture_and_keeps_a_small_one() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("efm-shrink-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let source = dir.join("big.png");
        let mut pixels = Vec::with_capacity(300 * 200 * 4);
        let mut seed = 1u32;
        for _ in 0..300 * 200 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let [r, g, b] = seed.to_le_bytes()[..3].try_into().expect("three bytes");
            pixels.extend_from_slice(&[b, g, r, 0]);
        }
        capture::image::write(&source, 300, 200, &pixels)?;
        assert!(fs::metadata(&source)?.len() > MAX_BYTES);
        let dest = dir.join("big.small.jpg");
        let result = shrink(&source, Some(&dest), 150);
        let (width, height, _) = capture::image::read(&dest).expect("read JPEG");
        let _ = fs::remove_dir_all(&dir);
        let result = result?;
        assert!(result.shrunk);
        assert_eq!((result.width, result.height), (150, 100));
        assert_eq!((width, height), (150, 100));

        let small = std::env::temp_dir().join(format!("efm-small-{}.png", std::process::id()));
        capture::image::write(&small, 8, 6, &[0, 0, 0, 255].repeat(8 * 6))?;
        let kept = shrink(&small, None, 768)?;
        let _ = fs::remove_file(&small);
        assert!(!kept.shrunk);
        assert_eq!(kept.path, small);
        Ok(())
    }

    #[test]
    fn luma_uses_the_same_weights_as_python() {
        let pixels = Pixels {
            width: 6,
            height: 3,
            bytes: vec![
                10, 20, 30, 0, 0, 0, 0, 0, 0, 0, 0, 0, 70, 80, 90, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            ],
            stride: 24,
            channels: 4,
        };
        let grid = luma(&pixels);
        assert_eq!(grid.len(), 1);
        assert_eq!(grid[0].len(), 2);
        assert_eq!(grid[0][0], (10 * 29 + 20 * 150 + 30 * 77) >> 8);
        assert_eq!(grid[0][1], (70 * 29 + 80 * 150 + 90 * 77) >> 8);
    }
}
