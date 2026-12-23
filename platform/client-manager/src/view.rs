//! The window. Colors follow the game: warm near-black, parchment, old gold for people and
//! azoth blue for agents, so who holds a client reads at a glance.
#![expect(
    clippy::unreadable_literal,
    reason = "0xRRGGBB colours read as design tools write them"
)]
#![expect(
    clippy::fn_params_excessive_bools,
    reason = "private drawing helpers, called where the flags are named"
)]
use crate::{
    Action, HISTORY, Run, Scope, State, Tab,
    client::{SLOTS, Slot},
    control::{Event, Holder, Owner, now_ms},
    dispatch, index,
    metrics::{Client, Usage},
    open_sessions,
    progress::{Line, Stage},
    select, select_run, server,
};
use rune::{
    Color, Cx, El, Family, LineCap, ScrollSpec, Shape, ShapeGradient, SurfaceFit, TextStyle,
    canvas_with, col, el, row, spacer, text,
};
use std::sync::atomic::Ordering::Relaxed;

const INK: u32 = 0x100e0a;
const PANEL: u32 = 0x1a1711;
const RAISED: u32 = 0x2c261b;
const HOVER: u32 = 0x3d3525;
const LINE: u32 = 0x352e21;
const PAPER: u32 = 0xf0e6cf;
const MUTED: u32 = 0xa89a7f;
const FAINT: u32 = 0x6f654f;
const GOLD: u32 = 0xd6ae66;
const AZOTH: u32 = 0x62c4dc;
const MOSS: u32 = 0x9cba72;
const EMBER: u32 = 0xe88263;
pub(super) const TITLE_HEIGHT: f32 = 44.;

fn c(rgb: u32) -> Color {
    Color::srgb(rgb)
}
fn label(value: impl Into<String>, size: f32, color: u32) -> El {
    text(value.into())
        .font(TextStyle::new(size, 500.))
        .color(c(color))
}
fn title(value: impl Into<String>, size: f32) -> El {
    text(value.into())
        .font(TextStyle::new(size, 500.).family(Family::Named("Newsreader")))
        .color(c(PAPER))
}
/// The diamond from the game's emblem, used as the status mark.
fn diamond(size: f32, color: u32, filled: bool) -> El {
    canvas_with(move |[w, h], _| {
        let points = vec![[w / 2., 0.], [w, h / 2.], [w / 2., h], [0., h / 2.]];
        if filled {
            return Shape::new().fill(points, c(color));
        }
        let ring = vec![
            [w / 2., 1.],
            [w - 1., h / 2.],
            [w / 2., h - 1.],
            [1., h / 2.],
            [w / 2., 1.],
        ];
        Shape::new().stroke(ring, 1.4, c(color))
    })
    .size(size, size)
}

fn panel() -> El {
    col().fill(c(PANEL)).border(1., c(LINE)).radius(6.)
}

fn press(key: impl rune::IntoMemoKey, name: &str, primary: bool, enabled: bool) -> El {
    let base = row()
        .key(key)
        .role("button")
        .label(name)
        .h(28.)
        .px(11.)
        .radius(4.)
        .center();
    if !enabled {
        return base.fill(c(RAISED)).child(label(name, 12.5, FAINT));
    }
    let (fill, hover, ink) = if primary {
        (GOLD, 0xe8c88c, 0x1a150c)
    } else {
        (RAISED, HOVER, PAPER)
    };
    base.focusable(true)
        .focus_ring(2., 2., c(GOLD))
        .fill(c(fill))
        .hover_fill(c(hover))
        .child(label(name, 12.5, ink))
}
fn button(s: &State, key: String, name: &str, primary: bool, action: Action) -> El {
    let enabled = !s.busy.contains(&action.slot()) || matches!(action, Action::TakeOver(_));
    press(key, name, primary, enabled).on_press(move |s: &mut State| dispatch(s, action.clone()))
}

fn amount(x: Option<f64>) -> String {
    match x {
        None => "–".into(),
        Some(x) if x >= 100. => format!("{x:.0}"),
        Some(x) => format!("{x:.1}"),
    }
}
fn gib(x: Option<f64>) -> Option<f64> {
    x.map(|x| x / 1024.)
}
fn duration(seconds: u64) -> String {
    match seconds {
        0..60 => format!("{seconds} s"),
        60..3600 => format!("{} min", seconds / 60),
        _ => format!("{} h {} min", seconds / 3600, seconds / 60 % 60),
    }
}

/// A filled line over the last `HISTORY` seconds, newest at the right edge. `top` is the least full scale.
#[expect(
    clippy::cast_precision_loss,
    reason = "counts and times shown to a person; far below 2^23"
)]
fn graph(values: Vec<f32>, top: f32, height: f32, color: u32) -> El {
    canvas_with(move |[w, h], _| {
        let top = values.iter().copied().fold(top, f32::max);
        let step = w / (HISTORY - 1) as f32;
        let start = w - step * values.len().saturating_sub(1) as f32;
        let points: Vec<[f32; 2]> = values
            .iter()
            .enumerate()
            .map(|(i, v)| {
                [
                    start + step * i as f32,
                    h - 1. - (v.max(0.) / top) * (h - 3.),
                ]
            })
            .collect();
        let base = Shape::new().line([0., h - 0.5], [w, h - 0.5], 1., LineCap::Butt, c(LINE));
        if points.len() < 2 {
            return base;
        }
        let mut area = points.clone();
        area.extend([[w, h], [start, h]]);
        base.fill_gradient(
            area,
            ShapeGradient::vertical(c(color).alpha(0.32), c(color).alpha(0.02)),
        )
        .stroke(points, 1.5, c(color))
    })
    .w_full()
    .h(height)
}

fn holder_text(holder: &Holder) -> (String, u32) {
    match holder {
        Holder::Free => ("Free".into(), MOSS),
        Holder::Agent(lease) => (
            match &lease.doing {
                Some(doing) => format!("{}: {doing}", lease.agent),
                None => format!("Held by {}", lease.agent),
            },
            AZOTH,
        ),
        Holder::Human => ("You have it".into(), GOLD),
        Holder::Manual => ("Yours, no agents".into(), GOLD),
    }
}

/// Who has the client, and the probe attached to it.
fn holder_line(client: Option<&Client>) -> (String, u32) {
    let (status, color) = client.map_or(("Not running".into(), FAINT), |x| holder_text(&x.holder));
    // Shown also while a person holds the client, when the holder says nothing about it.
    let status = match client.and_then(|c| c.probe.as_ref()) {
        Some(probe) => format!("{status} · probe {}", probe.label),
        None => status,
    };
    (status, color)
}

fn stage_text(client: &Client) -> String {
    let Some(p) = &client.progress else {
        return "Starting".into();
    };
    match (p.stage, p.moving) {
        (Stage::InWorld, Some(true)) => "Walking".into(),
        (Stage::InWorld, Some(false)) => "Standing still".into(),
        (Stage::InWorld, None) => p.stage.text().into(),
        _ => format!("{}, {}", p.stage.text(), duration(p.stage_seconds)),
    }
}

fn stat(s: &State, client: &Client, at: usize) -> El {
    let u = &client.usage;
    let (name, value, unit, top, color) = [
        ("FPS", client.fps, "", 30., MOSS),
        ("CPU", u.cpu_percent, "%", 25., AZOTH),
        ("GPU", u.gpu_percent, "%", 50., GOLD),
        ("Memory", gib(u.ram_mib), " GB", 10., 0xb99ad0),
    ][at];
    let track = s.tracks[index(client.slot)].iter().map(|v| v[at]).collect();
    let value = if at == 0 {
        value.map_or("–".into(), |v| format!("{v:.0}"))
    } else {
        amount(value)
    };
    let value = if value == "–" { value } else { value + unit };
    col()
        .grow(1.)
        .min_w(0.)
        .gap(3.)
        .child(
            row()
                .w_full()
                .center_y()
                .child(label(name, 11.5, MUTED))
                .child(spacer())
                .child(label(value, 12.5, PAPER)),
        )
        .child(graph(track, top, 20., color))
}

fn disconnected(client: &Client) -> bool {
    client
        .progress
        .as_ref()
        .is_some_and(|p| p.stage == Stage::Disconnected)
}

fn controls(s: &State, client: &Client) -> El {
    let slot = client.slot;
    let key = |name: &str| format!("{name}-{slot}");
    let mut actions = row().w_full().center_y().gap(6.);
    if client.holder == Holder::Human {
        actions = actions.child(button(
            s,
            key("release"),
            "Release to agents",
            true,
            Action::Release(slot),
        ));
    }
    if client.holder != Holder::Manual {
        let name = if client.holder == Holder::Human {
            "Go back in"
        } else {
            "Take control"
        };
        actions = actions.child(button(
            s,
            key("take"),
            name,
            client.holder != Holder::Human && !disconnected(client),
            Action::TakeOver(slot),
        ));
    }
    let lost = disconnected(client);
    if lost && matches!(client.holder, Holder::Free | Holder::Manual) {
        actions = actions.child(button(
            s,
            key("restart"),
            "Relaunch",
            true,
            Action::Restart(slot),
        ));
    }
    let at_menu = client
        .progress
        .as_ref()
        .is_some_and(|p| matches!(p.stage, Stage::Starting | Stage::Title | Stage::Menu));
    if at_menu && client.holder == Holder::Free {
        actions = actions.child(button(
            s,
            key("enter"),
            "Enter world",
            false,
            Action::Enter(slot),
        ));
    }
    actions
        .child(spacer())
        .child(button(
            s,
            key("shot"),
            "Screenshot",
            false,
            Action::Capture(slot),
        ))
        .child(button(s, key("close"), "Close", false, Action::Close(slot)))
}

#[expect(clippy::similar_names, reason = "the names are the domain's words")]
fn card(s: &State, slot: Slot) -> El {
    let client = s.sample.clients.iter().find(|x| x.slot == slot);
    let (status, color) = holder_line(client);
    let shown = s.shown[index(slot)].load(Relaxed);
    let frame = (shown > 0).then(|| &s.frames[index(slot)]);
    let stale = frame.is_some() && now_ms() > shown + 3 * s.interval.load(Relaxed) + 2000;
    let right = match client {
        Some(_) if stale && !s.demo => ("Picture not updating".into(), EMBER),
        Some(client) if disconnected(client) => ("Lost the server".into(), EMBER),
        Some(client)
            if client
                .progress
                .as_ref()
                .is_some_and(|p| p.attention.is_some()) =>
        {
            ("Needs a decision".into(), EMBER)
        }
        Some(client) => (stage_text(client), MUTED),
        None => (String::new(), MUTED),
    };
    let header = row()
        .key(format!("select-{slot}"))
        .role("button")
        .label(format!("Show activity of client {slot}"))
        .focusable(true)
        .focus_ring(2., 2., c(GOLD))
        .w_full()
        .h(24.)
        .center_y()
        .gap(8.)
        .on_press(move |s: &mut State| select(s, slot))
        .child(title(format!("Client {slot}"), 18.))
        .child(diamond(10., color, client.is_some()))
        .child(
            row()
                .grow(1.)
                .min_w(0.)
                .child(label(status, 12.5, color).truncate()),
        )
        .child(label(right.0, 12.5, right.1));
    let picture = match (frame, client) {
        (Some(image), _) => el().pixels_fit(image, SurfaceFit::Fit).w_full().h_full(),
        (None, Some(_)) => label("Waiting for the first picture", 13., MUTED),
        (None, None) => col()
            .center()
            .gap(10.)
            .child(diamond(26., LINE, false))
            .child(
                row()
                    .gap(6.)
                    .child(button(
                        s,
                        format!("start-{slot}"),
                        "Launch for agents",
                        false,
                        Action::Start(slot, Owner::Ai),
                    ))
                    .child(button(
                        s,
                        format!("mine-{slot}"),
                        "Launch for me",
                        false,
                        Action::Start(slot, Owner::Manual),
                    )),
            ),
    };
    let mut body = panel()
        .grow(1.)
        .min_w(0.)
        .min_h(0.)
        .h_full()
        .padding(10.)
        .gap(8.)
        .border(
            1.,
            c(if s.scope == Scope::Client && s.selected == slot {
                GOLD
            } else {
                LINE
            }),
        )
        .child(header)
        .child(
            col()
                .grow(1.)
                .min_h(0.)
                .w_full()
                .center()
                .radius(3.)
                .fill(c(INK))
                .child(picture),
        );
    if let Some(client) = client {
        let mut stats = row().w_full().gap(12.);
        for at in 0..4 {
            stats = stats.child(stat(s, client, at));
        }
        body = body.child(stats).child(controls(s, client));
    }
    body
}

fn meter(s: &State, name: &str, value: String, read: fn(&Usage) -> Option<f64>, color: u32) -> El {
    let values = s
        .system
        .iter()
        .map(|u| read(u).unwrap_or(0.) as f32)
        .collect();
    col()
        .grow(1.)
        .min_w(0.)
        .gap(3.)
        .child(
            row()
                .w_full()
                .child(label(name, 12.5, MUTED))
                .child(spacer())
                .child(label(value, 13., PAPER)),
        )
        .child(graph(values, 100., 34., color))
}

fn resources(s: &State) -> El {
    let u = &s.sample.system;
    let all = &s.sample.manager_and_clients;
    let line = |name: &str, value: String| {
        row()
            .w_full()
            .child(label(name, 12.5, MUTED))
            .child(spacer())
            .child(label(value, 12.5, PAPER))
    };
    panel()
        .w_full()
        .padding(14.)
        .gap(9.)
        .child(title("This computer", 17.))
        .child(
            row()
                .w_full()
                .gap(18.)
                .child(meter(
                    s,
                    "Processor",
                    format!("{}%", amount(u.cpu_percent)),
                    |u| u.cpu_percent,
                    AZOTH,
                ))
                .child(meter(
                    s,
                    "Graphics",
                    format!("{}%", amount(u.gpu_percent)),
                    |u| u.gpu_percent,
                    GOLD,
                )),
        )
        .child(line("Memory", format!("{} GB", amount(gib(u.ram_mib)))))
        .child(line(
            "Graphics memory",
            format!("{} GB", amount(gib(u.vram_mib))),
        ))
        .child(line(
            "This app",
            format!(
                "{}% CPU, {} MB, disk {} MB/s",
                amount(s.sample.manager.cpu_percent),
                s.sample
                    .manager
                    .ram_mib
                    .map_or("—".into(), |v| format!("{v:.0}")),
                amount(
                    s.sample
                        .manager
                        .read_mib_s
                        .zip(s.sample.manager.write_mib_s)
                        .map(|(read, write)| read + write)
                ),
            ),
        ))
        .child(line(
            "Clients and app",
            format!(
                "{}% CPU, {} GB",
                amount(all.cpu_percent),
                amount(gib(all.ram_mib))
            ),
        ))
}

/// Local day, month, hours, minutes and seconds.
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
fn clock(at_ms: u64) -> String {
    local(at_ms).map_or("--:--:--".into(), |t| {
        format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond)
    })
}
fn day_and_time(at_ms: u64) -> String {
    let Some(t) = local(at_ms) else {
        return "Unknown time".into();
    };
    let time = format!("{:02}:{:02}", t.wHour, t.wMinute);
    match local(now_ms()) {
        Some(now) if (now.wYear, now.wMonth, now.wDay) == (t.wYear, t.wMonth, t.wDay) => {
            format!("Today {time}")
        }
        _ => format!("{:02}/{:02} {time}", t.wDay, t.wMonth),
    }
}

/// Who wrote a line when several logs are shown together: always in its own column.
const WHO: f32 = 58.;

fn entry(at_ms: u64, source: Option<(String, u32)>, message: String, mark: u32, ink: u32) -> El {
    row()
        .w_full()
        .gap(9.)
        .py(5.)
        .child(row().w(52.).child(label(clock(at_ms), 11.5, FAINT)))
        .child(col().h(16.).center().child(diamond(7., mark, true)))
        .children(source.map(|(name, color)| row().w(WHO).child(label(name, 12.5, color))))
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .child(label(message, 12.5, ink).max_lines(2)),
        )
}
fn event_entry(event: &Event, named: bool) -> El {
    let text = &event.event;
    let (mark, ink) = if text.contains("(stopped)") {
        (EMBER, PAPER)
    } else if text.starts_with("Human") {
        (GOLD, GOLD)
    } else if text.contains(" after launch") || text.starts_with("Launched") {
        (MOSS, PAPER)
    } else if text.contains(": ") || text.contains("the client") {
        (AZOTH, PAPER)
    } else {
        (FAINT, MUTED)
    };
    entry(
        event.at_ms,
        named.then(|| (format!("Client {}", event.client), GOLD)),
        text.clone(),
        mark,
        ink,
    )
}
fn game_entry(line: &Line, source: Option<Slot>) -> El {
    let (mark, ink) = match line.level.as_str() {
        "Error" => (EMBER, EMBER),
        "Warning" | "WARNING" => (GOLD, MUTED),
        _ => (FAINT, MUTED),
    };
    entry(
        line.at_ms,
        source.map(|slot| (format!("Game {slot}"), PAPER)),
        line.text.clone(),
        mark,
        ink,
    )
}

fn server_entry(line: &server::Line, merged: bool) -> El {
    let low = line.text.to_lowercase();
    let bad = [
        "error",
        "fatal",
        "panic",
        "desync",
        "movement-held",
        "overrun:",
    ];
    let (mark, ink) = if bad.iter().any(|b| low.contains(b)) {
        (EMBER, EMBER)
    } else if line.client.is_some() {
        (AZOTH, PAPER)
    } else {
        (FAINT, MUTED)
    };
    entry(
        line.at_ms,
        merged.then(|| ("Server".into(), AZOTH)),
        // One server for everyone: the client is what the line is about, not another server.
        line.client.map_or_else(
            || line.text.clone(),
            |slot| format!("Client {slot}: {}", line.text),
        ),
        mark,
        ink,
    )
}

fn tab(key: String, name: &str, help: &str, on: bool, set: impl Fn(&mut State) + 'static) -> El {
    row()
        .key(key)
        .role("button")
        .label(help)
        .focusable(true)
        .focus_ring(2., 2., c(GOLD))
        .h(24.)
        .px(9.)
        .radius(4.)
        .center()
        .fill(c(if on { RAISED } else { PANEL }))
        .hover_fill(c(RAISED))
        .child(label(name, 12.5, if on { PAPER } else { MUTED }))
        .on_press(set)
}

/// Downloads and sign-ins: useful in one client's log, noise when all are merged.
const ROUTINE: [&str; 9] = [
    "[AsyncMapUnload]",
    "[RenderThread]",
    "[Vivox]",
    "[OmniAuthBackend]",
    "[CMS]",
    "[StackConfig]",
    "[SteamAuth]",
    "[AuthStackCredentialsProvider]",
    "OnLocalNetworkConnectionWarning",
];
/// Measurements that stay in the Server tab.
const SERVER_DETAIL: [&str; 5] = [
    "input:",
    "movement-ready",
    "movement-decision",
    "movement-live",
    "world tick summary",
];

/// What agents and people did, what every game says and what the server saw, newest first.
fn everything(s: &State) -> Vec<El> {
    let mut all: Vec<(u64, El)> = Vec::new();
    all.extend(s.events.iter().map(|e| (e.at_ms, event_entry(e, true))));
    all.extend(
        s.server
            .iter()
            .filter(|l| !SERVER_DETAIL.iter().any(|d| l.text.starts_with(d)))
            .map(|l| (l.at_ms, server_entry(l, true))),
    );
    for slot in SLOTS {
        let lines = s.logs[index(slot)].iter();
        all.extend(
            lines
                .filter(|l| !l.text.is_empty() && !ROUTINE.iter().any(|r| l.text.contains(r)))
                .map(|l| (l.at_ms, game_entry(l, Some(slot)))),
        );
    }
    all.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    all.into_iter().take(150).map(|(_, entry)| entry).collect()
}

#[expect(
    clippy::too_many_lines,
    reason = "one window layout read top to bottom"
)]
fn activity(s: &State) -> El {
    let mut scopes = row().w_full().center_y().gap(2.).child(tab(
        "log-all".into(),
        "All",
        "Activity of all clients",
        s.scope == Scope::All,
        |s: &mut State| s.scope = Scope::All,
    ));
    for slot in SLOTS {
        scopes = scopes.child(tab(
            format!("log-{slot}"),
            &slot.to_string(),
            &format!("Logs of client {slot}"),
            s.scope == Scope::Client && s.selected == slot,
            move |s: &mut State| select(s, slot),
        ));
    }
    let scopes = scopes.child(spacer()).child(tab(
        "log-server".into(),
        "Server",
        "World server log",
        s.scope == Scope::Server,
        |s: &mut State| s.scope = Scope::Server,
    ));
    let (heading, hint, entries): (String, &str, Vec<El>) = match (s.scope, s.tab) {
        (Scope::All, _) if s.everything => (
            "All clients".into(),
            "Everything clients, agents and the server do appears here.",
            everything(s),
        ),
        (Scope::All, _) => (
            "All clients".into(),
            "Launches, commands and who takes control appear here.",
            s.events
                .iter()
                .rev()
                .take(100)
                .map(|e| event_entry(e, true))
                .collect(),
        ),
        (Scope::Server, _) => (
            "World server".into(),
            "No server log. Start the server with python ef.py dev.",
            s.server
                .iter()
                .rev()
                .take(100)
                .map(|l| server_entry(l, false))
                .collect(),
        ),
        (Scope::Client, Tab::Activity) => (
            format!("Client {}", s.selected),
            "Launches, commands and who takes control appear here.",
            s.events
                .iter()
                .rev()
                .filter(|e| e.client == s.selected)
                .take(100)
                .map(|e| event_entry(e, false))
                .collect(),
        ),
        (Scope::Client, Tab::GameLog) => (
            format!("Client {}", s.selected),
            "No game log yet. It appears a few seconds after launch.",
            s.logs[index(s.selected)]
                .iter()
                .rev()
                .map(|l| game_entry(l, None))
                .collect(),
        ),
    };
    let mut top = row()
        .w_full()
        .h(24.)
        .center_y()
        .gap(2.)
        .child(title(heading, 17.))
        .child(spacer());
    if s.scope == Scope::All {
        for (key, name, value) in [
            ("tab-everything", "Everything", true),
            ("tab-actions", "Actions", false),
        ] {
            top = top.child(tab(
                key.into(),
                name,
                name,
                s.everything == value,
                move |s: &mut State| {
                    s.everything = value;
                },
            ));
        }
    }
    if s.scope == Scope::Client {
        for (key, name, value) in [
            ("tab-activity", "Activity", Tab::Activity),
            ("tab-game", "Game log", Tab::GameLog),
        ] {
            top = top.child(tab(
                key.into(),
                name,
                name,
                s.tab == value,
                move |s: &mut State| {
                    s.tab = value;
                },
            ));
        }
    }
    let mut list = col()
        .key(format!(
            "log-list-{}-{}-{}-{}",
            s.scope as u8, s.selected, s.tab as u8, s.everything
        ))
        .w_full()
        .grow(1.)
        .min_h(0.)
        .gap(0.);
    if entries.is_empty() {
        list = list.child(label(hint, 12.5, MUTED).wrap());
    }
    for entry in entries {
        list = list.child(entry).child(el().h(1.).w_full().fill(c(LINE)));
    }
    panel()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .padding(14.)
        .gap(10.)
        .child(scopes)
        .child(el().h(1.).w_full().fill(c(LINE)))
        .child(top)
        .child(list.scroll(ScrollSpec::default()))
}
fn header(s: &State, cx: &mut Cx<State>) -> El {
    let mut brand = row()
        .grow(1.)
        .h_full()
        .center_y()
        .gap(9.)
        .window_drag()
        .child(el().w(5. + cx.chrome_insets().leading));
    if let Some(logo) = &s.logo {
        brand = brand.child(el().pixels_fit(logo, SurfaceFit::Fit).size(26., 26.));
    }
    let brand = brand
        .child(title("Everfall", 21.))
        .child(label("Client Manager", 13., MUTED))
        .child(el().w(1.).h(16.).fill(c(LINE)))
        .child(label("Internal dev tool", 12., GOLD));
    row()
        .w_full()
        .h(TITLE_HEIGHT)
        .center_y()
        .gap(6.)
        .child(brand)
        .child(press("sessions", "Sessions", false, true).on_press(open_sessions))
        .child(button(
            s,
            "verify".into(),
            "Verify build",
            false,
            Action::Verify,
        ))
        .child(el().w(cx.chrome_insets().trailing + 6.))
}

fn footer(s: &State) -> El {
    let (message, color) = match &s.message {
        Ok(text) => (text, MUTED),
        Err(text) => (text, EMBER),
    };
    let current = s.interval.load(Relaxed);
    let mut rates = row()
        .gap(2.)
        .center_y()
        .child(label("Live view", 12., MUTED))
        .child(el().w(6.));
    for fps in [1, 5, 10, 20] {
        let ms = 1000 / fps;
        let on = ms == current;
        let name = format!("{fps} fps");
        rates = rates.child(
            row()
                .key(format!("rate-{fps}"))
                .role("button")
                .label(format!("Live view at {name}"))
                .focusable(true)
                .focus_ring(2., 2., c(GOLD))
                .h(22.)
                .px(8.)
                .radius(4.)
                .center()
                .fill(c(if on { RAISED } else { INK }))
                .hover_fill(c(RAISED))
                .child(label(name, 12., if on { PAPER } else { MUTED }))
                .on_press(move |s: &mut State| s.interval.store(ms, Relaxed)),
        );
    }
    row()
        .w_full()
        .h(22.)
        .center_y()
        .gap(16.)
        .child(
            row()
                .key("message")
                .grow(1.)
                .min_w(0.)
                .child(label(message.clone(), 12.5, color).truncate()),
        )
        .child(rates)
}

fn run_row(run: &Run, at: usize, selected: bool) -> El {
    let shots = match run.shots.len() {
        0 => String::new(),
        1 => "1 picture".into(),
        n => format!("{n} pictures"),
    };
    row()
        .key(format!("run-{at}"))
        .role("button")
        .label(format!(
            "Session of client {} from {}",
            run.slot,
            day_and_time(run.created_ms)
        ))
        .focusable(true)
        .focus_ring(2., -2., c(GOLD))
        .w_full()
        .h(32.)
        .px(10.)
        .gap(8.)
        .center_y()
        .radius(4.)
        .fill(c(if selected { RAISED } else { PANEL }))
        .hover_fill(c(RAISED))
        .child(label(format!("Client {}", run.slot), 13., PAPER))
        .child(label(day_and_time(run.created_ms), 12.5, MUTED))
        .child(spacer())
        .child(label(shots, 12., FAINT))
        .on_press(move |s: &mut State| select_run(s, at))
}

fn sessions(s: &State, size: (f32, f32)) -> Option<El> {
    let open = s.sessions.as_ref()?;
    let mut list = col().key("runs").w(290.).h_full().min_h(0.).gap(2.);
    for (at, run) in open.runs.iter().enumerate() {
        list = list.child(run_row(run, at, at == open.selected));
    }
    let detail = match open.runs.get(open.selected) {
        None => col().grow(1.).h_full().center().child(label(
            "No sessions yet. Launch a client to create one.",
            13.,
            MUTED,
        )),
        Some(run) => {
            let mut events = col()
                .key(format!("run-events-{}", open.selected))
                .w_full()
                .grow(1.)
                .min_h(0.)
                .gap(7.);
            if run.events.is_empty() {
                events = events.child(label("Nothing was recorded in this session.", 12.5, MUTED));
            }
            for event in run.events.iter().rev().take(100) {
                events = events.child(event_entry(event, false));
            }
            let picture = match &open.shot {
                Some(shot) => el().pixels_fit(shot, SurfaceFit::Fit).w_full().h_full(),
                None => label("No screenshots in this session", 12.5, MUTED),
            };
            col()
                .grow(1.)
                .min_w(0.)
                .h_full()
                .gap(12.)
                .child(
                    col()
                        .w_full()
                        .h(size.1 * 0.36)
                        .center()
                        .radius(3.)
                        .fill(c(INK))
                        .child(picture),
                )
                .child(events.scroll(ScrollSpec::default()))
                .child(row().w_full().child(spacer()).child(
                    press("open-run", "Open this session's folder", true, true).on_press({
                        let path = run.path.clone();
                        move |s: &mut State| dispatch(s, Action::Open(path.clone()))
                    }),
                ))
        }
    };
    let dialog = panel()
        .key("sessions-dialog")
        .role("dialog")
        .label("Sessions")
        .modal(true, |s: &mut State| s.sessions = None)
        .w((size.0 - 120.).min(980.))
        .h((size.1 - 100.).min(700.))
        .padding(18.)
        .gap(14.)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(6.)
                .child(title("Sessions", 22.))
                .child(spacer())
                .child(
                    press("open-all", "Open sessions folder", false, true).on_press(
                        |s: &mut State| {
                            dispatch(s, Action::Open(crate::client::sessions()));
                        },
                    ),
                )
                .child(
                    press("close-sessions", "Close", false, true)
                        .on_press(|s: &mut State| s.sessions = None),
                ),
        )
        .child(
            row()
                .w_full()
                .grow(1.)
                .min_h(0.)
                .gap(18.)
                .child(list.scroll(ScrollSpec::default()))
                .child(detail),
        );
    Some(
        col()
            .key("sessions-scrim")
            .pin(Some(0.), Some(0.), Some(0.), Some(0.))
            .center()
            .fill(c(0x070604).alpha(0.72))
            .child(dialog),
    )
}

#[expect(clippy::similar_names, reason = "the names are the domain's words")]
pub(super) fn root(s: &State, cx: &mut Cx<State>) -> El {
    let size = cx.window_size();
    let pair = |a, b| {
        row()
            .w_full()
            .grow(1.)
            .min_h(0.)
            .gap(10.)
            .child(card(s, a))
            .child(card(s, b))
    };
    let grid = col()
        .grow(1.)
        .min_w(0.)
        .h_full()
        .gap(10.)
        .child(pair(SLOTS[0], SLOTS[1]))
        .child(pair(SLOTS[2], SLOTS[3]));
    let side = col()
        // A third of the window, so making it bigger gives the logs more room too.
        .w((size.0 * 0.36).clamp(420., 900.))
        .h_full()
        .gap(10.)
        .child(resources(s))
        .child(activity(s));
    let page = col()
        .w_full()
        .h_full()
        .fill(c(INK))
        .child(header(s, cx))
        .child(el().h(1.).w_full().fill(c(LINE)))
        .child(
            col()
                .w_full()
                .grow(1.)
                .min_h(0.)
                .px(12.)
                .py(10.)
                .gap(8.)
                .child(
                    row()
                        .w_full()
                        .grow(1.)
                        .min_h(0.)
                        .gap(10.)
                        .child(grid)
                        .child(side),
                )
                .child(footer(s)),
        );
    match sessions(s, size) {
        Some(dialog) => page.child(dialog),
        None => page,
    }
}

#[test]
fn values_read_naturally() {
    assert_eq!(amount(None), "–");
    assert_eq!(amount(Some(7.66)), "7.7");
    assert_eq!(amount(Some(120.4)), "120");
    assert_eq!(duration(59), "59 s");
    assert_eq!(duration(3725), "1 h 2 min");
}
