//! The window: the bar with the pages, the open page and the line that says what happened.
//!
//! It follows DESIGN.md. Every page has its own file and `kit` has what they share.
mod arsenal;
mod client;
mod clients;
mod kit;
mod map;
mod preview;
mod server;
mod sessions;

use crate::{
    app::{self, Action, Page, State},
    control::Holder,
};
use kit::{
    BRASS_300, BRASS_400, CAPTION, CONTROL, INK_700, INK_800, INK_850, INK_900, INK_950, LACRE,
    Look, Mark, VELLUM_100, VELLUM_300, VELLUM_500, body, button, c, caption, hairline, headline,
    label, mark, nav, segments, wordmark,
};
use rune::{Cx, El, HelpLook, Icon, Key, KeyEvent, LiveRegion, Tx, col, el, icon, row, spacer};
use std::sync::atomic::Ordering::Relaxed;

pub(super) const TITLE_HEIGHT: f32 = 56.;
const STATUS_HEIGHT: f32 = 40.;
const MARGIN: f32 = 24.;
static SEAL: Icon = Icon::svg(
    "everfall-seal",
    include_str!("../../../docs/design/assets/everfall-seal.svg"),
);

/// The pages in the bar, opened with Ctrl and their place.
const PAGES: [(Page, &str, &str); 6] = [
    (Page::Clients, "page-clients", "Clients"),
    (Page::Preview, "page-preview", "Preview"),
    (Page::Map, "page-map", "Map"),
    (Page::Server, "page-server", "Server"),
    (Page::Sessions, "page-sessions", "Sessions"),
    (Page::Arsenal, "page-arsenal", "Arsenal"),
];

pub(super) fn on_key(s: &mut State, event: &KeyEvent, _: &mut Tx) -> bool {
    if s.question.is_some() {
        return false;
    }
    for ((page, ..), digit) in PAGES.into_iter().zip('1'..) {
        if event.is_command(digit) {
            app::go(s, page);
            return true;
        }
    }
    let goes_back = event.key == Key::Escape && matches!(s.page, Page::Client(_));
    if goes_back {
        app::go(s, Page::Clients);
    }
    goes_back
}

fn tabs(s: &State) -> El {
    let tab = |((page, key, name), number): ((Page, &'static str, &'static str), usize)| {
        let is_open =
            s.page == page || (page == Page::Clients && matches!(s.page, Page::Client(_)));
        let ink = if is_open { VELLUM_100 } else { VELLUM_300 };
        row()
            .key(key)
            .role("tab")
            .label(name)
            .checked(is_open)
            .focusable(true)
            .help(format!("Ctrl+{number}"))
            .h(TITLE_HEIGHT - 1.)
            .px(12.)
            .mx(2.)
            .center()
            .hover_fill(c(INK_850))
            .on_press(move |s: &mut State| app::go(s, page))
            .child(nav(name, ink))
            .children(is_open.then(|| {
                el().pin(Some(14.), None, Some(14.), Some(0.))
                    .h(2.)
                    .fill(c(BRASS_400))
            }))
    };
    row()
        .role("tablist")
        .label("Pages")
        .focus_group()
        .children(PAGES.into_iter().zip(1..).map(tab))
}

/// How the services are, in sight from every page.
fn services(s: &State) -> El {
    let (sign, text) = match s.report() {
        None => (Mark::Unknown, "Checking the services".into()),
        Some(report) => {
            let services = report.services.iter();
            let bad: Vec<_> = services
                .map(|status| (status, server::state(status).0))
                .filter(|(_, sign)| *sign != Mark::Good)
                .collect();
            match &bad[..] {
                [] => (Mark::Good, "Services running".into()),
                [(status, sign)] => {
                    let word = if status.running {
                        "does not answer"
                    } else {
                        "stopped"
                    };
                    (*sign, format!("{} {word}", status.service.title()))
                }
                _ if bad.len() == report.services.len() => (Mark::Off, "Services stopped".into()),
                _ => (Mark::Bad, format!("{} services have a problem", bad.len())),
            }
        }
    };
    row()
        .key("services")
        .role("button")
        .label(format!("{text}. Open the server page"))
        .focusable(true)
        .h(CONTROL)
        .px(11.)
        .gap(8.)
        .center_y()
        .radius(6.)
        .fill(c(INK_850))
        .border(1., hairline())
        .hover_fill(c(INK_800))
        .press_fill(c(INK_700))
        .on_press(|s: &mut State| app::go(s, Page::Server))
        .child(mark(sign))
        .child(label(text, VELLUM_100))
}

fn top(s: &State, cx: &Cx<State>) -> El {
    let insets = cx.chrome_insets();
    let brand = row()
        .h_full()
        .pl(MARGIN + insets.leading)
        .pr(22.)
        .gap(10.)
        .center_y()
        .window_drag()
        .child(icon(&SEAL, 24.).color(c(BRASS_300)).a11y_hidden())
        .child(wordmark("Everfall"))
        .child(el().w(1.).h(16.).fill(hairline()))
        .child(caption("Console", VELLUM_500));
    row()
        .w_full()
        .h(TITLE_HEIGHT)
        .center_y()
        .fill(c(INK_950))
        .child(brand)
        .child(tabs(s))
        .child(row().grow(1.).h_full().window_drag())
        .child(services(s))
        .child(el().w(insets.trailing + 14.))
}

fn status(s: &State) -> El {
    let (message, ink, live) = match &s.message {
        Ok(text) => (text, VELLUM_300, LiveRegion::Polite),
        Err(text) => (text, LACRE, LiveRegion::Assertive),
    };
    let message = row()
        .key("message")
        .grow(1.)
        .min_w(0.)
        .gap(8.)
        .center_y()
        .live_region(live)
        .help(message.clone())
        .children(s.message.is_err().then(|| mark(Mark::Bad)))
        .child(
            row()
                .grow(1.)
                .min_w(0.)
                .child(body(message.clone(), ink).truncate().selectable(true)),
        );
    // Only where a live picture is in sight.
    let rates = matches!(s.page, Page::Clients | Page::Preview | Page::Client(_)).then(|| {
        let choices = [
            ("rate-1", "1", 1000),
            ("rate-5", "5", 200),
            ("rate-10", "10", 100),
            ("rate-20", "20", 50),
        ];
        let now = s.interval.load(Relaxed);
        row()
            .gap(8.)
            .center_y()
            .child(caption("Live pictures per second", VELLUM_500))
            .child(segments(
                "Live pictures per second",
                &choices,
                now,
                |s, every| s.interval.store(every, Relaxed),
            ))
    });
    row()
        .w_full()
        .h(STATUS_HEIGHT)
        .px(MARGIN)
        .gap(24.)
        .center_y()
        .fill(c(INK_950))
        .child(message)
        .children(rates)
}

/// Asks before somebody else's work ends.
fn question(s: &State) -> Option<El> {
    let Some(Action::Close(slot)) = s.question else {
        return None;
    };
    let who = match s.client(slot).map(|client| &client.holder) {
        Some(Holder::Agent(lease)) => match &lease.doing {
            Some(doing) => format!("{} is working with it: {doing}", lease.agent),
            None => format!("{} is working with it", lease.agent),
        },
        // It changed while the question was open.
        Some(_) => "No agent is working with it any more".into(),
        None => "It is not running any more".into(),
    };
    let sheet = col()
        .key("question")
        .role("dialog")
        .label(format!("Close client {slot}"))
        .modal(true, |s: &mut State| s.question = None)
        .w(480.)
        .padding(24.)
        .gap(12.)
        .radius(12.)
        .fill(c(INK_900))
        .border(1., hairline())
        .shadow(16., 48., c(INK_950).alpha(0.7))
        .child(headline(format!("Close client {slot}?")))
        .child(body(who, VELLUM_100).wrap())
        .child(body("An agent loses what it was doing or measuring.", VELLUM_300).wrap())
        .child(el().h(4.))
        .child(
            row()
                .w_full()
                .gap(8.)
                .child(spacer())
                .child(
                    button("answer-no", "Keep it open", Look::Plain, None, |s| {
                        s.question = None;
                    })
                    .autofocus(),
                )
                .child(button(
                    "answer-yes",
                    &format!("Close client {slot}"),
                    Look::Primary,
                    None,
                    app::confirm,
                )),
        );
    Some(
        col()
            .key("scrim")
            .pin(Some(0.), Some(0.), Some(0.), Some(0.))
            .center()
            .fill(c(INK_950).alpha(0.72))
            .child(sheet),
    )
}

pub(super) fn root(s: &State, cx: &mut Cx<State>) -> El {
    cx.foreground(c(VELLUM_100));
    cx.caption_color(c(VELLUM_300));
    cx.focus_ring(2., 3., c(BRASS_300));
    cx.press_on_return();
    cx.help_look(
        HelpLook::system(true)
            .fill(c(INK_700))
            .ink(c(VELLUM_100))
            .ring(1., hairline())
            .radius(4.)
            .padding(8., 6.)
            .font(CAPTION)
            .max_width(Some(360.)),
    );
    let (width, height) = cx.window_size();
    let area = [
        width - 2. * MARGIN,
        height - TITLE_HEIGHT - STATUS_HEIGHT - 2. * MARGIN,
    ];
    let (key, page) = match s.page {
        Page::Clients => ("clients", clients::page(s, area)),
        Page::Preview => ("preview", preview::page(s, area)),
        Page::Client(slot) => ("client", client::page(s, slot, area)),
        Page::Map => ("map", map::page(s)),
        Page::Server => ("server", server::page(s)),
        Page::Sessions => ("sessions", sessions::page(s, area)),
        Page::Arsenal => ("arsenal", arsenal::page(s, area)),
    };
    let line = || el().w_full().h(1.).fill(hairline());
    col()
        .w_full()
        .h_full()
        .fill(c(INK_900))
        .child(top(s, cx))
        .child(line())
        .child(
            // What changes by itself every second must not ask for animation frames.
            col()
                .w_full()
                .grow(1.)
                .min_h(0.)
                .px(MARGIN)
                .py(MARGIN - 1.)
                .instant_changes()
                .child(page.key(key)),
        )
        .child(line())
        .child(status(s))
        .children(question(s))
}
