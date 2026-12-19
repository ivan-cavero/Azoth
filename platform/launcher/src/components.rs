//! The parts every screen shares. Their states and sizes are in `DESIGN.md`, "Components".

use rune::{Color, El, LineCap, Shape, canvas, col, el, row, spacer, text};

use crate::state::State;
use crate::tokens::{self, radius, space, type_};

// --- Status marks --------------------------------------------------------------------------

/// The status signature: a small drawn mark, one shape per state, never a coloured pill.
/// Shape carries the meaning, so it reads without colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    /// Online, ready, done: a ring with a filled centre.
    Ok,
    /// Under way: a ring with a brass centre.
    Active,
    /// Not measured or not started: a dashed ring.
    Pending,
    /// Maintenance or paused: a brass ring with a bar.
    Held,
    /// Offline or failed: a crossed ring.
    Fault,
}

pub(crate) fn mark(kind: Mark, size: f32) -> El {
    let c = [size / 2.0, size / 2.0];
    let r = size / 2.0 - 1.25;
    let shape = match kind {
        Mark::Ok => {
            let ink = tokens::VERDIGRIS_400.color();
            Shape::new()
                .stroke(ring(c, r), 1.5, ink)
                .fill(disc(c, r * 0.45), ink)
        }
        Mark::Active => Shape::new()
            .stroke(ring(c, r), 1.5, tokens::VERDIGRIS_400.color())
            .fill(disc(c, r * 0.4), tokens::BRASS_400.color()),
        Mark::Pending => {
            let ink = tokens::VELLUM_500.color();
            (0..8).fold(Shape::new(), |shape, i| {
                let a0 = i as f32 * std::f32::consts::TAU / 8.0;
                shape.stroke(arc(c, r, a0, a0 + std::f32::consts::TAU / 16.0), 1.5, ink)
            })
        }
        Mark::Held => {
            let ink = tokens::BRASS_400.color();
            Shape::new().stroke(ring(c, r), 1.5, ink).line(
                [c[0] - r * 0.45, c[1]],
                [c[0] + r * 0.45, c[1]],
                1.75,
                LineCap::Round,
                ink,
            )
        }
        Mark::Fault => {
            let ink = tokens::LACRE_400.color();
            let d = r * 0.45;
            Shape::new()
                .stroke(ring(c, r), 1.5, ink)
                .line(
                    [c[0] - d, c[1] - d],
                    [c[0] + d, c[1] + d],
                    1.5,
                    LineCap::Round,
                    ink,
                )
                .line(
                    [c[0] + d, c[1] - d],
                    [c[0] - d, c[1] + d],
                    1.5,
                    LineCap::Round,
                    ink,
                )
        }
    };
    canvas(shape).size(size, size)
}

fn ring(c: [f32; 2], r: f32) -> Vec<[f32; 2]> {
    arc(c, r, 0.0, std::f32::consts::TAU)
}

fn disc(c: [f32; 2], r: f32) -> Vec<[f32; 2]> {
    arc(c, r, 0.0, std::f32::consts::TAU)
}

fn arc(c: [f32; 2], r: f32, from: f32, to: f32) -> Vec<[f32; 2]> {
    let steps = 32;
    (0..=steps)
        .map(|i| {
            let a = from + (to - from) * i as f32 / steps as f32;
            let (sin, cos) = a.sin_cos();
            [c[0] + cos * r, c[1] + sin * r]
        })
        .collect()
}

/// The Everfall emblem: a ring and a needle, the north half in brass.
pub(crate) fn emblem(size: f32) -> El {
    let c = [size / 2.0, size / 2.0];
    let r = size / 2.0 - 1.0;
    let w = size * 0.15;
    let shape = Shape::new()
        .stroke(ring(c, r), 1.25, tokens::VELLUM_100.color().alpha(0.8))
        .stroke(
            ring(c, r - 3.0),
            0.75,
            tokens::VELLUM_100.color().alpha(0.3),
        )
        .fill(
            vec![[c[0], c[1] - r * 0.8], [c[0] + w, c[1]], [c[0] - w, c[1]]],
            tokens::BRASS_400.color(),
        )
        .fill(
            vec![[c[0], c[1] + r * 0.8], [c[0] - w, c[1]], [c[0] + w, c[1]]],
            tokens::VELLUM_500.color(),
        );
    canvas(shape).size(size, size)
}

/// Brass corner ticks: the frame detail on the hero, sheets and the drawer.
pub(crate) fn corner_ticks(size: [f32; 2], inset: f32, length: f32, ink: Color) -> Shape {
    let [w, h] = size;
    let (near, far_x, far_y) = (inset, w - inset, h - inset);
    let stroke = |shape: Shape, points: Vec<[f32; 2]>| shape.stroke(points, 1.0, ink);
    let mut shape = Shape::new();
    shape = stroke(
        shape,
        vec![[near, near + length], [near, near], [near + length, near]],
    );
    shape = stroke(
        shape,
        vec![
            [far_x - length, near],
            [far_x, near],
            [far_x, near + length],
        ],
    );
    shape = stroke(
        shape,
        vec![
            [far_x, far_y - length],
            [far_x, far_y],
            [far_x - length, far_y],
        ],
    );
    stroke(
        shape,
        vec![
            [near + length, far_y],
            [near, far_y],
            [near, far_y - length],
        ],
    )
}

// --- Icons ---------------------------------------------------------------------------------

/// Line icons on a 16 pt grid with a 1.5 pt stroke, in their text role's colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Icon {
    Play,
    Pause,
    Download,
    Close,
    ChevronDown,
    ChevronRight,
    Star,
    StarFilled,
    Folder,
    Shield,
    Refresh,
}

pub(crate) fn icon(kind: Icon, ink: Color) -> El {
    icon_sized(kind, 16.0, ink)
}

pub(crate) fn icon_sized(kind: Icon, size: f32, ink: Color) -> El {
    let stroke = 1.5;
    let k = size / 16.0;
    let p = |x: f32, y: f32| [x * k, y * k];
    let line = |s: Shape, a: [f32; 2], b: [f32; 2]| s.line(a, b, stroke, LineCap::Round, ink);
    let poly = |s: Shape, points: &[[f32; 2]]| {
        s.stroke(
            points.iter().map(|q| p(q[0], q[1])).collect::<Vec<_>>(),
            stroke,
            ink,
        )
    };
    let shape = match kind {
        Icon::Play => Shape::new().fill(vec![p(5.0, 3.0), p(13.0, 8.0), p(5.0, 13.0)], ink),
        Icon::Pause => Shape::new()
            .rect([4.0 * k, 3.0 * k, 2.5 * k, 10.0 * k], ink)
            .rect([9.5 * k, 3.0 * k, 2.5 * k, 10.0 * k], ink),
        Icon::Download => {
            let s = line(Shape::new(), p(8.0, 2.0), p(8.0, 10.0));
            let s = poly(s, &[[5.0, 7.0], [8.0, 10.0], [11.0, 7.0]]);
            poly(s, &[[2.5, 10.5], [2.5, 13.5], [13.5, 13.5], [13.5, 10.5]])
        }
        Icon::Close => line(
            line(Shape::new(), p(4.0, 4.0), p(12.0, 12.0)),
            p(12.0, 4.0),
            p(4.0, 12.0),
        ),
        Icon::ChevronDown => poly(Shape::new(), &[[4.0, 6.0], [8.0, 10.0], [12.0, 6.0]]),
        Icon::ChevronRight => poly(Shape::new(), &[[6.0, 4.0], [10.0, 8.0], [6.0, 12.0]]),
        Icon::Star | Icon::StarFilled => {
            let points: Vec<[f32; 2]> = (0..=10)
                .map(|i| {
                    let r = if i % 2 == 0 { 6.5 } else { 2.8 };
                    let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                    p(8.0 + a.cos() * r, 8.6 + a.sin() * r)
                })
                .collect();
            if kind == Icon::StarFilled {
                Shape::new().fill(points, ink)
            } else {
                Shape::new().stroke(points, 1.25, ink)
            }
        }
        Icon::Folder => poly(
            Shape::new(),
            &[
                [2.0, 4.0],
                [6.0, 4.0],
                [7.5, 5.5],
                [14.0, 5.5],
                [14.0, 12.5],
                [2.0, 12.5],
                [2.0, 4.0],
            ],
        ),
        Icon::Shield => poly(
            Shape::new(),
            &[
                [8.0, 2.0],
                [13.0, 4.0],
                [13.0, 8.0],
                [8.0, 14.0],
                [3.0, 8.0],
                [3.0, 4.0],
                [8.0, 2.0],
            ],
        ),
        Icon::Refresh => {
            let s = Shape::new().stroke(arc([8.0 * k, 8.0 * k], 5.0 * k, -0.4, 4.6), stroke, ink);
            poly(s, &[[13.5, 3.0], [13.0, 6.2], [10.0, 5.6]])
        }
    };
    canvas(shape).size(size, size)
}

// --- Buttons -------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Emphasis {
    /// Brass with ink text: the one action a screen is for.
    Primary,
    /// Ink with a hairline.
    Secondary,
    /// Text only, for links inside prose and drawer headers.
    Quiet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Size {
    Small,
    Regular,
}

fn colors(emphasis: Emphasis) -> (Color, Color, Color, Color) {
    match emphasis {
        Emphasis::Primary => (
            tokens::BRASS_400.color(),
            tokens::BRASS_300.color(),
            tokens::BRASS_500.color(),
            tokens::INK_950.color(),
        ),
        Emphasis::Secondary => (
            tokens::INK_850.color(),
            tokens::INK_800.color(),
            tokens::INK_700.color(),
            tokens::VELLUM_100.color(),
        ),
        Emphasis::Quiet => (
            Color::TRANSPARENT,
            tokens::VELLUM_100.color().alpha(0.06),
            tokens::VELLUM_100.color().alpha(0.1),
            tokens::VELLUM_100.color(),
        ),
    }
}

/// A button: a label, optionally led by an icon. Press scales it 2 % down; nothing bounces.
pub(crate) fn button(key: &'static str, label: &'static str, emphasis: Emphasis, size: Size) -> El {
    button_with(key, label, None, emphasis, size)
}

pub(crate) fn button_with(
    key: &'static str,
    label: &'static str,
    glyph: Option<Icon>,
    emphasis: Emphasis,
    size: Size,
) -> El {
    let (fill, hover, press, ink) = colors(emphasis);
    let height = match size {
        Size::Small => space::BUTTON_SMALL,
        Size::Regular => space::BUTTON,
    };
    let mut button = row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .h(height)
        .px(if emphasis == Emphasis::Quiet {
            10.0
        } else {
            16.0
        })
        .gap(8.0)
        .radius(radius::CONTROL)
        .center()
        .fill(fill)
        .hover_fill(hover)
        .press_fill(press)
        .press_scale(0.98)
        .focus_ring(2.0, 2.0, tokens::BRASS_300.color())
        .motion(tokens::motion::STATE_CHANGE);
    if emphasis == Emphasis::Secondary {
        button = button
            .border(1.0, tokens::hairline())
            .hover_border(tokens::VELLUM_100.color().alpha(0.18));
    }
    if let Some(glyph) = glyph {
        button = button.child(icon(glyph, ink));
    }
    button.child(text(label).font(type_::LABEL).color(ink))
}

/// A disabled button keeps its place and its label; the reason is written beside it.
pub(crate) fn button_disabled(key: &'static str, label: &'static str, size: Size) -> El {
    let height = match size {
        Size::Small => space::BUTTON_SMALL,
        Size::Regular => space::BUTTON,
    };
    row()
        .key(key)
        .role("button")
        .label(label)
        .disabled(true)
        .h(height)
        .px(16.0)
        .radius(radius::CONTROL)
        .center()
        .fill(tokens::INK_850.color())
        .border(1.0, tokens::hairline())
        .child(
            text(label)
                .font(type_::LABEL)
                .color(tokens::VELLUM_500.color()),
        )
}

/// A square icon button with an accessible name and a tooltip.
pub(crate) fn icon_button(key: &'static str, label: &'static str, glyph: Icon) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .help(label)
        .focusable(true)
        .size(space::BUTTON_SMALL, space::BUTTON_SMALL)
        .radius(radius::CONTROL)
        .center()
        .hover_fill(tokens::VELLUM_100.color().alpha(0.06))
        .press_fill(tokens::VELLUM_100.color().alpha(0.1))
        .focus_ring(2.0, 0.0, tokens::BRASS_300.color())
        .motion(tokens::motion::STATE_CHANGE)
        .child(icon(glyph, tokens::VELLUM_300.color()))
}

/// The Play button: the largest control in the window, brass, with a drawn glyph.
pub(crate) fn play_button(
    key: &'static str,
    label: &'static str,
    glyph: Option<Icon>,
    enabled: bool,
) -> El {
    let ink = if enabled {
        tokens::INK_950.color()
    } else {
        tokens::VELLUM_500.color()
    };
    let mut button = row()
        .key(key)
        .role("button")
        .label(label)
        .w(space::PLAY_W)
        .h(space::PLAY_H)
        .gap(10.0)
        .radius(radius::CONTROL)
        .center();
    if enabled {
        button = button
            .focusable(true)
            .fill(tokens::BRASS_400.color())
            .hover_fill(tokens::BRASS_300.color())
            .press_fill(tokens::BRASS_500.color())
            .press_scale(0.98)
            .border(1.0, tokens::BRASS_300.color().alpha(0.6))
            .focus_ring(2.0, 3.0, tokens::BRASS_300.color())
            .motion(tokens::motion::STATE_CHANGE);
    } else {
        button = button
            .disabled(true)
            .fill(tokens::INK_800.color())
            .border(1.0, tokens::hairline());
    }
    if let Some(glyph) = glyph {
        button = button.child(icon(glyph, ink));
    }
    button.child(text(label).font(type_::PLAY).color(ink))
}

// --- Controls ------------------------------------------------------------------------------

pub(crate) fn switch(key: &'static str, label: &'static str, on: bool) -> El {
    let knob = el()
        .size(16.0, 16.0)
        .radius(8.0)
        .fill(if on {
            tokens::INK_950.color()
        } else {
            tokens::VELLUM_300.color()
        })
        .absolute(if on { 18.0 } else { 2.0 }, 2.0)
        .motion(tokens::motion::STATE_CHANGE);
    el().key(key)
        .role("switch")
        .label(label)
        .checked(on)
        .focusable(true)
        .size(36.0, 20.0)
        .radius(10.0)
        .fill(if on {
            tokens::BRASS_400.color()
        } else {
            tokens::INK_700.color()
        })
        .hover_brightness(1.08)
        .focus_ring(2.0, 2.0, tokens::BRASS_300.color())
        .motion(tokens::motion::STATE_CHANGE)
        .child(knob)
}

/// A segmented choice: options share one track, the chosen one sits on a raised face.
pub(crate) fn segmented(
    key: &'static str,
    label: &'static str,
    options: &[&'static str],
    chosen: usize,
    on_pick: fn(&mut State, usize),
) -> El {
    let mut track = row()
        .key(key)
        .role("radiogroup")
        .label(label)
        .h(space::BUTTON_SMALL)
        .padding(2.0)
        .gap(2.0)
        .radius(radius::CONTROL)
        .fill(tokens::INK_950.color())
        .border(1.0, tokens::hairline());
    for (i, option) in options.iter().enumerate() {
        let on = i == chosen;
        track = track.child(
            row()
                .key(format!("{key}/{i}"))
                .role("radio")
                .label(*option)
                .checked(on)
                .focusable(true)
                .h_full()
                .px(12.0)
                .radius(radius::CONTROL - 2.0)
                .center()
                .fill(if on {
                    tokens::INK_700.color()
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if on {
                    tokens::INK_700.color()
                } else {
                    tokens::INK_800.color()
                })
                .focus_ring(2.0, 0.0, tokens::BRASS_300.color())
                .motion(tokens::motion::STATE_CHANGE)
                .on_press(move |s: &mut State| on_pick(s, i))
                .child(text(*option).font(type_::LABEL).color(if on {
                    tokens::VELLUM_100.color()
                } else {
                    tokens::VELLUM_300.color()
                })),
        );
    }
    track
}

/// A progress bar; the fill springs to its new width.
pub(crate) fn progress(key: &'static str, label: String, fraction: f32, ink: Color) -> El {
    let fraction = fraction.clamp(0.0, 1.0);
    row()
        .key(key)
        .role("progressbar")
        .label(label)
        .range_value(f64::from(fraction * 100.0).round(), 0.0, 100.0)
        .h(4.0)
        .w_full()
        .radius(2.0)
        .clip_rounded(2.0)
        .fill(tokens::INK_700.color())
        .child(
            el().key(format!("{key}/fill"))
                .w_frac(fraction)
                .h_full()
                .fill(ink)
                .motion(tokens::motion::PROGRESS),
        )
}

pub(crate) fn keycap(label: &'static str) -> El {
    row()
        .h(20.0)
        .px(6.0)
        .radius(radius::KEYCAP)
        .fill(tokens::INK_850.color())
        .border(1.0, tokens::VELLUM_100.color().alpha(0.12))
        .center()
        .child(
            text(label)
                .font(type_::META)
                .color(tokens::VELLUM_300.color()),
        )
}

/// Initials in the serif, on a ring: accounts and characters. Never a photo.
pub(crate) fn monogram(initials: &'static str, size: f32) -> El {
    row()
        .size(size, size)
        .radius(size / 2.0)
        .center()
        .fill(tokens::INK_800.color())
        .border(1.0, tokens::BRASS_400.color().alpha(0.55))
        .child(
            text(initials)
                .font(if size >= 40.0 {
                    type_::MONOGRAM
                } else {
                    type_::LABEL
                })
                .color(tokens::VELLUM_100.color()),
        )
}

// --- Surfaces ------------------------------------------------------------------------------

/// A card: one surface step up from the page, a hairline, no shadow.
pub(crate) fn card() -> El {
    col()
        .padding(space::CARD)
        .gap(16.0)
        .radius(radius::CARD)
        .fill(tokens::INK_850.color())
        .border(1.0, tokens::hairline())
}

/// A card's title row: a title and, on the right, whatever the card controls.
pub(crate) fn card_title(title: &'static str) -> El {
    row()
        .h(24.0)
        .gap(8.0)
        .center_y()
        .child(
            text(title)
                .font(type_::TITLE)
                .color(tokens::VELLUM_100.color()),
        )
        .child(spacer())
}

/// A setting: what it is and what it does on the left, its control on the right.
pub(crate) fn setting(title: &'static str, detail: &'static str, control: El) -> El {
    setting_styled(title, detail, type_::BODY_SM, control)
}

/// A setting whose detail is a path, set in mono.
pub(crate) fn setting_path(title: &'static str, path: &'static str, control: El) -> El {
    setting_styled(title, path, type_::META, control)
}

fn setting_styled(
    title: &'static str,
    detail: &'static str,
    style: rune::TextStyle,
    control: El,
) -> El {
    row()
        .gap(24.0)
        .py(4.0)
        .center_y()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(title)
                        .font(type_::LABEL)
                        .color(tokens::VELLUM_100.color()),
                )
                .child(
                    text(detail)
                        .wrap()
                        .font(style)
                        .color(tokens::VELLUM_300.color()),
                ),
        )
        .child(control)
}

pub(crate) fn rule() -> El {
    el().h(1.0).w_full().fill(tokens::hairline())
}

/// The quiet tag every sample value carries.
/// On a narrow window it keeps only its mark; the words stay in its name and tooltip.
pub(crate) fn sample_tag(compact: bool) -> El {
    let tag = row()
        .key("sample-tag")
        .role("note")
        .label("Sample data")
        .gap(6.0)
        .center_y()
        .help("Sample data: worlds, news, sizes and progress are made up. Nothing is downloaded and Play does not start the game.")
        .child(mark(Mark::Pending, 12.0));
    if compact {
        tag
    } else {
        tag.child(
            text("Sample data")
                .font(type_::META)
                .color(tokens::VELLUM_500.color()),
        )
    }
}

/// A label and a figure on one line; figures in mono with tabular digits.
pub(crate) fn fact(label: &'static str, value: String) -> El {
    fact_styled(label, value, type_::META)
}

/// A label and a value in words, which stay in the interface face.
pub(crate) fn fact_words(label: &'static str, value: &'static str) -> El {
    fact_styled(label, value.to_owned(), type_::BODY_SM)
}

fn fact_styled(label: &'static str, value: String, style: rune::TextStyle) -> El {
    row()
        .h(28.0)
        .gap(16.0)
        .center_y()
        .child(
            text(label)
                .font(type_::BODY_SM)
                .color(tokens::VELLUM_300.color()),
        )
        .child(spacer())
        .child(
            text(value)
                .font(style)
                .color(tokens::VELLUM_100.color())
                .truncate(),
        )
}
