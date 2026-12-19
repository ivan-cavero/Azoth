//! The window: a top bar over one page, and at most one overlay (the world list or the
//! install sheet) above both.

mod overlays;
mod pages;
mod play;

use rune::{Color, Cx, El, Tx, col, el, row, spacer, text};

use crate::components::{Mark, emblem, mark, monogram, progress, sample_tag};
use crate::state::{Install, Overlay, Page, Patch, Session, State};
use crate::tokens::{self, space, type_};

pub(crate) fn root(s: &State, cx: &mut Cx<State>) -> El {
    let (width, height) = cx.window_size();
    let margin = space::margin(width);
    let body_height = (height - space::TOP_BAR - 1.0).max(0.0);
    let body = match s.page {
        Page::Play => play::page(s, width, body_height, margin),
        Page::News => pages::news(s, margin),
        Page::Updates => pages::updates(s, margin),
        Page::Settings => pages::settings(s, margin),
        Page::About => pages::about(margin),
        Page::Account => pages::account(s, margin),
    };
    let mut root = col()
        .key("root")
        .w_full()
        .h_full()
        .fill(tokens::INK_900.color())
        .child(top_bar(s, margin, width < 1200.0))
        .child(el().h(1.0).w_full().fill(tokens::hairline()))
        .child(body.grow(1.0).min_h(0.0));
    match s.overlay {
        Overlay::None => {}
        Overlay::Servers => {
            root = root.child(
                overlays::servers(s, width, body_height).absolute(0.0, space::TOP_BAR + 1.0),
            );
        }
        Overlay::Install => {
            root = root.child(overlays::install(s, width, height).absolute(0.0, 0.0));
        }
    }
    root
}

/// Below 1200 pt the account chip drops its name and the sample tag its words; both keep
/// their accessible names and tooltips.
fn top_bar(s: &State, margin: f32, narrow: bool) -> El {
    let brand = row()
        .key("brand")
        .gap(10.0)
        .center_y()
        .child(emblem(26.0))
        .child(
            text("Everfall")
                .font(type_::WORDMARK)
                .color(tokens::VELLUM_100.color()),
        );
    let mut tabs = row()
        .key("nav")
        .role("tablist")
        .label("Sections")
        .h_full()
        .gap(4.0);
    for page in Page::NAV {
        tabs = tabs.child(tab(page, s.page == page));
    }
    let mut right = row().gap(20.0).center_y();
    if s.page != Page::Play
        && let Some(chip) = activity_chip(s)
    {
        right = right.child(chip);
    }
    right = right
        .child(sample_tag(narrow))
        .child(account_chip(s, narrow));
    row()
        .key("top-bar")
        .h(space::TOP_BAR)
        .w_full()
        .px(margin)
        .gap(if narrow { 20.0 } else { 32.0 })
        .center_y()
        .fill(tokens::INK_950.color())
        .child(brand)
        .child(tabs)
        .child(spacer())
        .child(right)
}

/// A top-bar tab: the label, centred, with a 2 pt brass rule under the open one.
fn tab(page: Page, on: bool) -> El {
    let ink = if on {
        tokens::VELLUM_100.color()
    } else {
        tokens::VELLUM_300.color()
    };
    let shortcut = page
        .shortcut()
        .map_or(String::new(), |digit| format!("Ctrl+{digit}"));
    col()
        .key(page.key())
        .role("tab")
        .label(page.title())
        .help(shortcut)
        .checked(on)
        .focusable(true)
        .h_full()
        .px(12.0)
        .hover_fill(tokens::VELLUM_100.color().alpha(0.04))
        .focus_ring(2.0, -4.0, tokens::BRASS_300.color())
        .motion(tokens::motion::STATE_CHANGE)
        .on_press(move |s: &mut State| s.page = page)
        .child(el().h(2.0))
        .child(el().grow(1.0))
        .child(text(page.title()).font(type_::NAV).color(ink))
        .child(el().grow(1.0))
        .child(
            el().h(2.0)
                .w_full()
                .radius(1.0)
                .fill(if on {
                    tokens::BRASS_400.color()
                } else {
                    Color::TRANSPARENT
                })
                .motion(tokens::motion::STATE_CHANGE),
        )
}

/// While the game installs or updates, the other pages still show how far it got.
fn activity_chip(s: &State) -> Option<El> {
    let done = s.progress()?;
    let word = match (s.install, s.patch) {
        (Install::Transferring { paused: true, .. }, _)
        | (_, Patch::Downloading { paused: true, .. }) => "Paused",
        (Install::Installing { repair: true, .. }, _) => "Verifying",
        (Install::Transferring { .. } | Install::Installing { .. }, _) => "Installing",
        (_, Patch::Downloading { .. } | Patch::Applying { .. }) => "Updating",
        _ => "Starting",
    };
    let percent = format!("{word} {:.0}%", done * 100.0);
    Some(
        row()
            .key("activity")
            .role("button")
            .label(percent.clone())
            .focusable(true)
            .h(32.0)
            .px(10.0)
            .gap(10.0)
            .radius(6.0)
            .center_y()
            .hover_fill(tokens::VELLUM_100.color().alpha(0.06))
            .focus_ring(2.0, 0.0, tokens::BRASS_300.color())
            .on_press(|s: &mut State| s.page = Page::Play)
            .child(mark(Mark::Active, 12.0))
            .child(
                text(percent)
                    .font(type_::META)
                    .color(tokens::VELLUM_300.color()),
            )
            .child(el().w(64.0).child(progress(
                "activity/bar",
                "Progress".to_owned(),
                done,
                tokens::BRASS_400.color(),
            ))),
    )
}

fn account_chip(s: &State, narrow: bool) -> El {
    let (name, state) = match s.session {
        Session::SignedIn => ("Rowan Vale", "Online"),
        Session::SignedOut => ("Signed out", "Sign in"),
    };
    let chip = row()
        .key("nav/account")
        .role("button")
        .label(format!("Account: {name}"))
        .help(format!("Account: {name}"))
        .focusable(true)
        .h(40.0)
        .pl(4.0)
        .pr(if narrow { 4.0 } else { 10.0 })
        .gap(10.0)
        .radius(20.0)
        .center_y()
        .fill(if s.page == Page::Account {
            tokens::INK_800.color()
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(tokens::INK_800.color())
        .focus_ring(2.0, 0.0, tokens::BRASS_300.color())
        .motion(tokens::motion::STATE_CHANGE)
        .on_press(|s: &mut State| s.page = Page::Account)
        .child(monogram(
            if s.session == Session::SignedIn {
                "RV"
            } else {
                "—"
            },
            32.0,
        ));
    if narrow {
        return chip;
    }
    chip.child(
        col()
            .gap(0.0)
            .child(
                text(name)
                    .font(type_::LABEL)
                    .color(tokens::VELLUM_100.color()),
            )
            .child(
                text(state)
                    .font(type_::CAPTION)
                    .color(tokens::VELLUM_500.color()),
            ),
    )
}

/// `Ctrl+1` to `Ctrl+5` open the sections; Escape closes an overlay.
pub(crate) fn on_key(s: &mut State, event: &rune::KeyEvent, _: &mut Tx) -> bool {
    if event.key == rune::Key::Escape && s.overlay != Overlay::None {
        s.overlay = Overlay::None;
        return true;
    }
    let Some(page) = Page::NAV
        .into_iter()
        .find(|page| page.shortcut().is_some_and(|digit| event.is_command(digit)))
    else {
        return false;
    };
    s.page = page;
    s.overlay = Overlay::None;
    true
}

/// A page title in the serif, with whatever the page controls on its right.
pub(super) fn page_header(title: &'static str, side: Option<El>) -> El {
    let mut header = row()
        .key("page/header")
        .h(48.0)
        .center_y()
        .child(
            text(title)
                .font(type_::DISPLAY_LG)
                .color(tokens::VELLUM_100.color()),
        )
        .child(spacer());
    if let Some(side) = side {
        header = header.child(side);
    }
    header
}

/// The shell of every page but Play: a scrolling column on the page margin.
pub(super) fn page_shell(key: &'static str, margin: f32, children: Vec<El>) -> El {
    let mut page = col()
        .key(key)
        .w_full()
        .px(margin)
        .pt(32.0)
        .pb(40.0)
        .gap(24.0);
    for child in children {
        page = page.child(child);
    }
    col()
        .key(format!("{key}/scroll"))
        .w_full()
        .scroll(rune::ScrollSpec::default())
        .child(page)
}
