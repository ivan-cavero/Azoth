//! Key art drawn in code: the Play page's coast at dusk and the news thumbnails.
//!
//! No image file and nothing from New World: ridges from value noise, a sea, a cliff with
//! a ruined watchtower and one lit window. The sky gradient is the element's own fill;
//! this module draws everything in front of it.

use rune::{Color, LineCap, Shape};

use crate::data::Art;
use crate::tokens;

/// Smooth 1-D value noise in 0..1, the same for the same seed on every run.
fn noise(x: f32, seed: u32) -> f32 {
    let hash = |i: i32| {
        let mut h = (i.cast_unsigned()).wrapping_mul(0x9E37_79B9) ^ seed.wrapping_mul(0x85EB_CA6B);
        h ^= h >> 15;
        h = h.wrapping_mul(0x2C1B_3C6D);
        h ^= h >> 12;
        (h & 0xFFFF) as f32 / 65535.0
    };
    let i = x.floor();
    let t = x - i;
    let smooth = t * t * (3.0 - 2.0 * t);
    let i = i as i32;
    hash(i) + (hash(i + 1) - hash(i)) * smooth
}

/// Three octaves, for ridgelines.
fn ridge(x: f32, seed: u32) -> f32 {
    0.55 * noise(x, seed) + 0.3 * noise(x * 2.3, seed + 7) + 0.15 * noise(x * 5.1, seed + 13)
}

/// A silhouette from `x0` to `x1` whose top is `top(x)`, closed down to `base`.
fn silhouette(x0: f32, x1: f32, base: f32, step: f32, top: impl Fn(f32) -> f32) -> Vec<[f32; 2]> {
    let mut points = vec![[x0, base]];
    let mut x = x0;
    while x < x1 {
        points.push([x, top(x)]);
        x += step;
    }
    points.push([x1, top(x1)]);
    points.push([x1, base]);
    points
}

/// Where the sea meets the sky, as a fraction of the height.
pub(crate) const HORIZON: f32 = 0.6;

/// The coast at dusk, for a `width` x `height` box.
pub(crate) fn landscape(width: f32, height: f32) -> Shape {
    let horizon = height * HORIZON;
    let vellum = tokens::VELLUM_100.color();
    let mut shape = Shape::new();

    // Cloud streaks: long, thin, faint, only in the upper sky.
    for (i, (u, v, length)) in [
        (0.52, 0.16, 0.34),
        (0.66, 0.24, 0.26),
        (0.38, 0.3, 0.22),
        (0.8, 0.11, 0.2),
    ]
    .into_iter()
    .enumerate()
    {
        let (cx, cy, half) = (width * u, height * v, width * length / 2.0);
        let thickness = 1.5 + i as f32 * 0.5;
        shape = shape.fill(
            vec![
                [cx - half, cy],
                [cx - half * 0.3, cy - thickness],
                [cx + half * 0.6, cy - thickness * 0.6],
                [cx + half, cy],
                [cx, cy + thickness * 0.8],
            ],
            vellum.alpha(0.035),
        );
    }

    // A low, pale sun behind the far ridge: a flat disc, no glow.
    let sun = [width * 0.6, horizon - height * 0.115];
    shape = shape.fill(
        circle(sun, height * 0.036, 48),
        tokens::VELLUM_100
            .color()
            .mix(tokens::BRASS_300.color(), 0.5)
            .alpha(0.22),
    );

    // Far ridge, hazy, higher on the right.
    let far = tokens::RIDGE_FAR.color();
    shape = shape.fill(
        silhouette(0.0, width, horizon + 1.0, 6.0, |x| {
            let u = x / width;
            horizon - height * (0.03 + 0.1 * u * u + 0.08 * ridge(u * 6.0, 3))
        }),
        far,
    );

    // The sea, and the sun's broken reflection on it.
    shape = shape.rect(
        [0.0, horizon, width, height - horizon],
        tokens::SEA_900.color(),
    );
    for row in 0..22 {
        let y = horizon + 3.0 + row as f32 * (height - horizon) / 26.0;
        let depth = row as f32 / 22.0;
        let spread = width * (0.02 + 0.05 * depth);
        let jitter = (noise(row as f32 * 1.7, 11) - 0.5) * spread;
        let length = spread * (0.5 + noise(row as f32 * 2.9, 17));
        shape = shape.line(
            [sun[0] + jitter - length / 2.0, y],
            [sun[0] + jitter + length / 2.0, y],
            1.0,
            LineCap::Round,
            vellum.alpha(0.11 * (1.0 - depth * 0.6)),
        );
    }
    for row in 0..14 {
        let y = horizon + 8.0 + row as f32 * (height - horizon) / 15.0;
        let x = width * noise(row as f32 * 3.3, 23);
        shape = shape.line(
            [x, y],
            [x + width * 0.05, y],
            1.0,
            LineCap::Round,
            vellum.alpha(0.025),
        );
    }

    // Mid headland on the right.
    let mid_base = horizon + height * 0.08;
    shape = shape.fill(
        silhouette(width * 0.5, width, mid_base, 5.0, |x| {
            let u = (x - width * 0.5) / (width * 0.5);
            let rise = (u * 1.4).min(1.0);
            mid_base - height * rise * (0.1 + 0.08 * rise + 0.05 * ridge(u * 5.0, 5))
        }),
        tokens::RIDGE_MID.color(),
    );

    // The near cliff, its trees and the watchtower.
    let near = tokens::RIDGE_NEAR.color();
    let cliff_x = width * 0.72;
    let cliff_top = |x: f32| {
        let u = (x - cliff_x) / (width - cliff_x);
        height * (0.5 - 0.22 * (u * 1.6).min(1.0) - 0.04 * ridge(u * 4.0, 9))
    };
    shape = shape.fill(silhouette(cliff_x, width, height, 4.0, cliff_top), near);
    // The cliff falls to the sea in two steps rather than a straight edge.
    shape = shape.fill(
        vec![
            [cliff_x - width * 0.04, height],
            [cliff_x - width * 0.015, cliff_top(cliff_x) + height * 0.12],
            [cliff_x + 2.0, cliff_top(cliff_x)],
            [cliff_x + 2.0, height],
        ],
        near,
    );
    let mut x = cliff_x + width * 0.02;
    let mut i = 0;
    while x < width {
        let tall = height * (0.035 + 0.03 * noise(i as f32 * 1.3, 29));
        let base = cliff_top(x) + 2.0;
        shape = conifer(shape, [x, base], tall, near);
        x += width * (0.012 + 0.012 * noise(i as f32 * 2.1, 31));
        i += 1;
    }
    let tower_x = cliff_x + (width - cliff_x) * 0.45;
    shape = watchtower(
        shape,
        [tower_x, cliff_top(tower_x) + 4.0],
        height * 0.16,
        near,
    );

    // Foreground shore across the bottom.
    shape.fill(
        silhouette(0.0, width, height + 1.0, 8.0, |x| {
            let u = x / width;
            height * (0.93 - 0.025 * ridge(u * 7.0, 41)) - height * 0.05 * (u - 0.6).max(0.0)
        }),
        tokens::SHORE.color(),
    )
}

fn conifer(shape: Shape, base: [f32; 2], tall: f32, ink: Color) -> Shape {
    let half = tall * 0.28;
    shape
        .fill(
            vec![
                [base[0] - half, base[1]],
                [base[0], base[1] - tall],
                [base[0] + half, base[1]],
            ],
            ink,
        )
        .fill(
            vec![
                [base[0] - half * 0.8, base[1] - tall * 0.35],
                [base[0], base[1] - tall * 1.08],
                [base[0] + half * 0.8, base[1] - tall * 0.35],
            ],
            ink,
        )
}

/// A broken round tower: tapering body, one jagged crown, one lit window.
fn watchtower(shape: Shape, base: [f32; 2], tall: f32, ink: Color) -> Shape {
    let (x, y) = (base[0], base[1]);
    let (bottom, top) = (tall * 0.17, tall * 0.14);
    let crown = y - tall;
    let body = vec![
        [x - bottom, y],
        [x - top, crown + tall * 0.06],
        [x - top, crown],
        [x - top * 0.55, crown],
        [x - top * 0.55, crown + tall * 0.04],
        [x - top * 0.1, crown + tall * 0.04],
        [x - top * 0.1, crown - tall * 0.03],
        [x + top * 0.35, crown - tall * 0.03],
        [x + top * 0.35, crown + tall * 0.05],
        [x + top * 0.7, crown + tall * 0.11],
        [x + top, crown + tall * 0.13],
        [x + bottom, y],
    ];
    let window = tall * 0.045;
    let lit = [x - top * 0.25, crown + tall * 0.3];
    shape.fill(body, ink).rect(
        [lit[0], lit[1], window * 0.8, window * 1.4],
        tokens::BRASS_400.color().alpha(0.9),
    )
}

fn circle(c: [f32; 2], r: f32, steps: usize) -> Vec<[f32; 2]> {
    (0..steps)
        .map(|i| {
            let (sin, cos) = (i as f32 * std::f32::consts::TAU / steps as f32).sin_cos();
            [c[0] + cos * r, c[1] + sin * r]
        })
        .collect()
}

/// A news thumbnail, drawn for a `width` x `height` box over a sky gradient.
pub(crate) fn thumbnail(art: Art, width: f32, height: f32) -> Shape {
    let vellum = tokens::VELLUM_100.color();
    let brass = tokens::BRASS_400.color();
    match art {
        Art::Coast => landscape(width, height),
        Art::Harbor => {
            let sea = height * 0.62;
            let mut shape =
                Shape::new().rect([0.0, sea, width, height - sea], tokens::SEA_900.color());
            shape = shape.fill(
                silhouette(0.0, width, sea + 1.0, 4.0, |x| {
                    sea - height * (0.06 + 0.1 * ridge(x / width * 4.0, 51))
                }),
                tokens::RIDGE_FAR.color(),
            );
            // A pier of posts, each with a lantern; the near ones are lit.
            shape = shape.rect(
                [0.0, sea + height * 0.12, width * 0.8, 3.0],
                tokens::SHORE.color(),
            );
            for post in 0..6 {
                let x = width * (0.08 + post as f32 * 0.13);
                let top = sea - height * 0.06;
                shape = shape.rect(
                    [x, top, 2.5, sea + height * 0.12 - top],
                    tokens::SHORE.color(),
                );
                if post < 4 {
                    shape = shape.fill(circle([x + 1.25, top - 3.0], 2.4, 16), brass);
                    shape = shape.line(
                        [x + 1.25, sea + height * 0.16],
                        [x + 1.25, sea + height * 0.3],
                        1.0,
                        LineCap::Round,
                        brass.alpha(0.35),
                    );
                }
            }
            shape
        }
        Art::Storm => {
            let mut shape = Shape::new();
            for i in 0..18 {
                let x = width * (i as f32 / 16.0) - width * 0.1;
                shape = shape.line(
                    [x, 0.0],
                    [x - width * 0.12, height],
                    1.0,
                    LineCap::Round,
                    vellum.alpha(0.06),
                );
            }
            let sea = height * 0.7;
            shape = shape.rect([0.0, sea, width, height - sea], tokens::SEA_900.color());
            shape = shape.fill(
                silhouette(width * 0.55, width, height, 4.0, |x| {
                    sea - height * 0.25 * ((x - width * 0.55) / (width * 0.45)).min(1.0)
                }),
                tokens::RIDGE_NEAR.color(),
            );
            watchtower(
                shape,
                [width * 0.78, sea - height * 0.13],
                height * 0.42,
                tokens::RIDGE_NEAR.color(),
            )
        }
        Art::Chart => {
            let mut shape = Shape::new().rect([0.0, 0.0, width, height], tokens::SEA_900.color());
            let c = [width * 0.62, height * 0.52];
            for ring in 1..6 {
                let r = height * 0.09 * ring as f32;
                let squash: Vec<[f32; 2]> = circle(c, r, 48)
                    .into_iter()
                    .map(|p| [p[0] + (p[1] - c[1]) * 0.3, c[1] + (p[1] - c[1]) * 0.75])
                    .collect();
                let mut closed = squash.clone();
                closed.push(squash[0]);
                shape = shape.stroke(closed, 1.0, vellum.alpha(0.06 + 0.03 * (6 - ring) as f32));
            }
            let route = [
                [width * 0.08, height * 0.78],
                [width * 0.28, height * 0.6],
                [width * 0.44, height * 0.66],
                [c[0] - height * 0.12, c[1]],
            ];
            for pair in route.windows(2) {
                shape = shape.line(pair[0], pair[1], 1.2, LineCap::Round, brass.alpha(0.8));
            }
            shape.fill(circle(route[3], 3.0, 16), brass)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_stays_in_range_and_repeats() {
        for i in 0..400 {
            let x = i as f32 * 0.137;
            let n = noise(x, 3);
            assert!((0.0..=1.0).contains(&n));
            assert!((n - noise(x, 3)).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn the_left_side_of_the_sky_stays_clear_for_the_headline() {
        // DESIGN.md keeps land out of the headline's half: the cliff starts at 72 % width
        // and the far ridge stays under the horizon band there.
        for (w, h) in [(960.0, 488.0), (1280.0, 648.0), (1600.0, 848.0)] {
            let horizon = h * HORIZON;
            for i in 0..50 {
                let u = i as f32 / 100.0;
                let top = horizon - h * (0.03 + 0.1 * u * u + 0.08 * ridge(u * 6.0, 3));
                assert!(
                    top > horizon - h * 0.15,
                    "{w}x{h}: ridge at {u} climbs to {top}"
                );
            }
        }
    }
}
