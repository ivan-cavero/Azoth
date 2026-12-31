//! One client: its picture, what can be done with it, how it got here and everything it wrote.
use super::{
    clients::{holder, launch_buttons, live_picture, state},
    kit::{
        self, BRASS_400, CONTROL, Entry, GAP, INK_700, LACRE, Look, Mark, PAD, VELLUM_100,
        VELLUM_300, VELLUM_500, VERDIGRIS, act, ago, amount, body, button, c, caption, card,
        duration, empty, fact, graph, headline, label, mark, meta, monogram, percent, point,
        segments, title,
    },
};
use crate::{
    app::{self, HISTORY, Offer, Page, State, Tab, index, offers},
    client::{SLOTS, Slot},
    metrics::Client,
    progress::{Progress, Stage},
};
use rune::{El, ScrollSpec, col, el, row, spacer};

/// The title of the page.
const HEAD: f32 = CONTROL;
/// Why some buttons wait, under them.
const REASONS: f32 = 20.;
/// The least height of the graphs.
const GRAPH: f32 = 40.;
const FIGURES: f32 = PAD + 16. + 8. + GRAPH + 4. + 16. + PAD;
/// Stages shown since the launch. The activity has the ones before.
const NEWEST: usize = 7;

pub(super) fn page(s: &State, slot: Slot, [w, h]: [f32; 2]) -> El {
    let client = s.client(slot);
    let side = (w * 0.4).clamp(420., 640.);
    let left = [w - side - GAP, h - HEAD - GAP];
    let main = match client {
        Some(client) => running(s, client, left),
        None if s.sample.is_none() => empty(
            Mark::Unknown,
            "Looking for clients",
            "The first answer from Windows takes a moment.",
        ),
        None => stopped(s, slot),
    };
    let facts = client.map(|client| facts(s, client).key("facts"));
    let steps = client.and_then(|client| client.progress.as_ref());
    let steps = steps.map(|progress| steps_card(progress, s.now()).key("steps"));
    col()
        .w_full()
        .h_full()
        .gap(GAP)
        .child(head(slot, client))
        .child(
            row()
                .w_full()
                .grow(1.)
                .min_h(0.)
                .gap(GAP)
                .child(col().w(left[0]).h_full().gap(GAP).child(main))
                .child(
                    col()
                        .w(side)
                        .h_full()
                        .gap(GAP)
                        .children(facts)
                        .children(steps)
                        .child(written(s, slot, side).key("written")),
                ),
        )
}

fn head(slot: Slot, client: Option<&Client>) -> El {
    let (sign, text) = client.map_or((Mark::Off, "Not running".into()), state);
    let ink = if sign == Mark::Bad { LACRE } else { VELLUM_300 };
    let names = SLOTS.map(|slot| (format!("show-{slot}"), slot.to_string(), slot));
    let choices = names
        .each_ref()
        .map(|(key, name, slot)| (key.as_str(), name.as_str(), *slot));
    row()
        .w_full()
        .h(HEAD)
        .gap(GAP)
        .center_y()
        .child(el().w(3.).h(22.).radius(1.5).fill(c(BRASS_400)))
        .child(monogram(&slot.to_string()))
        .child(headline(format!("Client {slot}")))
        .child(mark(sign))
        .child(label(text, ink))
        .children(client.map(|client| {
            let up = client
                .progress
                .as_ref()
                .map_or_else(String::new, |p| format!(", up {}", duration(p.up_seconds)));
            meta(format!("PID {}{up}", client.pid), VELLUM_500)
                .key("process")
                .selectable(true)
        }))
        .child(spacer())
        .child(segments("Which client", &choices, slot, |s, slot| {
            app::go(s, Page::Client(slot));
        }))
}

/// The live view, every button and what the client uses.
fn running(s: &State, client: &Client, [w, h]: [f32; 2]) -> El {
    let slot = client.slot;
    let offers = offers(client);
    // The first one is what a person came for.
    let buttons = offers.iter().enumerate().map(|(at, offer)| {
        let look = match at {
            0 if offer.why_not.is_none() => Look::Primary,
            _ => Look::Plain,
        };
        let key = format!("{}-{slot}", offer.key);
        let (why, action) = (offer.why_not.as_deref(), offer.action.clone());
        act(s, key, offer.name, look, why, action)
    });
    let rest = CONTROL + 4. + REASONS + FIGURES + 2. * GAP;
    let picture = (w * 9. / 16.).min(h - rest).max(96.);
    // The graphs take what the picture leaves.
    let graphs = GRAPH + (h - rest - picture).clamp(0., 96.);
    col()
        .key("running")
        .w_full()
        .h_full()
        .gap(GAP)
        .child(live_picture(s, client).h(picture))
        .child(
            col()
                .w_full()
                .gap(4.)
                .child(row().w_full().gap(8.).children(buttons))
                .child(
                    row()
                        .w_full()
                        .h(REASONS)
                        .child(body(reasons(&offers), VELLUM_300).truncate()),
                ),
        )
        .child(figures(s, client, graphs))
}

/// Why each button that cannot be pressed waits, with those that wait for the same together.
fn reasons(offers: &[Offer]) -> String {
    let mut said: Vec<(&str, String)> = Vec::new();
    for offer in offers {
        let Some(why) = &offer.why_not else { continue };
        match said.iter_mut().find(|(other, _)| other == why) {
            Some((_, names)) => *names = format!("{names}, {}", offer.name),
            None => said.push((why, offer.name.into())),
        }
    }
    let said: Vec<_> = said
        .into_iter()
        .map(|(why, names)| format!("{names}: {why}"))
        .collect();
    said.join(" · ")
}

/// What the client uses, now and over the last minutes.
fn figures(s: &State, client: &Client, height: f32) -> El {
    let track = &s.tracks[index(client.slot)];
    let usage = &client.usage;
    let gib = |mib: Option<f64>| mib.map(|mib| mib / 1024.);
    let figure = |at: usize, name: &str, value: String, top: f32, unit: &str| {
        let values: Vec<f32> = track.iter().map(|values| values[at]).collect();
        // For frames the bad moments are the low ones.
        let (word, extreme) = if at == 0 {
            // The first reading of a counter is missing, not zero.
            let least = values.iter().copied().filter(|v| *v > 0.);
            ("Lowest", least.reduce(f32::min))
        } else {
            ("Highest", values.iter().copied().reduce(f32::max))
        };
        let extreme = extreme.map_or_else(String::new, |x| match at {
            0 => format!("{word} {x:.0}"),
            _ => format!("{word} {}{unit}", amount(Some(f64::from(x)))),
        });
        col()
            .grow(1.)
            .min_w(0.)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .child(caption(name, VELLUM_500))
                    .child(meta(value, VELLUM_100)),
            )
            .child(el().h(8.))
            .child(graph(values, top, height))
            .child(el().h(4.))
            .child(caption(extreme, VELLUM_500).truncate())
    };
    let fps = client
        .fps
        .map_or_else(|| "–".into(), |fps| format!("{fps:.0}"));
    let ram = gib(usage.ram_mib);
    let ram = ram.map_or_else(|| "–".into(), |gib| format!("{} GB", amount(Some(gib))));
    let seconds = track.len().min(HISTORY) as u64;
    card()
        .label(format!(
            "What client {} uses, last {}",
            client.slot,
            duration(seconds)
        ))
        .w_full()
        .child(
            row()
                .w_full()
                .gap(20.)
                .child(figure(0, "Frames per second", fps, 30., ""))
                .child(figure(1, "Processor", percent(usage.cpu_percent), 25., "%"))
                .child(figure(2, "Graphics", percent(usage.gpu_percent), 50., "%"))
                .child(figure(3, "Memory", ram, 10., " GB")),
        )
}

fn step(stage: Stage) -> &'static str {
    match stage {
        Stage::Starting => "Starting",
        Stage::Title => "Title",
        Stage::Menu => "Menu",
        Stage::Queue => "Queue",
        Stage::EnteringWorld => "Entering",
        Stage::LoadingWorld => "Loading",
        Stage::InWorld => "In world",
        Stage::Disconnected => "Lost server",
        Stage::Closing => "Closing",
    }
}

/// Each stage since the launch with how long it took, in milliseconds.
fn stages(progress: &Progress, now: u64) -> Vec<(Stage, u64)> {
    let first = (Stage::Starting, progress.launched_ms);
    let begun: Vec<_> = std::iter::once(first)
        .chain(progress.timeline.iter().copied())
        .collect();
    let ends = begun.iter().skip(1).map(|(_, at)| *at).chain([now]);
    begun
        .iter()
        .zip(ends)
        .map(|((stage, at), end)| (*stage, end.saturating_sub(*at)))
        .collect()
}

fn steps_card(progress: &Progress, now: u64) -> El {
    let all = stages(progress, now);
    let last = all.len() - 1;
    let cells = all
        .iter()
        .enumerate()
        .skip(all.len().saturating_sub(NEWEST));
    let cells = cells.map(|(at, (stage, took))| {
        let is_now = at == last;
        let line = match stage {
            Stage::Disconnected if is_now => LACRE,
            _ if is_now => VERDIGRIS,
            _ => INK_700,
        };
        let ink = if is_now { VELLUM_100 } else { VELLUM_300 };
        let took = if *took < 60_000 {
            // Whole minutes hide which step of a launch is the slow one.
            #[expect(clippy::cast_precision_loss, reason = "less than a minute")]
            let seconds = *took as f64 / 1000.;
            format!("{seconds:.1} s")
        } else {
            duration(took / 1000)
        };
        col()
            .grow(1.)
            .min_w(0.)
            .child(el().w_full().h(2.).radius(1.).fill(c(line)))
            .child(el().h(8.))
            .child(caption(step(*stage), ink).truncate())
            .child(meta(took, VELLUM_500).truncate())
    });
    card()
        .label("Stages since the launch")
        .w_full()
        .child(row().w_full().gap(4.).children(cells))
}

/// What is known about the client and its character. What nobody knows says so.
fn facts(s: &State, client: &Client) -> El {
    let now = s.now();
    let player = s.player(client.slot);
    let probe = client.probe.as_ref().map_or_else(
        || "None".into(),
        |probe| format!("{}, PID {}", probe.label, probe.pid),
    );
    let name = match player {
        None => body("Not connected to the world server", VELLUM_500)
            .truncate()
            .help("Not connected to the world server"),
        Some(player) => match &player.name {
            Some(name) => body(name, VELLUM_100).selectable(true),
            None => body("Unknown until another player sees it", VELLUM_500)
                .truncate()
                .help("Unknown until another player sees it"),
        },
    };
    let held = holder(&client.holder);
    let actor = player.and_then(|player| player.actor.as_deref());
    let actor = actor.map_or_else(
        || body("Unknown", VELLUM_500),
        |actor| meta(actor, VELLUM_100).truncate_middle().selectable(true),
    );
    let mut place = row().w_full().gap(8.).center_y();
    place = match player.and_then(|player| Some((player.port, player.place?))) {
        None => place.child(body("Unknown", VELLUM_500)),
        Some((port, at)) => {
            let is_old = at.is_old(now);
            let when = if is_old {
                format!("last heard {}", ago(at.at_ms, now))
            } else if at.moving {
                "walking".into()
            } else {
                "standing".into()
            };
            let ink = if is_old { VELLUM_500 } else { VELLUM_100 };
            place
                .child(meta(point(at.position), ink).selectable(true))
                .child(
                    row().grow(1.).min_w(0.).child(
                        caption(when.clone(), VELLUM_500)
                            .truncate()
                            .help_when_truncated(when),
                    ),
                )
                .child(button(
                    format!("map-{}", client.slot),
                    "Show on the map",
                    Look::Quiet,
                    None,
                    move |s| app::show_player(s, port),
                ))
        }
    };
    card()
        .w_full()
        .gap(4.)
        .child(row_of(fact(
            "Held by",
            body(held.clone(), VELLUM_100)
                .truncate()
                .help_when_truncated(held),
        )))
        .child(row_of(fact(
            "Probe",
            body(probe.clone(), VELLUM_100)
                .truncate()
                .help_when_truncated(probe),
        )))
        .child(row_of(fact("Character", name.truncate())))
        .child(row_of(fact("Actor", actor)))
        .child(row_of(fact("Position", place)).h(CONTROL))
}

fn row_of(fact: El) -> El {
    fact.h(24.)
}

/// What the client, its game and the server wrote about it, and its pictures.
fn written(s: &State, slot: Slot, width: f32) -> El {
    let choices = [
        ("tab-activity", "Activity", Tab::Activity),
        ("tab-game", "Game log", Tab::Game),
        ("tab-server", "Server log", Tab::Server),
        ("tab-captures", "Captures", Tab::Captures),
    ];
    let shown = match s.tab {
        Tab::Activity => {
            let events = s.written.events.iter().rev();
            let events = events.filter(|event| event.client == slot).take(150);
            kit::log(
                &format!("activity-{slot}"),
                "Launches, commands and who takes control appear here.",
                events.map(Entry::event).collect(),
            )
        }
        Tab::Game => {
            let lines = s.written.games[index(slot)].iter().rev();
            kit::log(
                &format!("game-{slot}"),
                "No game log yet. It appears a few seconds after the launch.",
                lines.map(Entry::program).collect(),
            )
        }
        Tab::Server => {
            let lines = s.server_lines().iter().rev();
            let lines = lines.filter(|line| line.client == Some(slot)).take(150);
            let entries = lines.map(|line| Entry {
                text: line.text.clone(),
                ..Entry::server(line)
            });
            kit::log(
                &format!("server-{slot}"),
                "The world server wrote nothing about this client.",
                entries.collect(),
            )
        }
        Tab::Captures => captures(s, slot, width - 2. * PAD),
    };
    card()
        .w_full()
        .grow(1.)
        .min_h(0.)
        .child(row().child(segments("What to read", &choices, s.tab, app::open_tab)))
        .child(shown)
}

fn captures(s: &State, slot: Slot, width: f32) -> El {
    let taken = &s.written.captures[index(slot)];
    if taken.is_empty() {
        return empty(
            Mark::Off,
            "No captures",
            "Pictures taken since this client was launched appear here.",
        );
    }
    let each = ((width - GAP) / 2.).floor();
    let pictures = taken.iter().map(|path| kit::capture(s, path, each));
    col()
        .key(format!("captures-{slot}"))
        .w_full()
        .grow(1.)
        .min_h(0.)
        .child(row().w_full().flex_wrap().gap(GAP).children(pictures))
        .scroll(ScrollSpec::default())
}

fn stopped(s: &State, slot: Slot) -> El {
    let ways = [
        "It runs out of sight, agents take turns and you can step in.",
        "It opens on your desktop and agents never use it.",
    ];
    let ways = launch_buttons(s, slot).into_iter().zip(ways);
    let ways = ways.map(|(button, way)| {
        row()
            .w_full()
            .gap(PAD)
            .center_y()
            .child(row().w(136.).child(button))
            .child(col().grow(1.).min_w(0.).child(body(way, VELLUM_300).wrap()))
    });
    card()
        .key("stopped")
        .w_full()
        .child(title("Launch it"))
        .children(ways)
}

#[test]
fn buttons_that_wait_for_the_same_share_the_reason() {
    use crate::app::Action;
    let offer = |name, why: Option<&str>| Offer {
        key: "key",
        name,
        action: Action::Verify,
        why_not: why.map(str::to_owned),
    };
    let offers = [
        offer("Take control", None),
        offer("Relaunch", Some("Probe x is attached")),
        offer("Enter world", Some("ana is using it")),
        offer("Close", Some("Probe x is attached")),
    ];
    assert_eq!(
        reasons(&offers),
        "Relaunch, Close: Probe x is attached · Enter world: ana is using it"
    );
    assert_eq!(reasons(&offers[..1]), "");
}

#[test]
fn each_stage_lasts_until_the_next_one() {
    let progress = Progress {
        stage: Stage::Menu,
        stage_seconds: 0,
        up_seconds: 0,
        seconds_to_world: None,
        moving: None,
        attention: None,
        position: None,
        launched_ms: 1000,
        timeline: vec![(Stage::Title, 13_000), (Stage::Menu, 20_500)],
    };
    assert_eq!(
        stages(&progress, 21_000),
        [
            (Stage::Starting, 12_000),
            (Stage::Title, 7500),
            (Stage::Menu, 500)
        ]
    );
}
