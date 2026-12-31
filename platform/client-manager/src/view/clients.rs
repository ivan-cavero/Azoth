//! All clients at once: what they show, who has them and what happened last.
use super::kit::{
    self, CONTROL, Entry, GAP, INK_900, INK_950, LACRE, Look, Mark, PAD, VELLUM_100, VELLUM_300,
    VELLUM_500, act, body, button, c, caption, card, empty, graph, hairline, mark, memory, meta,
    monogram, page_header, percent, segments, title,
};
use crate::{
    app::{self, Action, Detail, Page, State, index, offers},
    client::{SLOTS, Slot},
    control::{Holder, Owner},
    metrics::{Client, Usage},
    progress::{Line, Stage},
    server,
};
use rune::{El, SurfaceFit, col, el, row, spacer};
use std::sync::atomic::Ordering::Relaxed;

/// Everything of a card except its picture: the name, the holder, the figures and the buttons.
const CARD: f32 = PAD + 48. + GAP + GAP + 46. + GAP + CONTROL + PAD;
/// The buttons of a card need this much.
const NARROWEST: f32 = 320.;
/// A client that does not run.
const STOPPED: f32 = 44.;
/// The least height of the graphs of what this computer uses.
const GRAPH: f32 = 36.;
const COMPUTER: f32 = PAD + 16. + 8. + GRAPH + PAD;
/// Pictures smaller than this are worth more than what the computer uses.
const SMALL: f32 = 160.;

pub(super) fn page(s: &State, [w, h]: [f32; 2]) -> El {
    let side = (w * 0.3).clamp(380., 560.);
    let text = match &s.sample {
        None => "Looking for clients".to_owned(),
        Some(sample) => {
            let running = sample.clients.len();
            let stopped = SLOTS.len().saturating_sub(running);
            match (running, stopped) {
                (0, _) => "No client is running".to_owned(),
                (count, 0) => format!("{count} running"),
                (count, resting) => format!("{count} running, {resting} not running"),
            }
        }
    };
    col()
        .w_full()
        .h_full()
        .gap(GAP)
        .child(page_header("Clients", &text).w_full())
        .child(
            row()
                .w_full()
                .grow(1.)
                .min_h(0.)
                .gap(GAP)
                .child(overview(s, [w - side - GAP, h - CONTROL - GAP]))
                .child(activity(s).w(side).h_full()),
        )
}

fn overview(s: &State, [w, h]: [f32; 2]) -> El {
    let page = col().w(w).h_full().gap(GAP);
    let Some(sample) = &s.sample else {
        return page.child(empty(
            Mark::Unknown,
            "Looking for clients",
            "The first answer from Windows takes a moment.",
        ));
    };
    let stopped: Vec<Slot> = SLOTS
        .into_iter()
        .filter(|slot| s.client(*slot).is_none())
        .collect();
    let list = |slots: &[Slot]| {
        let rows = slots.iter().map(|slot| stopped_row(s, *slot));
        card()
            .key("stopped")
            .w_full()
            .gap(0.)
            .py(PAD / 2.)
            .children(rows)
    };
    let running = &sample.clients;
    if running.is_empty() {
        return page
            .child(empty(
                Mark::Off,
                "No client is running",
                "Launch one below. Agents launch their own with efm start.",
            ))
            .child(list(&stopped))
            .child(computer(s, GRAPH));
    }
    // The stopped ones take the places the last row leaves free, and the others go below.
    let placed = |columns: usize| {
        let free = running.len().next_multiple_of(columns) - running.len();
        free.min(stopped.len())
    };
    let below = |columns: usize| match stopped.len() - placed(columns) {
        0 => 0.,
        #[expect(clippy::cast_precision_loss, reason = "at most four clients")]
        rows => rows as f32 * STOPPED + PAD + GAP,
    };
    let (mut columns, mut picture) = arrange(running.len(), [w, h - COMPUTER - GAP], below);
    let has_computer = picture >= SMALL;
    if !has_computer {
        (columns, picture) = arrange(running.len(), [w, h], below);
    }
    let picture = picture.max(96.);
    let (cards, rows) = stopped.split_at(placed(columns));
    let mut page = page;
    for clients in running.chunks(columns) {
        let line = clients.iter().map(|client| client_card(s, client, picture));
        let is_full = clients.len() == columns;
        let free = cards.iter().filter(|_| !is_full);
        let line = line.chain(free.map(|slot| stopped_card(s, *slot)));
        page = page.child(row().w_full().gap(GAP).children(line));
    }
    // The graphs take what the pictures leave.
    #[expect(clippy::cast_precision_loss, reason = "at most four clients")]
    let lines = running.len().div_ceil(columns) as f32;
    let used = lines * (CARD + picture + GAP) + below(columns) + COMPUTER;
    let graphs = GRAPH + (h - used).clamp(0., 96.);
    page.children((!rows.is_empty()).then(|| list(rows)))
        .children(has_computer.then(|| computer(s, graphs)))
}

/// How many cards fit side by side and how high their pictures are, for the largest pictures the
/// space allows. `below` is the height that something under the cards needs with that many.
#[expect(clippy::cast_precision_loss, reason = "at most four cards")]
fn arrange(cards: usize, [w, h]: [f32; 2], below: impl Fn(usize) -> f32) -> (usize, f32) {
    let share = |whole: f32, parts: usize| (whole - GAP * (parts - 1) as f32) / parts as f32;
    let fits = |columns: &usize| *columns == 1 || share(w, *columns) >= NARROWEST;
    let picture = |columns: usize| {
        let widest = share(w, columns) - 2. * PAD;
        let space = h - below(columns);
        (widest * 9. / 16.).min(share(space, cards.div_ceil(columns)) - CARD)
    };
    // Of two that are as good, the last one wins: the one with wider cards.
    (1..=cards)
        .rev()
        .filter(fits)
        .map(|columns| (columns, picture(columns)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((1, 0.))
}

/// Where the client is, in a few words, and whether that is good.
pub(super) fn state(client: &Client) -> (Mark, String) {
    let Some(p) = &client.progress else {
        return (Mark::Unknown, "Starting".into());
    };
    if p.attention.is_some() {
        return (Mark::Person, "Needs a decision".into());
    }
    match (p.stage, p.moving) {
        (Stage::Disconnected, _) => (Mark::Bad, "Lost the server".into()),
        (Stage::InWorld, Some(true)) => (Mark::Good, "Walking".into()),
        (Stage::InWorld, Some(false)) => (Mark::Good, "Standing still".into()),
        (Stage::InWorld, None) => (Mark::Good, "In the world".into()),
        (stage, _) => {
            let text = format!("{}, {}", stage.text(), kit::duration(p.stage_seconds));
            (Mark::Unknown, text)
        }
    }
}

/// Who has the client and what they do with it.
pub(super) fn holder(holder: &Holder) -> String {
    match holder {
        Holder::Free => "Free".into(),
        Holder::Agent(lease) => match &lease.doing {
            Some(doing) => format!("{}: {doing}", lease.agent),
            None => format!("Held by {}", lease.agent),
        },
        Holder::Human => "You have it. Agents wait until you release it".into(),
        Holder::Manual => "Yours, on your desktop. Agents cannot use it".into(),
    }
}

/// The live view, or why there is none.
pub(super) fn live_picture(s: &State, client: &Client) -> El {
    let shown = s.shown[index(client.slot)].load(Relaxed);
    let is_late = shown > 0 && s.now() > shown + 3 * s.interval.load(Relaxed) + 2000;
    let wants = client.progress.as_ref().and_then(|p| p.attention.clone());
    let notice = wants.or_else(|| {
        let late = || "The picture stopped. The game may be minimized or closing".into();
        is_late.then(late)
    });
    let picture = if shown > 0 {
        el().pixels_fit(&s.frames[index(client.slot)], SurfaceFit::Fit)
            .w_full()
            .h_full()
    } else {
        caption("Waiting for the first picture", VELLUM_500)
    };
    col()
        .w_full()
        .center()
        .radius(4.)
        .clip_rounded(4.)
        .fill(c(INK_950))
        .child(picture)
        .children(notice.map(|text| {
            row()
                .pin(Some(0.), None, Some(0.), Some(0.))
                .px(12.)
                .py(8.)
                .gap(8.)
                .center_y()
                .fill(c(INK_950).alpha(0.88))
                .child(mark(Mark::Person))
                .child(
                    col()
                        .grow(1.)
                        .min_w(0.)
                        .child(body(text, VELLUM_100).max_lines(2)),
                )
        }))
}

/// The name of a client and how it is, with one more line about it.
pub(super) fn heading(slot: Slot, sign: Mark, text: String, more: String) -> El {
    let ink = if sign == Mark::Bad { LACRE } else { VELLUM_300 };
    col()
        .w_full()
        .gap(4.)
        .child(
            row()
                .w_full()
                .h(28.)
                .gap(10.)
                .center_y()
                .child(monogram(&slot.to_string()))
                .child(title(format!("Client {slot}")))
                .child(spacer())
                .child(mark(sign))
                .child(
                    caption(text.clone(), ink)
                        .truncate()
                        .help_when_truncated(text),
                ),
        )
        .child(
            body(more.clone(), VELLUM_300)
                .truncate()
                .help_when_truncated(more),
        )
}

fn client_card(s: &State, client: &Client, picture: f32) -> El {
    let slot = client.slot;
    let (sign, text) = state(client);
    let mut who = holder(&client.holder);
    if let Some(probe) = &client.probe {
        who = format!("{who} · probe {}", probe.label);
    }
    let open = move |s: &mut State| app::go(s, Page::Client(slot));
    let usage = &client.usage;
    let fps = client
        .fps
        .map_or_else(|| "–".into(), |fps| format!("{fps:.0}"));
    let figures = [
        ("FPS", fps),
        ("CPU", percent(usage.cpu_percent)),
        ("GPU", percent(usage.gpu_percent)),
        ("RAM", memory(usage.ram_mib)),
    ];
    let figures = figures.map(|(name, value)| kit::statistic(name, value));
    // The client's page has every button and says what the others wait for.
    let is_lost = sign == Mark::Bad;
    let now = offers(client).into_iter().filter(|offer| {
        let is_here = matches!(offer.key, "release" | "take" | "enter")
            || (offer.key == "restart" && is_lost);
        is_here && offer.why_not.is_none()
    });
    let buttons = now.map(|offer| {
        let key = format!("{}-{slot}", offer.key);
        act(s, key, offer.name, Look::Plain, None, offer.action)
    });
    card()
        .key(format!("card-{slot}"))
        .grow(1.)
        .min_w(0.)
        .child(heading(slot, sign, text, who))
        .child(live_picture(s, client).h(picture).on_press(open))
        .child(
            row()
                .w_full()
                .justify_between()
                .py(4.)
                .px(10.)
                .radius(4.)
                .fill(c(INK_900))
                .border(1., hairline())
                .children(figures),
        )
        .child(
            row()
                .w_full()
                .gap(8.)
                .children(buttons)
                .child(spacer())
                .child(button(
                    format!("open-{slot}"),
                    "Details",
                    Look::Quiet,
                    None,
                    open,
                )),
        )
}

/// The two ways to launch a client.
pub(super) fn launch_buttons(s: &State, slot: Slot) -> [El; 2] {
    let launch = |key: &str, name, owner| {
        let action = Action::Start(slot, owner);
        act(s, format!("{key}-{slot}"), name, Look::Plain, None, action)
    };
    [
        launch("start", "Launch for agents", Owner::Ai),
        launch("mine", "Launch for me", Owner::Manual),
    ]
}

/// A client that does not run, as large as the ones that do.
fn stopped_card(s: &State, slot: Slot) -> El {
    let more = "Agents can share it, or you have it alone";
    let picture = caption("Its picture appears here", VELLUM_500);
    card()
        .key(format!("card-{slot}"))
        .grow(1.)
        .min_w(0.)
        .child(heading(slot, Mark::Off, "Not running".into(), more.into()))
        .child(
            col()
                .w_full()
                .grow(1.)
                .center()
                .radius(4.)
                .fill(c(INK_950))
                .child(picture),
        )
        .child(
            row()
                .w_full()
                .gap(8.)
                .child(spacer())
                .children(launch_buttons(s, slot)),
        )
}

fn stopped_row(s: &State, slot: Slot) -> El {
    row()
        .w_full()
        .h(STOPPED)
        .gap(8.)
        .center_y()
        .child(monogram(&slot.to_string()))
        .child(mark(Mark::Off))
        .child(title(format!("Client {slot}")))
        .child(
            row()
                .grow(1.)
                .min_w(0.)
                .child(body("Not running", VELLUM_500).truncate()),
        )
        .children(launch_buttons(s, slot))
}

fn meter(s: &State, name: &str, height: f32, read: fn(&Usage) -> Option<f64>) -> El {
    let values = s.system.iter().map(|u| read(u).unwrap_or(0.) as f32);
    let now = s.sample.as_ref().and_then(|sample| read(&sample.system));
    col()
        .grow(1.)
        .min_w(0.)
        .gap(8.)
        .child(
            row()
                .w_full()
                .justify_between()
                .child(caption(name, VELLUM_500))
                .child(meta(percent(now), VELLUM_100)),
        )
        .child(graph(values.collect(), 100., height))
}

/// What this computer and this program use.
fn computer(s: &State, graphs: f32) -> El {
    let none = Usage::default();
    let (system, own, all) = s.sample.as_ref().map_or((&none, &none, &none), |sample| {
        (&sample.system, &sample.manager, &sample.manager_and_clients)
    });
    let pair = |rows: [(&str, String); 2]| {
        let rows = rows.map(|(name, value)| {
            row()
                .w_full()
                .gap(GAP)
                .justify_between()
                .child(caption(name, VELLUM_500))
                .child(meta(value, VELLUM_100))
        });
        col().gap(GAP).children(rows)
    };
    let used = |usage: &Usage| match usage.ram_mib {
        None => "–".into(),
        ram => format!("{}, {}", percent(usage.cpu_percent), memory(ram)),
    };
    card().key("computer").w_full().child(
        row()
            .w_full()
            .gap(24.)
            .child(meter(s, "Processor", graphs, |u| u.cpu_percent))
            .child(meter(s, "Graphics", graphs, |u| u.gpu_percent))
            .child(
                pair([
                    ("Memory", memory(system.ram_mib)),
                    ("Graphics memory", memory(system.vram_mib)),
                ])
                .w(168.),
            )
            .child(pair([("This app", used(own)), ("With clients", used(all))]).w(184.)),
    )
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

/// Whether a game's line is worth reading next to everybody else's.
fn is_news(line: &Line) -> bool {
    !line.text.is_empty() && !ROUTINE.iter().any(|routine| line.text.contains(routine))
}

/// What people and agents did and, with everything, what each game and the server said.
fn entries(s: &State) -> Vec<Entry> {
    let events = s.written.events.iter().rev();
    let mut all: Vec<Entry> = events
        .take(150)
        .map(|event| Entry::event(event).by(format!("Client {}", event.client)))
        .collect();
    if s.activity == Detail::All {
        let lines = s.server_lines().iter().rev();
        let lines = lines.filter(|line| server::is_main(line)).take(150);
        all.extend(lines.map(|line| Entry::server(line).by("Server")));
        for slot in SLOTS {
            let lines = s.written.games[index(slot)].iter().rev();
            let lines = lines.filter(|line| is_news(line)).take(60);
            all.extend(lines.map(|line| Entry::program(line).by(format!("Game {slot}"))));
        }
    }
    all.sort_by_key(|entry| std::cmp::Reverse(entry.at_ms));
    all.truncate(150);
    all
}

fn activity(s: &State) -> El {
    let choices = [
        ("activity-all", "Everything", Detail::All),
        ("activity-actions", "Actions", Detail::Main),
    ];
    card()
        .child(
            row()
                .w_full()
                .center_y()
                .child(title("Activity"))
                .child(spacer())
                .child(segments(
                    "Which lines",
                    &choices,
                    s.activity,
                    |s, detail| {
                        s.activity = detail;
                    },
                )),
        )
        .child(el().h(1.).w_full().fill(hairline()))
        .child(kit::log(
            if s.activity == Detail::All {
                "activity-list-all"
            } else {
                "activity-list-actions"
            },
            "Launches, commands and who takes control appear here.",
            entries(s),
        ))
}

#[test]
fn pictures_are_as_large_as_the_space_allows() {
    let nothing = |_| 0.;
    // The smallest window with two clients: side by side.
    let (columns, height) = arrange(2, [688., 380.], nothing);
    assert_eq!(columns, 2);
    assert!(
        (height - (338. - 2. * PAD) * 9. / 16.).abs() < 0.5,
        "{height}"
    );
    // One client takes the whole width.
    assert_eq!(arrange(1, [688., 380.], nothing).0, 1);
    // Four never get narrower than their buttons.
    assert_eq!(arrange(4, [1044., 640.], nothing).0, 2);
    // What is below takes room only from the arrangements that have it.
    let (_, free) = arrange(3, [688., 584.], nothing);
    let (columns, height) = arrange(
        3,
        [688., 584.],
        |columns| {
            if columns == 2 { 0. } else { 60. }
        },
    );
    assert_eq!((columns, height.to_bits()), (2, free.to_bits()));
}
