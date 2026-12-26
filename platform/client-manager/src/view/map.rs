//! Where every connected player stands, drawn like a sea chart from the world server's log.
//!
//! Nothing here comes from the game's own maps. A place is what a player's client last sent, and
//! once that is old the mark says so.
use super::kit::{
    self, BRASS_300, BRASS_400, CONTROL, GAP, INK_850, INK_950, LACRE, Look, Mark, PAD, SIDE,
    Switch, VELLUM_100, VELLUM_300, VELLUM_500, VERDIGRIS, ago, body, button, c, caption, card,
    clock, draw_mark, empty, fact, hairline, headline, label, mark, meta, point, title, toggle,
};
use crate::{
    app::{self, Page, State},
    chart::{
        Camera, EntityId, EntityKind, Layer, MARK, NAME, multiples, place_names, round_step,
        thinned,
    },
    server::{Player, distance},
    services::Service,
};
use rune::{
    Color, Cursor, Drag, El, Key, KeyEvent, LineCap, Path, Phase, ScrollSpec, Shape, StrokeStyle,
    Tx, WheelEvent, canvas_with, col, el, row, spacer,
};
use std::f32::consts::TAU;

/// Points between two lines of the grid, at least.
const GRID: f32 = 96.;
/// The widest the scale at the corner gets.
const SCALE: f32 = 160.;
/// Points one press of an arrow key moves the chart, and how much one step zooms.
const STEP: f32 = 64.;
const ZOOM: f32 = 0.8;
/// How strong a path is, by its age in milliseconds.
const PATH: [(u64, f32); 3] = [(60_000, 0.9), (180_000, 0.5), (u64::MAX, 0.25)];

/// Its client, its character, or at least its connection.
fn name(player: &Player) -> String {
    match (player.client, &player.name) {
        (Some(slot), _) => format!("Client {slot}"),
        (None, Some(name)) => name.clone(),
        (None, None) => format!("Port {}", player.port),
    }
}

/// What is known about where a player is, in words.
pub(super) fn whereabouts(player: &Player, now: u64) -> (Mark, String) {
    match player.place {
        None => (Mark::Unknown, "No position yet".into()),
        Some(place) if place.is_old(now) => (
            Mark::Unknown,
            format!("Last heard {}", ago(place.at_ms, now)),
        ),
        Some(_) if player.held.is_some() => (Mark::Bad, "Moves rejected".into()),
        Some(place) if place.moving => (Mark::Good, "Walking".into()),
        Some(_) => (Mark::Good, "Standing still".into()),
    }
}

pub(super) fn page(s: &State) -> El {
    let players = s.players();
    let chosen = s
        .map
        .selected
        .and_then(EntityId::port)
        .and_then(|port| players.iter().find(|player| player.port == port));
    let count = match players.len() {
        // The chart says why.
        0 => None,
        1 => Some("1 player is connected".into()),
        n => Some(format!("{n} players are connected")),
    };
    let side = (!players.is_empty()).then(|| {
        col().w(SIDE).h_full().gap(GAP).children(match chosen {
            None => vec![list(s).grow(1.)],
            Some(player) => vec![list(s).max_h(208.).shrink(), details(s, player)],
        })
    });
    col()
        .w_full()
        .h_full()
        .gap(GAP)
        .child(
            row()
                .w_full()
                .h(CONTROL)
                .gap(GAP)
                .center_y()
                .child(headline("Map"))
                .children(count.map(|count: String| label(count, VELLUM_300))),
        )
        .child(
            row()
                .w_full()
                .grow(1.)
                .min_h(0.)
                .gap(GAP)
                .child(chart(s))
                .children(side),
        )
}

/// Why there is no chart to draw.
fn missing(s: &State) -> Option<El> {
    let runs = s.service(Service::World).map(|status| status.running);
    let players = s.players();
    let open_server = || {
        button(
            "map-server",
            "Open the server page",
            Look::Plain,
            None,
            |s| app::go(s, Page::Server),
        )
    };
    let (sign, what, next, action) = match (&s.world, runs) {
        (_, Some(false)) => (
            Mark::Off,
            "The world server is not running",
            "Players appear here once it runs and a client is in the world.",
            Some(open_server()),
        ),
        (None, _) | (_, None) => (
            Mark::Unknown,
            "Reading the server's log",
            "The first time it is read from its start, to know who is connected.",
            None,
        ),
        (Some(Err(_)), _) => (
            Mark::Bad,
            "The server's log cannot be read",
            "Start the world server from this window, so its log is where this page looks.",
            Some(open_server()),
        ),
        _ if players.is_empty() => (
            Mark::Off,
            "Nobody is connected",
            "A player appears here when its client enters the world.",
            None,
        ),
        _ if players.iter().all(|player| player.place.is_none()) => (
            Mark::Unknown,
            "The server does not say where anybody is",
            "It writes positions only with EVERFALL_INPUT_VERBOSE=1. Started from this window it does.",
            Some(open_server()),
        ),
        _ => return None,
    };
    let action = action.map(|button| row().pt(8.).child(button));
    Some(empty(sign, what, next).h_full().children(action))
}

fn chart(s: &State) -> El {
    let paper = el()
        .key("chart")
        .grow(1.)
        .min_w(0.)
        .h_full()
        .radius(8.)
        .clip_rounded(8.)
        .border(1., hairline())
        .fill(c(INK_950));
    if let Some(missing) = missing(s) {
        return paper.child(missing);
    }
    let paper = paper.on_layout(|s: &mut State, [_, _, w, h]| {
        s.map.size = [w, h];
        s.follow();
    });
    let Some(camera) = s.map.camera else {
        return paper;
    };
    let size = s.map.size;
    let ink = drawing(s, camera);
    paper
        .role("application")
        .label("Map of the connected players")
        .description("Arrow keys move it, plus and minus zoom, Home shows everybody")
        .focusable(true)
        .cursor(Cursor::Grab)
        .on_drag(drag)
        .on_wheel(wheel)
        .on_key(key)
        .on_pointer_move_local(|s: &mut State, at, _| s.map.pointer = Some([at.x, at.y]))
        .on_hover_change(|s: &mut State, is_inside, _| {
            if !is_inside {
                s.map.pointer = None;
            }
        })
        .child(
            canvas_with(move |_, _| ink.clone())
                .pin(Some(0.), Some(0.), Some(0.), Some(0.))
                .a11y_hidden(),
        )
        .children(coordinates(camera, size))
        .children(marks(s, camera))
        .child(reading(s, camera))
        .child(tools(s))
}

fn drag(s: &mut State, drag: &mut Drag, _: &mut Tx) {
    match drag.phase {
        Phase::Down => s.map.grab(),
        Phase::Move => s.map.drag([drag.dx, drag.dy]),
        // A press that went nowhere is a click on empty water.
        Phase::Up if drag.dx.hypot(drag.dy) < 4. => s.map.selected = None,
        Phase::Up => {}
    }
}

fn wheel(s: &mut State, wheel: WheelEvent, tx: &mut Tx) -> bool {
    let by = match wheel.ticks {
        Some(ticks) => ZOOM.powf(ticks),
        None => (-wheel.dy / 300.).exp(),
    };
    s.map.zoom(by, Some([wheel.x, wheel.y]));
    tx.instant();
    true
}

fn key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    match &event.key {
        Key::Left => s.map.pan([STEP, 0.]),
        Key::Right => s.map.pan([-STEP, 0.]),
        Key::Up => s.map.pan([0., STEP]),
        Key::Down => s.map.pan([0., -STEP]),
        Key::Home => s.show_everybody(),
        Key::Text(text) if text == "+" => s.map.zoom(ZOOM, None),
        Key::Text(text) if text == "-" => s.map.zoom(1. / ZOOM, None),
        _ => return false,
    }
    tx.instant();
    true
}

fn is_chosen(s: &State, port: u16) -> bool {
    s.map.selected == Some(EntityId::player(port))
}

/// Whether this kind of entity is on a layer that is switched on.
fn is_shown(s: &State, kind: EntityKind) -> bool {
    s.map.layers.is_on(kind.layer())
}

/// The grid, the paths and what the server thinks, in points of the chart.
fn drawing(s: &State, camera: Camera) -> Shape {
    let size = s.map.size;
    let [w, h] = size;
    let now = s.now();
    let step = round_step(GRID * camera.scale);
    let (from, to) = (
        camera.to_world([0., h], size),
        camera.to_world([w, 0.], size),
    );
    let mut shape = Shape::new();
    for x in multiples(step, from[0], to[0]) {
        let [x, _] = camera.to_screen([x, 0.], size);
        shape = shape.line(
            [x, 0.],
            [x, h],
            1.,
            LineCap::Butt,
            c(VELLUM_100).alpha(0.05),
        );
    }
    for y in multiples(step, from[1], to[1]) {
        let [_, y] = camera.to_screen([0., y], size);
        shape = shape.line(
            [0., y],
            [w, y],
            1.,
            LineCap::Butt,
            c(VELLUM_100).alpha(0.05),
        );
    }
    if s.map.layers.is_on(Layer::Paths) {
        for player in s.players() {
            let ink = c(if is_chosen(s, player.port) {
                BRASS_400
            } else {
                VERDIGRIS
            });
            shape = path(shape, player, camera, size, now, ink);
        }
    }
    for player in s.players() {
        if !is_shown(s, EntityKind::Player) {
            continue;
        }
        let Some(place) = player.place else { continue };
        let at = camera.to_screen(place.position, size);
        if s.map.layers.is_on(Layer::Views) && !place.is_old(now) {
            shape = view(shape, at, place.yaw);
        }
        if let (true, Some(radius)) = (is_chosen(s, player.port), s.radius()) {
            // How far others see it.
            let circle = Path::arc(at, radius / camera.scale, 0., TAU).close();
            let dashes = StrokeStyle::new().with_dash_array([4., 6.]);
            shape = shape.stroke_path_styled(&circle, 1., &dashes, c(BRASS_400).alpha(0.4));
        }
        if let Some(held) = player.held {
            let held = camera.to_screen(held, size);
            let dashes = StrokeStyle::new().with_dash_array([3., 4.]);
            let between = Path::new().move_to(at).line_to(held);
            shape = shape.stroke_path_styled(&between, 1.5, &dashes, c(LACRE));
            shape = draw_mark(shape, Mark::Bad, held, 6.);
        }
    }
    ruler(shape, camera, size)
}

/// What a player looks at, as a faint sector: a sharp arrow would read as where it walks.
fn view(shape: Shape, [x, y]: [f32; 2], yaw: f32) -> Shape {
    const REACH: f32 = 34.;
    const HALF: f32 = 0.55;
    // Yaw 0 looks along +y, which is up here, and grows to the left.
    let edge = |part: i16| {
        let angle = yaw + HALF * f32::from(part) / 6.;
        [x - angle.sin() * REACH, y - angle.cos() * REACH]
    };
    let sector: Vec<_> = std::iter::once([x, y]).chain((-6..=6).map(edge)).collect();
    shape.fill(sector, c(VELLUM_100).alpha(0.16))
}

/// A player's path: the older, the fainter, with a gap where nobody knows how it got there.
fn path(
    mut shape: Shape,
    player: &Player,
    camera: Camera,
    size: [f32; 2],
    now: u64,
    ink: Color,
) -> Shape {
    let strength = |at_ms: u64| {
        let age = now.saturating_sub(at_ms);
        let band = PATH.iter().position(|(until, _)| age < *until);
        band.unwrap_or(PATH.len() - 1)
    };
    let mut pieces: Vec<(usize, Vec<[f32; 2]>)> = Vec::new();
    let mut before = None;
    for step in &player.trail {
        let at = camera.to_screen(step.position, size);
        let band = strength(step.at_ms);
        match (pieces.last_mut(), before) {
            (Some((last, points)), _) if !step.jump && *last == band => points.push(at),
            // The next piece starts where the last one ended, so no gap shows.
            (_, Some(before)) if !step.jump => pieces.push((band, vec![before, at])),
            _ => pieces.push((band, vec![at])),
        }
        before = Some(at);
    }
    if let (Some(place), Some((_, points))) = (player.place, pieces.last_mut()) {
        points.push(camera.to_screen(place.position, size));
    }
    for (band, points) in pieces {
        let points = thinned(points);
        if points.len() > 1 {
            shape = shape.stroke(points, 1.5, ink.alpha(PATH[band].1));
        }
    }
    shape
}

/// The round length the scale stands for.
fn ruler_length(camera: Camera) -> f32 {
    // The step above fits within twice and a half this, whatever the scale.
    round_step(SCALE / 2.5 * camera.scale)
}

fn ruler(shape: Shape, camera: Camera, [w, h]: [f32; 2]) -> Shape {
    let (right, y) = (w - PAD, h - PAD);
    let left = right - ruler_length(camera) / camera.scale;
    let ink = c(VELLUM_300);
    shape
        .line([left, y], [right, y], 1.5, LineCap::Butt, ink)
        .line([left, y - 5.], [left, y + 0.75], 1.5, LineCap::Butt, ink)
        .line([right, y - 5.], [right, y + 0.75], 1.5, LineCap::Butt, ink)
}

/// The world coordinates of the grid's lines, along the bottom and the left edge.
fn coordinates(camera: Camera, size: [f32; 2]) -> Vec<El> {
    let [w, h] = size;
    let step = round_step(GRID * camera.scale);
    let digits = usize::from(step < 1.);
    let (from, to) = (
        camera.to_world([0., h], size),
        camera.to_world([w, 0.], size),
    );
    let text = |axis: char, value: f32| {
        let value = format!("{value:.digits$}");
        meta(value.as_str(), VELLUM_500)
            .key(format!("{axis}{value}"))
            .a11y_hidden()
    };
    let along = multiples(step, from[0], to[0]).into_iter().filter_map(|x| {
        let [at, _] = camera.to_screen([x, 0.], size);
        // The scale has the right corner, the other coordinates the left edge.
        let is_free = (64. ..w - SCALE - 72.).contains(&at);
        is_free.then(|| text('x', x).absolute(at + 4., h - 24.))
    });
    let up = multiples(step, from[1], to[1]).into_iter().filter_map(|y| {
        let [_, at] = camera.to_screen([0., y], size);
        let is_free = (64. ..h - 40.).contains(&at);
        is_free.then(|| text('y', y).absolute(8., at - 18.))
    });
    let length = ruler_length(camera);
    let long = format!("{length} units");
    let scale = row()
        .key("scale")
        .pin(None, None, Some(PAD), Some(PAD + 8.))
        .child(meta(long, VELLUM_300));
    along.chain(up).chain([scale]).collect()
}

/// A mark and a name for everybody whose place is known.
fn marks(s: &State, camera: Camera) -> Vec<El> {
    let now = s.now();
    let placed: Vec<_> = s
        .players()
        .iter()
        .filter_map(|player| Some((player, camera.to_screen(player.place?.position, s.map.size))))
        .collect();
    let lines: Vec<_> = placed
        .iter()
        .map(|(player, _)| {
            let second = match (player.client, &player.name) {
                // Without a client the name is on the first line.
                (Some(_), Some(name)) => name.clone(),
                _ => whereabouts(player, now).1,
            };
            (name(player), second)
        })
        .collect();
    #[expect(clippy::cast_precision_loss, reason = "letters of a name")]
    let widths: Vec<_> = lines
        .iter()
        .map(|(first, second)| {
            let letters = first.chars().count().max(second.chars().count());
            letters as f32 * 7.4 + 8.
        })
        .collect();
    let points: Vec<_> = placed.iter().map(|(_, at)| *at).collect();
    let corners = place_names(&points, &widths);
    let names = lines.into_iter().zip(corners).zip(&widths).zip(&placed);
    let names = names.map(|((((first, second), [x, y]), w), (player, _))| {
        col()
            .key(format!("name-{}", player.port))
            .absolute(x, y)
            .w(*w)
            .h(NAME)
            .px(4.)
            .a11y_hidden()
            .child(label(first, VELLUM_100).truncate())
            .child(caption(second, VELLUM_300).truncate())
    });
    let marks = placed.iter().map(|(player, [x, y])| {
        let port = player.port;
        let place = player.place.expect("placed above");
        let (sign, state) = whereabouts(player, now);
        let is_chosen = is_chosen(s, port);
        // The mark stays the same for a rejected player: the red one is where the server keeps it.
        let sign = if sign == Mark::Bad { Mark::Good } else { sign };
        let ring = is_chosen.then_some(BRASS_300);
        el().key(format!("player-{port}"))
            .role("button")
            .label(format!(
                "{} at {}. {state}",
                name(player),
                point(place.position)
            ))
            .checked(is_chosen)
            .focusable(true)
            .cursor(Cursor::Pointer)
            .absolute(x - MARK, y - MARK)
            .size(2. * MARK, 2. * MARK)
            .radius(MARK)
            .on_press(move |s: &mut State| {
                s.map.selected = Some(EntityId::player(port));
            })
            .child(
                canvas_with(move |[w, h], _| figure([w / 2., h / 2.], sign, ring))
                    .w_full()
                    .h_full(),
            )
    });
    names.chain(marks).collect()
}

/// A status mark on the chart, with a ring in this colour around the chosen one.
fn figure([x, y]: [f32; 2], sign: Mark, ring: Option<u32>) -> Shape {
    let mut shape = Shape::new().rounded_rect([x - 7., y - 7., 14., 14.], 7., c(INK_950));
    if let Some(ink) = ring {
        let ring = Path::arc([x, y], 9.5, 0., TAU).close();
        shape = shape.stroke_path(&ring, 1.5, LineCap::Butt, c(ink));
    }
    draw_mark(shape, sign, [x, y], 6.)
}

/// The world coordinates under the pointer.
fn reading(s: &State, camera: Camera) -> El {
    let text = match s.map.pointer {
        Some(at) => meta(point(camera.to_world(at, s.map.size)), VELLUM_100),
        None => caption("Point at the map to read a position", VELLUM_500),
    };
    row()
        .pin(Some(GAP), Some(GAP), None, None)
        .h(CONTROL)
        .px(10.)
        .center_y()
        .radius(6.)
        .fill(c(INK_850))
        .border(1., hairline())
        .child(text)
}

fn tools(s: &State) -> El {
    let follows = if s.map.is_held {
        let show = State::show_everybody;
        button("map-all", "Show everybody", Look::Plain, None, show)
    } else {
        // Nothing to press: it moves by itself when somebody leaves it.
        row()
            .h(CONTROL)
            .px(10.)
            .center_y()
            .child(caption("Follows everybody", VELLUM_500))
    };
    let switch = |layer: Layer| {
        if s.map.layers.is_on(layer) {
            Switch::On
        } else {
            Switch::Off
        }
    };
    row()
        .pin(None, Some(GAP), Some(GAP), None)
        .gap(4.)
        .center_y()
        .child(follows)
        .child(toggle("map-paths", "Paths", switch(Layer::Paths), |s| {
            s.map.layers.flip(Layer::Paths);
        }))
        .child(toggle("map-views", "Views", switch(Layer::Views), |s| {
            s.map.layers.flip(Layer::Views);
        }))
        .child(
            button("map-closer", "+", Look::Plain, None, |s| {
                s.map.zoom(ZOOM, None);
            })
            .w(CONTROL)
            .label("Zoom in"),
        )
        .child(
            button("map-further", "−", Look::Plain, None, |s| {
                s.map.zoom(1. / ZOOM, None);
            })
            .w(CONTROL)
            .label("Zoom out"),
        )
}

/// Everybody who is connected, also those without a place.
fn list(s: &State) -> El {
    let now = s.now();
    let players = s.players();
    let rows = players.iter().map(|player| {
        let port = player.port;
        let (sign, state) = whereabouts(player, now);
        let at = player.place.map(|place| {
            let ink = if place.is_old(now) {
                VELLUM_500
            } else {
                VELLUM_100
            };
            meta(point(place.position), ink)
        });
        let second = match (player.client, &player.name) {
            // What changes comes first: the end of a long line is cut.
            (Some(_), Some(name)) => format!("{state} · {name}"),
            _ => state,
        };
        let called = name(player);
        let row_name = format!("{called}. {second}");
        let row = kit::choice(format!("list-{port}"), row_name, 46., move |s| {
            app::show_player(s, port);
        })
        .child(mark(sign))
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .child(
                    row()
                        .w_full()
                        .gap(8.)
                        .center_y()
                        .child(title(called.clone()).truncate().help_when_truncated(called))
                        .child(spacer())
                        .children(at),
                )
                .child(
                    caption(second.clone(), VELLUM_300)
                        .truncate()
                        .help_when_truncated(second),
                ),
        );
        if is_chosen(s, port) {
            kit::chosen(row)
        } else {
            row
        }
    });
    kit::choices("Connected players")
        .key("players")
        .w_full()
        .children(rows)
        .scroll(ScrollSpec::default())
}

#[derive(Clone, Debug, PartialEq)]
struct InspectedFact {
    name: &'static str,
    value: String,
    known: bool,
    help: Option<String>,
}

fn degrees(radians: f32) -> String {
    format!("{:.1}°", radians.to_degrees())
}

/// Everything the console can say about one player from the world log. What the log does not
/// carry is an explicit unknown, with why.
#[expect(
    clippy::too_many_lines,
    reason = "one row per field the inspector can show"
)]
fn inspect(
    player: &Player,
    others: &[Player],
    radius: Option<f32>,
    now: u64,
) -> Vec<(&'static str, Vec<InspectedFact>)> {
    let known = |name: &'static str, value: String| InspectedFact {
        name,
        value,
        known: true,
        help: None,
    };
    let explained = |name: &'static str, value: String, help: &str| InspectedFact {
        name,
        value,
        known: true,
        help: Some(help.to_owned()),
    };
    let unknown = |name: &'static str, why: &'static str| InspectedFact {
        name,
        value: "Unknown".into(),
        known: false,
        help: Some(why.to_owned()),
    };
    let place = player.place;
    let identity = vec![
        match &player.name {
            Some(value) => known("Name", value.clone()),
            None => unknown("Name", "Unknown until another player sees it"),
        },
        match &player.character_id {
            Some(value) => known("Character ID", value.clone()),
            None => unknown(
                "Character ID",
                "The client registered no character before this log was read",
            ),
        },
        match &player.actor {
            Some(value) => known("Actor GUID", value.clone()),
            None => unknown("Actor GUID", "No session actor line was read for this port"),
        },
        match player.client {
            Some(slot) => known("Client", slot.to_string()),
            None => explained(
                "Client",
                "No local client".into(),
                "The port does not belong to a running client of this manager",
            ),
        },
        known("Port", player.port.to_string()),
        explained(
            "Connection",
            "Connected".into(),
            "The server still lists this peer; a Closed line removes it",
        ),
        match player.connected_ms {
            Some(at) => known("Connected", format!("{}, {}", clock(at), ago(at, now))),
            None => unknown(
                "Connected",
                "Connected before the part of the log that was read",
            ),
        },
        match player.last_ms {
            Some(at) => known("Last line", ago(at, now)),
            None => unknown("Last line", "No line was read for this port yet"),
        },
    ];
    let nearest = others
        .iter()
        .filter(|other| other.port != player.port)
        .filter_map(|other| {
            let apart = distance(place?.position, other.place?.position);
            Some((apart, name(other)))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(apart, other)| format!("{apart:.1} units to {other}"));
    let sees = player.sees.map(|n| match (n, radius) {
        (n, Some(radius)) => format!("{n} within {radius} units"),
        (n, None) => n.to_string(),
    });
    let mut where_ = vec![
        match place {
            Some(place) => known("Position", point(place.position)),
            None => unknown("Position", "No input line with a position was read"),
        },
        match player.height {
            Some(height) => explained(
                "Height",
                format!("{height:.2}"),
                "World height of the feet, as another client was shown it",
            ),
            None => unknown(
                "Height",
                "The server writes z only when another client is near",
            ),
        },
        match player.remote_at_ms {
            Some(at) => known("Remote seen", ago(at, now)),
            None => unknown("Remote seen", "No remote-actor line named this actor"),
        },
        match place {
            Some(place) => explained(
                "Yaw",
                degrees(place.yaw),
                "Client camera yaw: 0° looks along +y and it grows towards -x",
            ),
            None => unknown("Yaw", "No input line with a camera was read"),
        },
        match place {
            Some(place) => explained(
                "Pitch",
                degrees(place.pitch),
                "Client camera pitch: positive looks down",
            ),
            None => unknown("Pitch", "No input line with a camera was read"),
        },
        match place {
            Some(place) => known("Last heard", ago(place.at_ms, now)),
            None => unknown("Last heard", "No input line was read for this player"),
        },
        match nearest {
            Some(value) => known("Nearest", value),
            None => unknown("Nearest", "Nobody else has a position"),
        },
        match sees {
            Some(value) => explained("Sees", value, "Other players the server shows to this one"),
            None => unknown("Sees", "No aoi line was read for this peer"),
        },
    ];
    if let Some(held) = player.held {
        where_.push(explained(
            "Server has it",
            point(held),
            "Where the server keeps the character while it rejects what the client says",
        ));
    }
    let movement = &player.movement;
    let motion = vec![
        match place {
            Some(place) if place.moving => known("Movement", "Walking".into()),
            Some(_) => known("Movement", "Standing still".into()),
            None => unknown("Movement", "No input line was read for this player"),
        },
        match &player.motion {
            Some(value) => explained(
                "Motion",
                value.clone(),
                "What another client was last shown; the server logs motion changes only",
            ),
            None => unknown("Motion", "No remote-actor motion line named this actor"),
        },
        unknown(
            "Posture",
            "The server holds a posture but does not write it to the log yet",
        ),
        unknown(
            "Equip load",
            "The server reads the wardrobe but does not write the load class to the log yet",
        ),
        match &movement.authority {
            Some(value) => known("Authority", value.clone()),
            None => unknown("Authority", "No movement summary or live line was read"),
        },
        match movement.stream_flowing {
            Some(true) => known("Stream", "Flowing".into()),
            Some(false) => known("Stream", "Paused".into()),
            None => unknown("Stream", "No movement decision or summary line was read"),
        },
        match movement.violations {
            Some(value) => known("Violations", value.to_string()),
            None => unknown(
                "Violations",
                "No movement decision or summary line was read",
            ),
        },
        match (movement.samples, movement.adopted) {
            (Some(samples), Some(adopted)) => explained(
                "Samples",
                format!("{samples} ({adopted} adopted)"),
                "Claims the movement simulator took and adopted",
            ),
            (Some(samples), None) => known("Samples", samples.to_string()),
            (None, Some(adopted)) => known("Samples", format!("{adopted} adopted")),
            (None, None) => unknown("Samples", "No movement summary was read"),
        },
        match movement.held_claims {
            Some(value) => known("Held claims", value.to_string()),
            None => unknown("Held claims", "No movement summary was read"),
        },
        match movement.pending {
            Some(value) => known("Pending", value.to_string()),
            None => unknown("Pending", "No movement summary was read"),
        },
        match (movement.dropped, movement.dropped_nonmonotonic) {
            (Some(dropped), Some(non_monotonic)) => explained(
                "Dropped",
                format!("{dropped} ({non_monotonic} non-monotonic)"),
                "Claims dropped by the simulator and for arriving out of order",
            ),
            (Some(dropped), None) => known("Dropped", dropped.to_string()),
            (None, Some(non_monotonic)) => {
                known("Dropped", format!("{non_monotonic} non-monotonic"))
            }
            (None, None) => unknown("Dropped", "No movement summary was read"),
        },
        match (movement.action.as_deref(), movement.reason.as_deref()) {
            (Some(action), Some(reason)) => explained(
                "Last decision",
                format!("{action}: {reason}"),
                "Newest movement-decision line",
            ),
            (Some(action), None) => known("Last decision", action.to_owned()),
            (None, Some(reason)) => known("Last decision", reason.to_owned()),
            (None, None) => unknown("Last decision", "No movement decision was read"),
        },
        match (movement.ready_after_ms, movement.ready_observations) {
            (Some(ms), Some(observations)) => {
                let seconds = f64::from(ms) / 1000.;
                known(
                    "Load gate",
                    format!("Ready after {seconds:.1} s ({observations} observations)"),
                )
            }
            (Some(ms), None) => known("Load gate", format!("Ready after {ms} ms")),
            (None, Some(observations)) => {
                known("Load gate", format!("{observations} observations"))
            }
            (None, None) => unknown("Load gate", "No movement-ready line was read"),
        },
    ];
    let vitals = vec![
        unknown("Health", "The world log does not carry health yet"),
        unknown("Stamina", "The world log does not carry stamina yet"),
        unknown("Score", "The world log does not carry a score yet"),
    ];
    let items = vec![
        unknown("Worn items", "The world log does not carry outfits yet"),
        unknown("Held items", "The world log does not carry held items yet"),
        unknown("Backpack", "The world log does not carry the backpack yet"),
        unknown("Weight", "The world log does not carry carried weight yet"),
    ];
    vec![
        ("Identity", identity),
        ("Place", where_),
        ("Movement", motion),
        ("Vitals", vitals),
        ("Items", items),
    ]
}

fn details(s: &State, player: &Player) -> El {
    let sections = inspect(player, s.players(), s.radius(), s.now());
    let open = player.client.map(|slot| {
        button(
            "map-client",
            &format!("Open client {slot}"),
            Look::Plain,
            None,
            move |s| app::go(s, Page::Client(slot)),
        )
    });
    let sections = sections.into_iter().map(|(heading, facts)| {
        let rows = facts.into_iter().map(|entry| {
            let help = entry.help.unwrap_or_else(|| entry.value.clone());
            let value = if entry.known {
                meta(entry.value, VELLUM_100)
                    .selectable(true)
                    .truncate()
                    .help(help)
            } else {
                body(entry.value, VELLUM_500).truncate().help(help)
            };
            fact(entry.name, value).h(24.)
        });
        col()
            .w_full()
            .gap(4.)
            .child(caption(heading, VELLUM_500))
            .children(rows)
    });
    card()
        .key("player-details")
        .w_full()
        .grow(1.)
        .min_h(0.)
        .gap(8.)
        .child(
            row()
                .w_full()
                .h(CONTROL)
                .center_y()
                .child(title(name(player)))
                .child(spacer())
                .children(open),
        )
        .children(sections)
        .child(
            body(
                "Everything the world log says so far. Unknown means the server does not write it yet.",
                VELLUM_500,
            )
            .wrap(),
        )
        .scroll(ScrollSpec::default())
}

#[test]
fn a_player_is_called_by_what_is_known() {
    let mut player = Player {
        port: 27014,
        ..Player::default()
    };
    assert_eq!(name(&player), "Port 27014");
    player.name = Some("Azoth Dev".into());
    assert_eq!(name(&player), "Azoth Dev");
    player.client = Some(crate::client::SLOTS[1]);
    assert_eq!(name(&player), "Client B");
    assert_eq!(whereabouts(&player, 0).0, Mark::Unknown);
}

#[test]
fn the_inspector_marks_what_the_log_does_not_carry_as_unknown() {
    let player = Player {
        port: 27014,
        ..Player::default()
    };
    let sections = inspect(&player, &[], None, 0);
    let facts: Vec<_> = sections
        .iter()
        .flat_map(|(_, facts)| facts.iter())
        .collect();
    let find = |name: &str| facts.iter().find(|fact| fact.name == name).expect(name);
    assert_eq!(find("Port").value, "27014");
    assert!(find("Port").known);
    for name in [
        "Name",
        "Character ID",
        "Actor GUID",
        "Position",
        "Height",
        "Remote seen",
        "Yaw",
        "Pitch",
        "Posture",
        "Equip load",
        "Health",
        "Stamina",
        "Score",
        "Worn items",
        "Held items",
        "Backpack",
    ] {
        let fact = find(name);
        assert_eq!(fact.value, "Unknown", "{name}");
        assert!(!fact.known, "{name}");
        assert!(fact.help.is_some(), "{name}");
    }
}

#[test]
fn the_inspector_shows_the_values_the_world_log_gave() {
    use crate::server::{Movement, Place};
    let now = 10_000;
    let player = Player {
        port: 27001,
        client: Some(crate::client::SLOTS[1]),
        connected_ms: Some(5_000),
        last_ms: Some(9_500),
        actor: Some("bb".into()),
        character_id: Some("11111111-1111-1111-1111-111111111111".into()),
        name: Some("Azoth_Dev".into()),
        sees: Some(1),
        place: Some(Place {
            at_ms: 9_000,
            position: [10., 20.],
            yaw: 0.,
            pitch: 0.,
            moving: true,
        }),
        height: Some(87.489),
        remote_at_ms: Some(9_000),
        motion: Some("Run".into()),
        movement: Movement {
            authority: Some("client".into()),
            samples: Some(201),
            adopted: Some(201),
            held_claims: Some(0),
            violations: Some(2),
            stream_flowing: Some(false),
            pending: Some(1),
            dropped: Some(3),
            dropped_nonmonotonic: Some(4),
            action: Some("hold".into()),
            reason: Some("teleport".into()),
            ready_after_ms: Some(9_720),
            ready_observations: Some(148),
            at_ms: Some(9_000),
        },
        ..Player::default()
    };
    let other = Player {
        port: 27002,
        place: Some(Place {
            at_ms: 9_000,
            position: [13., 24.],
            yaw: 0.,
            pitch: 0.,
            moving: false,
        }),
        ..Player::default()
    };
    let sections = inspect(&player, &[player.clone(), other], Some(50.), now);
    let facts: Vec<_> = sections
        .iter()
        .flat_map(|(_, facts)| facts.iter())
        .collect();
    let value = |name: &str| facts.iter().find(|fact| fact.name == name).expect(name);
    assert_eq!(value("Name").value, "Azoth_Dev");
    assert_eq!(
        value("Character ID").value,
        "11111111-1111-1111-1111-111111111111"
    );
    assert_eq!(value("Actor GUID").value, "bb");
    assert_eq!(value("Client").value, "B");
    assert_eq!(value("Port").value, "27001");
    assert!(value("Connected").known);
    assert_eq!(value("Last line").value, "now");
    assert_eq!(value("Position").value, "10.0, 20.0");
    assert_eq!(value("Height").value, "87.49");
    assert_eq!(value("Remote seen").value, "now");
    assert_eq!(value("Yaw").value, "0.0°");
    assert_eq!(value("Pitch").value, "0.0°");
    assert_eq!(value("Last heard").value, "now");
    assert_eq!(value("Nearest").value, "5.0 units to Port 27002");
    assert_eq!(value("Sees").value, "1 within 50 units");
    assert_eq!(value("Movement").value, "Walking");
    assert_eq!(value("Motion").value, "Run");
    assert_eq!(value("Authority").value, "client");
    assert_eq!(value("Stream").value, "Paused");
    assert_eq!(value("Violations").value, "2");
    assert_eq!(value("Samples").value, "201 (201 adopted)");
    assert_eq!(value("Held claims").value, "0");
    assert_eq!(value("Pending").value, "1");
    assert_eq!(value("Dropped").value, "3 (4 non-monotonic)");
    assert_eq!(value("Last decision").value, "hold: teleport");
    assert_eq!(
        value("Load gate").value,
        "Ready after 9.7 s (148 observations)"
    );
    assert_eq!(value("Health").value, "Unknown");
}
