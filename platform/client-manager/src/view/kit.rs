//! What every page is made of: the colours and type of DESIGN.md and the controls built on them.
#![expect(
    clippy::unreadable_literal,
    reason = "0xRRGGBB colours read as design tools write them"
)]
use crate::{
    app::{Action, HISTORY, Picture, State, request},
    control::Event,
    progress, server,
};
use rune::{
    Color, El, Family, LineCap, Path, ScrollSpec, Shape, StrokeStyle, SurfaceFit, TextStyle,
    canvas_with, col, el, row, text,
};
use std::f32::consts::TAU;

pub(super) const INK_950: u32 = 0x090B0B;
pub(super) const INK_900: u32 = 0x0F1212;
pub(super) const INK_850: u32 = 0x151919;
pub(super) const INK_800: u32 = 0x1C2121;
pub(super) const INK_700: u32 = 0x283030;
pub(super) const VELLUM_100: u32 = 0xEEE7D7;
pub(super) const VELLUM_300: u32 = 0xB9B2A2;
pub(super) const VELLUM_500: u32 = 0x918C80;
pub(super) const BRASS_300: u32 = 0xE4C07F;
pub(super) const BRASS_400: u32 = 0xD4A95F;
const BRASS_500: u32 = 0xB78D49;
pub(super) const VERDIGRIS: u32 = 0x62B6A0;
pub(super) const LACRE: u32 = 0xE27D6E;

/// Between cards, and between the parts of a card.
pub(super) const GAP: f32 = 12.;
/// Inside a card.
pub(super) const PAD: f32 = 16.;
/// A button, or one part of a segmented control.
pub(super) const CONTROL: f32 = 32.;
/// The side column beside a page's main pane: lists, details and checks.
pub(super) const SIDE: f32 = 360.;

pub(super) fn c(rgb: u32) -> Color {
    Color::srgb(rgb)
}
/// The lines that separate surfaces.
pub(super) fn hairline() -> Color {
    c(VELLUM_100).alpha(0.09)
}

const SERIF: Family = Family::Named("Newsreader");
pub(super) const CAPTION: TextStyle = TextStyle::new(12., 500.).lh(16.);

fn styled(value: impl Into<String>, style: TextStyle, ink: u32) -> El {
    text(value.into()).font(style).color(c(ink))
}
pub(super) fn wordmark(value: &str) -> El {
    styled(
        value,
        TextStyle::new(22., 500.).lh(24.).family(SERIF),
        VELLUM_100,
    )
}
/// The title of a page or a dialog.
pub(super) fn headline(value: impl Into<String>) -> El {
    styled(
        value,
        TextStyle::new(24., 400.).lh(28.).family(SERIF),
        VELLUM_100,
    )
    .role("heading")
    .level(1)
}
/// The title of a card.
pub(super) fn title(value: impl Into<String>) -> El {
    styled(value, TextStyle::new(15., 600.).lh(20.), VELLUM_100)
}
pub(super) fn nav(value: &str, ink: u32) -> El {
    styled(value, TextStyle::new(14., 500.).lh(20.), ink)
}
pub(super) fn body(value: impl Into<String>, ink: u32) -> El {
    styled(value, TextStyle::new(13., 400.).lh(20.), ink)
}
pub(super) fn label(value: impl Into<String>, ink: u32) -> El {
    styled(value, TextStyle::new(13., 500.).lh(16.), ink)
}
pub(super) fn caption(value: impl Into<String>, ink: u32) -> El {
    styled(value, CAPTION, ink)
}
/// Anything measured or copied.
pub(super) fn meta(value: impl Into<String>, ink: u32) -> El {
    let style = TextStyle::new(12., 400.).lh(16.).mono();
    styled(value, style.features("'tnum' 1"), ink)
}

/// DESIGN.md's status marks: the shape says it, the colour only helps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mark {
    /// Running, connected, in the world.
    Good,
    /// A person has it, or it waits for one.
    Person,
    /// On its way, or nobody knows.
    Unknown,
    /// Not running.
    Off,
    /// Broken.
    Bad,
}

pub(super) fn draw_mark(shape: Shape, mark: Mark, [x, y]: [f32; 2], radius: f32) -> Shape {
    const WIDTH: f32 = 1.5;
    let ring = Path::arc([x, y], radius, 0., TAU).close();
    let ringed = |shape: Shape, ink| shape.stroke_path(&ring, WIDTH, LineCap::Butt, c(ink));
    let filled = |shape: Shape, ink| {
        let r = radius * 0.45;
        shape.rounded_rect([x - r, y - r, 2. * r, 2. * r], r, c(ink))
    };
    let across = |shape: Shape, [dx, dy]: [f32; 2], ink| {
        let ends = ([x - dx, y - dy], [x + dx, y + dy]);
        shape.line(ends.0, ends.1, WIDTH, LineCap::Round, c(ink))
    };
    let half = radius * 0.4;
    match mark {
        Mark::Good => filled(ringed(shape, VERDIGRIS), VERDIGRIS),
        Mark::Person => filled(ringed(shape, VELLUM_300), BRASS_400),
        Mark::Unknown => {
            // Eight dashes, so the ring closes evenly at every size.
            let dash = TAU * radius / 16.;
            let dashes = StrokeStyle::new().with_dash_array([dash, dash]);
            shape.stroke_path_styled(&ring, WIDTH, &dashes, c(VELLUM_300))
        }
        Mark::Off => across(ringed(shape, VELLUM_500), [half, 0.], VELLUM_500),
        Mark::Bad => {
            let crossed = across(ringed(shape, LACRE), [half, half], LACRE);
            across(crossed, [half, -half], LACRE)
        }
    }
}

pub(super) fn mark(mark: Mark) -> El {
    const SIZE: f32 = 12.;
    canvas_with(move |[w, h], _| draw_mark(Shape::new(), mark, [w / 2., h / 2.], w / 2. - 1.))
        .size(SIZE, SIZE)
        .a11y_hidden()
}

/// A serif initial inside the design system's brass-ringed monogram.
pub(super) fn monogram(letter: &str) -> El {
    el().size(28., 28.)
        .center()
        .radius(14.)
        .fill(c(INK_800))
        .border(1., c(BRASS_400).alpha(0.72))
        .a11y_hidden()
        .child(styled(
            letter.to_owned(),
            TextStyle::new(15., 500.).lh(18.).family(SERIF),
            VELLUM_100,
        ))
}

/// A page title with the small brass rule that marks every section.
pub(super) fn page_header(title: &str, summary: &str) -> El {
    row()
        .w_full()
        .min_h(CONTROL)
        .gap(12.)
        .center_y()
        .child(el().w(3.).h(22.).radius(1.5).fill(c(BRASS_500)))
        .child(headline(title))
        .child(label(summary.to_owned(), VELLUM_300))
}

/// One measured figure, label over monospaced value.
pub(super) fn statistic(name: &str, value: impl Into<String>) -> El {
    col()
        .grow(1.)
        .min_w(0.)
        .gap(2.)
        .child(caption(name, VELLUM_500))
        .child(meta(value, VELLUM_100))
}

pub(super) fn card() -> El {
    col()
        .fill(c(INK_850))
        .border(1., hairline())
        .radius(8.)
        .padding(PAD)
        .gap(GAP)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Look {
    /// The one brass button of a screen.
    Primary,
    Plain,
    /// Without a surface of its own.
    Quiet,
}

/// A button. One that cannot be pressed keeps its place and explains itself.
pub(super) fn button(
    key: impl Into<String>,
    name: &str,
    look: Look,
    why_not: Option<&str>,
    press: impl Fn(&mut State) + 'static,
) -> El {
    let base = row()
        .key(key.into())
        .role("button")
        .label(name)
        .h(CONTROL)
        .px(12.)
        .radius(6.)
        .center();
    if let Some(why) = why_not {
        return base
            .disabled(true)
            .description(why)
            .help(why)
            .fill(c(INK_800))
            .child(label(name, VELLUM_500));
    }
    let base = base.focusable(true).press_scale(0.985).on_press(press);
    match look {
        Look::Primary => base
            .fill(c(BRASS_400))
            .hover_fill(c(BRASS_300))
            .press_fill(c(BRASS_500))
            .child(label(name, INK_950)),
        Look::Plain => base
            .fill(c(INK_800))
            .border(1., hairline())
            .hover_fill(c(INK_700))
            .press_fill(c(INK_700))
            .child(label(name, VELLUM_100)),
        Look::Quiet => base
            .hover_fill(c(INK_800))
            .press_fill(c(INK_700))
            .child(label(name, VELLUM_100)),
    }
}

/// A button for an action. It waits while something else is done to the same client or service.
pub(super) fn act(
    s: &State,
    key: impl Into<String>,
    name: &str,
    look: Look,
    why_not: Option<&str>,
    action: Action,
) -> El {
    let busy = s
        .is_busy(&action)
        .then_some("Wait until the last action ends");
    button(key, name, look, why_not.or(busy), move |s| {
        request(s, action.clone());
    })
}

/// Whether a switch is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Switch {
    On,
    Off,
}

/// A setting that is either on or off, kept in sight as a chip.
pub(super) fn toggle(
    key: &str,
    name: &str,
    state: Switch,
    press: impl Fn(&mut State) + 'static,
) -> El {
    let is_on = state == Switch::On;
    let face = row()
        .key(key)
        .role("checkbox")
        .label(name)
        .checked(is_on)
        .focusable(true)
        .h(CONTROL - 4.)
        .px(10.)
        .radius(4.)
        .border(1., hairline())
        .center()
        .on_press(press);
    if is_on {
        face.fill(c(INK_700)).child(label(name, VELLUM_100))
    } else {
        face.fill(c(INK_850))
            .hover_fill(c(INK_800))
            .child(label(name, VELLUM_300))
    }
}

/// One choice out of a few that are always in sight: a key, a name and what it stands for.
pub(super) fn segments<T: Copy + PartialEq + 'static>(
    name: &str,
    choices: &[(&str, &str, T)],
    chosen: T,
    choose: fn(&mut State, T),
) -> El {
    let choice = |&(key, name, value): &(&str, &str, T)| {
        let is_on = value == chosen;
        let face = row()
            .key(key)
            .role("radio")
            .label(name)
            .checked(is_on)
            .focusable(true)
            .h(CONTROL - 4.)
            .px(10.)
            .radius(4.)
            .center()
            .on_press(move |s: &mut State| choose(s, value));
        if is_on {
            face.fill(c(INK_700)).child(label(name, VELLUM_100))
        } else {
            face.hover_fill(c(INK_800)).child(label(name, VELLUM_300))
        }
    };
    row()
        .role("radiogroup")
        .label(name)
        .focus_group()
        .h(CONTROL)
        .padding(2.)
        .gap(2.)
        .radius(6.)
        .fill(c(INK_950))
        .children(choices.iter().map(choice))
}

/// A list to choose one row from.
pub(super) fn choices(name: &str) -> El {
    card()
        .role("listbox")
        .label(name)
        .focus_group()
        .min_h(0.)
        .padding(8.)
        .gap(2.)
}

/// A row of such a list.
pub(super) fn choice(
    key: String,
    name: String,
    height: f32,
    choose: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .key(key)
        .role("option")
        .label(name)
        .checked(false)
        .focusable(true)
        .w_full()
        .h(height)
        .px(10.)
        .gap(GAP)
        .center_y()
        .radius(6.)
        .hover_fill(c(INK_800))
        .press_fill(c(INK_700))
        .on_press(choose)
}

/// The row that is open.
pub(super) fn chosen(choice: El) -> El {
    let rule = el()
        .pin(Some(0.), Some(10.), None, Some(10.))
        .w(2.)
        .fill(c(BRASS_400));
    choice.checked(true).fill(c(INK_800)).child(rule)
}

/// Something known about a client, a player or a service.
pub(super) fn fact(name: &str, value: El) -> El {
    row()
        .w_full()
        .gap(GAP)
        .center_y()
        .child(row().w(84.).child(caption(name, VELLUM_500)))
        .child(row().grow(1.).min_w(0.).gap(8.).center_y().child(value))
}

/// What a page or a card says when it has nothing to show.
pub(super) fn empty(sign: Mark, what: &str, next: &str) -> El {
    col()
        .grow(1.)
        .w_full()
        .min_h(0.)
        .center()
        .gap(8.)
        .child(
            row()
                .gap(8.)
                .center_y()
                .child(mark(sign))
                .child(title(what)),
        )
        .child(
            body(next, VELLUM_300)
                .max_w(440.)
                .wrap()
                .align(rune::Align::Center),
        )
}

/// A measured value over the last minutes, newest at the right edge. `top` is the least that
/// fills the height.
#[expect(
    clippy::cast_precision_loss,
    reason = "seconds of history, far below 2^23"
)]
pub(super) fn graph(values: Vec<f32>, top: f32, height: f32) -> El {
    canvas_with(move |[w, h], _| {
        let top = values.iter().copied().fold(top, f32::max);
        // The first minute fills the width; from then on the scale grows up to all of it.
        let step = w / (values.len().clamp(60, HISTORY) - 1) as f32;
        let start = w - step * values.len().saturating_sub(1) as f32;
        let points: Vec<[f32; 2]> = values
            .iter()
            .enumerate()
            .map(|(at, value)| {
                let y = h - 1. - (value.max(0.) / top) * (h - 3.);
                [start + step * at as f32, y]
            })
            .collect();
        let base = Shape::new().line([0., h - 0.5], [w, h - 0.5], 1., LineCap::Butt, hairline());
        if points.len() < 2 {
            return base;
        }
        let mut area = points.clone();
        area.extend([[w, h], [start, h]]);
        base.fill(area, c(VELLUM_100).alpha(0.06))
            .stroke(points, 1.5, c(VELLUM_300))
    })
    .w_full()
    .h(height)
    .a11y_hidden()
}

/// How much a line of a log matters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tone {
    Plain,
    News,
    /// A person took a client.
    Person,
    Bad,
}

pub(super) struct Entry {
    /// Unknown when the program does not write the time.
    pub at_ms: Option<u64>,
    pub source: Option<String>,
    pub text: String,
    pub tone: Tone,
}

impl Entry {
    pub(super) fn event(event: &Event) -> Self {
        let text = &event.event;
        let tone = if text.contains("(stopped)") {
            Tone::Bad
        } else if text.starts_with("Human") {
            Tone::Person
        } else if ["after launch", ": ", "the client", "Launched"]
            .iter()
            .any(|news| text.contains(news))
        {
            Tone::News
        } else {
            Tone::Plain
        };
        Self {
            at_ms: Some(event.at_ms),
            source: None,
            text: text.clone(),
            tone,
        }
    }

    /// Says who wrote it, where several logs are shown together.
    pub(super) fn by(self, source: impl Into<String>) -> Self {
        Self {
            source: Some(source.into()),
            ..self
        }
    }

    /// A line of a client's own log, of the gateway's or of Caddy's.
    pub(super) fn program(line: &progress::Line) -> Self {
        Self {
            at_ms: line.at_ms,
            source: None,
            text: line.text.clone(),
            tone: match line.level.as_str() {
                "Error" => Tone::Bad,
                "Warning" | "WARNING" => Tone::News,
                _ => Tone::Plain,
            },
        }
    }

    pub(super) fn server(line: &server::Line) -> Self {
        const BAD: [&str; 6] = [
            "error",
            "fatal",
            "panic",
            "desync",
            "movement-held",
            "overrun:",
        ];
        let low = line.text.to_lowercase();
        Self {
            at_ms: Some(line.at_ms),
            source: None,
            // One server for everyone: the client is what the line is about.
            text: match (line.client, line.port) {
                (Some(slot), _) => format!("Client {slot}: {}", line.text),
                (None, Some(port)) => format!("Port {port}: {}", line.text),
                (None, None) => line.text.clone(),
            },
            tone: if BAD.iter().any(|bad| low.contains(bad)) {
                Tone::Bad
            } else if line.port.is_some() {
                Tone::News
            } else {
                Tone::Plain
            },
        }
    }

    fn row(self, time: Option<El>) -> El {
        let (sign, ink) = match self.tone {
            Tone::Plain => (None, VELLUM_300),
            Tone::News => (None, VELLUM_100),
            Tone::Person => (Some(Mark::Person), VELLUM_100),
            Tone::Bad => (Some(Mark::Bad), LACRE),
        };
        row()
            .w_full()
            .gap(8.)
            .py(4.)
            .items_start()
            .children(time)
            .child(row().w(12.).h(20.).center_y().children(sign.map(mark)))
            .children(self.source.map(|source| {
                let source = caption(source, VELLUM_500);
                row().w(56.).h(20.).center_y().child(source)
            }))
            .child(
                col()
                    .grow(1.)
                    .min_w(0.)
                    .child(body(self.text, ink).max_lines(3).selectable(true)),
            )
    }
}

/// The lines of a log, newest first. `nothing` says why there are none.
pub(super) fn log(key: &str, nothing: &str, entries: Vec<Entry>) -> El {
    let list = col().key(key).w_full().grow(1.).min_h(0.);
    if entries.is_empty() {
        return list.child(body(nothing, VELLUM_300).wrap());
    }
    // The gateway does not write when, so its log needs no room for it.
    let is_timed = entries.iter().any(|entry| entry.at_ms.is_some());
    let rows = entries.into_iter().map(|entry| {
        let at = entry.at_ms.map(|at| meta(clock(at), VELLUM_500));
        let time = is_timed.then(|| row().w(60.).h(20.).center_y().children(at));
        entry.row(time)
    });
    list.children(rows).scroll(ScrollSpec::default())
}

/// A saved picture that opens in its own window, with the time it was taken.
pub(super) fn capture(s: &State, path: &std::path::Path, width: f32) -> El {
    let taken = path
        .file_stem()
        .and_then(|name| name.to_str()?.parse().ok())
        .map_or_else(|| "Unknown time".into(), |at| day_and_time(at, s.now()));
    let picture = match s.pictures.get(path) {
        Some(Picture::Ready(pixels)) => el().pixels_fit(pixels, SurfaceFit::Fit).w_full().h_full(),
        Some(Picture::Unreadable) => caption("This picture cannot be read", LACRE),
        Some(Picture::Reading) | None => caption("Reading the picture", VELLUM_500),
    };
    let file = path.to_owned();
    col()
        .key(format!("capture-{}", path.display()))
        .role("button")
        .label(format!("Open the picture from {taken}"))
        .focusable(true)
        .gap(4.)
        .w(width)
        .child(
            col()
                .w_full()
                .h(width * 9. / 16.)
                .center()
                .radius(4.)
                .clip_rounded(4.)
                .fill(c(INK_950))
                .child(picture),
        )
        .child(meta(taken, VELLUM_300))
        .on_press(move |s: &mut State| request(s, Action::Open(file.clone())))
}

pub(super) fn amount(x: Option<f64>) -> String {
    match x {
        None => "–".into(),
        Some(x) if x >= 100. => format!("{x:.0}"),
        Some(x) => format!("{x:.1}"),
    }
}
pub(super) fn percent(x: Option<f64>) -> String {
    x.map_or_else(|| "–".into(), |x| format!("{}%", amount(Some(x))))
}
/// MiB as a person reads them.
pub(super) fn memory(mib: Option<f64>) -> String {
    match mib {
        None => "–".into(),
        Some(mib) if mib < 1000. => format!("{mib:.0} MB"),
        Some(mib) => format!("{} GB", amount(Some(mib / 1024.))),
    }
}
pub(super) fn duration(seconds: u64) -> String {
    match seconds {
        0..60 => format!("{seconds} s"),
        60..3600 => format!("{} min", seconds / 60),
        _ => format!("{} h {} min", seconds / 3600, seconds / 60 % 60),
    }
}
/// How long ago something happened, with what comes many times per second as now.
pub(super) fn ago(at_ms: u64, now: u64) -> String {
    match now.saturating_sub(at_ms) / 1000 {
        0..2 => "now".into(),
        seconds => format!("{} ago", duration(seconds)),
    }
}
/// World coordinates as the server's log writes them.
pub(super) fn point([x, y]: [f32; 2]) -> String {
    format!("{x:.1}, {y:.1}")
}

/// Local day and time.
#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
fn local(at_ms: u64) -> Option<windows::Win32::Foundation::SYSTEMTIME> {
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let ticks = (at_ms + 11_644_473_600_000) * 10_000;
    let file = windows::Win32::Foundation::FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let (mut utc, mut time) = Default::default();
    // SAFETY: plain conversions between values on this stack.
    unsafe {
        FileTimeToSystemTime(&raw const file, &raw mut utc).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &raw const utc, &raw mut time).ok()?;
    }
    Some(time)
}
pub(super) fn clock(at_ms: u64) -> String {
    local(at_ms).map_or_else(
        || "--:--:--".into(),
        |t| format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond),
    )
}
pub(super) fn day_and_time(at_ms: u64, now: u64) -> String {
    let Some(t) = local(at_ms) else {
        return "Unknown time".into();
    };
    let time = format!("{:02}:{:02}", t.wHour, t.wMinute);
    match local(now) {
        Some(now) if (now.wYear, now.wMonth, now.wDay) == (t.wYear, t.wMonth, t.wDay) => {
            format!("Today {time}")
        }
        _ => format!("{}-{:02}-{:02} {time}", t.wYear, t.wMonth, t.wDay),
    }
}

#[test]
fn values_read_naturally() {
    assert_eq!(amount(None), "–");
    assert_eq!(percent(Some(7.66)), "7.7%");
    assert_eq!(percent(Some(120.4)), "120%");
    assert_eq!(memory(Some(212.4)), "212 MB");
    assert_eq!(memory(Some(6451.)), "6.3 GB");
    assert_eq!(duration(59), "59 s");
    assert_eq!(duration(3725), "1 h 2 min");
    assert_eq!(ago(5000, 5900), "now");
    assert_eq!(ago(5000, 17_900), "12 s ago");
}

#[test]
fn a_line_says_how_much_it_matters() {
    let tone = |text: &str| {
        let event = Event {
            at_ms: 0,
            client: crate::client::SLOTS[0],
            event: text.into(),
        };
        Entry::event(&event).tone
    };
    assert_eq!(tone("scout: Walk (stopped) the window is gone"), Tone::Bad);
    assert_eq!(tone("Human took control. Agents are blocked"), Tone::Person);
    assert_eq!(tone("In the world, 48.2 s after launch"), Tone::News);
    assert_eq!(tone("Screenshot saved"), Tone::Plain);
}
