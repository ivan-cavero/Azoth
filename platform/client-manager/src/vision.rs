//! Small picture summaries used while walking: what the screen looks like and whether it moved.
use crate::{
    capture,
    client::{Result, Slot},
};
use serde::Serialize;

/// One downsampled view of the client's screen.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Sight {
    pub width: u32,
    pub height: u32,
    pub mean_luma: f32,
    pub dark_percent: f32,
    pub bright_percent: f32,
    pub sky_percent: f32,
    /// A guess from the top third being darker than an open sky; never a measurement of walls.
    pub inside_hint: bool,
}

/// Two views of one client, compared as luma samples.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Change {
    pub mean_abs_diff: f32,
    pub changed_percent: f32,
}

/// A small luma grid and what it says about the screen.
#[derive(Clone, Debug)]
pub(crate) struct Scene {
    pub sight: Sight,
    luma: Vec<u8>,
}

/// Target side of an analysis grid; a 640-pixel preview becomes about 160 samples wide.
const GRID_SIDE: u32 = 160;

/// Look at the client's next picture and summarise it without keeping the full image.
#[expect(
    clippy::cast_precision_loss,
    reason = "a 160-sample grid and its luma sums are far inside f32 precision"
)]
pub(crate) fn look(slot: Slot) -> Result<Scene> {
    let frame = capture::preview(slot)?;
    let (width, height) = (frame.width.max(1), frame.height.max(1));
    let step = (width.max(height) / GRID_SIDE).max(1);
    let cols = width.div_ceil(step) as usize;
    let rows = height.div_ceil(step) as usize;
    let mut luma = Vec::with_capacity(cols * rows);
    let (mut sum, mut dark, mut bright, mut sky, mut top_samples, mut top_sky) =
        (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    let row_sky_start = rows / 3;
    for row in 0..rows {
        for col in 0..cols {
            let sample_x = (col as u32 * step).min(width - 1) as usize;
            let sample_y = (row as u32 * step).min(height - 1) as usize;
            let at = (sample_y * width as usize + sample_x) * 4;
            let Some(pixel) = frame.bytes.get(at..at + 4) else {
                continue;
            };
            let (red, green, blue) = (pixel[0], pixel[1], pixel[2]);
            let value = ((u16::from(red) + u16::from(green) + u16::from(blue)) / 3) as u8;
            luma.push(value);
            sum += u64::from(value);
            if value < 45 {
                dark += 1;
            }
            if value > 160 {
                bright += 1;
            }
            let looks_like_sky = blue > red.saturating_add(8) && value > 100;
            if looks_like_sky {
                sky += 1;
            }
            if row < row_sky_start {
                top_samples += 1;
                if looks_like_sky {
                    top_sky += 1;
                }
            }
        }
    }
    let samples = luma.len().max(1) as f32;
    let mean_luma = sum as f32 / samples;
    let dark_percent = dark as f32 / samples * 100.0;
    let bright_percent = bright as f32 / samples * 100.0;
    let sky_percent = sky as f32 / samples * 100.0;
    let top_sky_percent = if top_samples == 0 {
        0.0
    } else {
        top_sky as f32 / top_samples as f32 * 100.0
    };
    Ok(Scene {
        sight: Sight {
            width: cols as u32,
            height: rows as u32,
            mean_luma,
            dark_percent,
            bright_percent,
            sky_percent,
            inside_hint: top_sky_percent < 8.0 && mean_luma < 95.0,
        },
        luma,
    })
}

/// How much the screen changed between two views of the same client.
#[expect(
    clippy::cast_precision_loss,
    reason = "a 160-sample grid and its luma sums are far inside f32 precision"
)]
pub(crate) fn compare(before: &Scene, after: &Scene) -> Change {
    let (mut total, mut changed, mut absolute) = (0u64, 0u64, 0u64);
    for (a, b) in before.luma.iter().zip(&after.luma) {
        let d = u16::from(*a).abs_diff(u16::from(*b));
        total += 1;
        if d > 8 {
            changed += 1;
        }
        absolute += u64::from(d);
    }
    let samples = total.max(1) as f32;
    Change {
        mean_abs_diff: absolute as f32 / samples,
        changed_percent: changed as f32 / samples * 100.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[expect(
        clippy::cast_precision_loss,
        reason = "a tiny test grid is far inside f32 precision"
    )]
    fn scene(width: u32, height: u32, pixel: impl Fn(usize, usize) -> [u8; 4]) -> Scene {
        let mut luma = Vec::new();
        let (mut sum, mut dark, mut bright, mut sky, mut top_samples, mut top_sky) =
            (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
        let rows = height as usize;
        let cols = width as usize;
        for row in 0..rows {
            for col in 0..cols {
                let [r, g, b, _] = pixel(col, row);
                let value = ((u16::from(r) + u16::from(g) + u16::from(b)) / 3) as u8;
                luma.push(value);
                sum += u64::from(value);
                if value < 45 {
                    dark += 1;
                }
                if value > 160 {
                    bright += 1;
                }
                let looks_like_sky = b > r.saturating_add(8) && value > 100;
                if looks_like_sky {
                    sky += 1;
                }
                if row < rows / 3 {
                    top_samples += 1;
                    if looks_like_sky {
                        top_sky += 1;
                    }
                }
            }
        }
        let samples = luma.len().max(1) as f32;
        Scene {
            sight: Sight {
                width,
                height,
                mean_luma: sum as f32 / samples,
                dark_percent: dark as f32 / samples * 100.0,
                bright_percent: bright as f32 / samples * 100.0,
                sky_percent: sky as f32 / samples * 100.0,
                inside_hint: top_samples > 0
                    && (top_sky as f32 / top_samples as f32 * 100.0) < 8.0
                    && sum as f32 / samples < 95.0,
            },
            luma,
        }
    }

    #[test]
    fn a_dark_top_is_only_a_hint() {
        let outside = scene(9, 6, |_, row| {
            if row < 2 {
                [30, 80, 200, 255]
            } else {
                [90, 100, 90, 255]
            }
        });
        let inside = scene(9, 6, |col, _| {
            if col % 2 == 0 {
                [30, 30, 30, 255]
            } else {
                [50, 45, 40, 255]
            }
        });
        assert!(!outside.sight.inside_hint);
        assert!(inside.sight.inside_hint);
    }

    #[test]
    fn comparing_the_same_view_reports_no_change() {
        let view = scene(4, 3, |_, _| [100, 100, 100, 255]);
        let change = compare(&view, &view);
        assert_eq!(change.changed_percent, 0.0);
        assert_eq!(change.mean_abs_diff, 0.0);
    }
}
