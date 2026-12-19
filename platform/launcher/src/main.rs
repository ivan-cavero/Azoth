//! Everfall launcher: a native prototype built on Rune.
//!
//! Install, update and play are simulated with sample data; it downloads nothing and never
//! starts the game. The only file it writes is the saved world choice (`prefs`). The design
//! source of truth is the repository's root `DESIGN.md`.
//!
//! Headless previews (debug builds include Rune's CLI):
//! `everfall-launcher --snap preview/play.png --scene play --settle`.

#![forbid(unsafe_code)]

mod art;
mod components;
mod data;
mod prefs;
mod state;
mod tokens;
mod views;

use rune::AppSpec;
use state::{Install, Launch, LauncherUpdate, Overlay, Page, Patch, Session, Source, State};

/// Bundled faces (SIL OFL 1.1, licences beside them). Passing any font replaces rune's own
/// Inter, so Inter is bundled too.
const FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/Inter-VF.ttf"),
    include_bytes!("../assets/fonts/Newsreader-VF.ttf"),
];

/// A scene name and the edit that sets it up, from the sample defaults.
type Scene = (&'static str, fn(&mut State));

/// Named sample states for `--scene`. Each starts from the defaults, so a saved world
/// choice never changes a preview.
const SCENES: &[Scene] = &[
    ("play", |s| *s = State::default()),
    ("play-maintenance", |s| {
        *s = State {
            server: "emberfen",
            ..State::default()
        }
    }),
    ("not-installed", |s| {
        *s = State {
            install: Install::Missing,
            patch: Patch::Current,
            ..State::default()
        }
    }),
    ("install-sheet", |s| {
        *s = State {
            install: Install::Missing,
            overlay: Overlay::Install,
            ..State::default()
        }
    }),
    ("install-no-space", |s| {
        *s = State {
            install: Install::Missing,
            overlay: Overlay::Install,
            folder: 1,
            ..State::default()
        }
    }),
    ("downloading", |s| {
        *s = State {
            install: Install::Transferring {
                done: 0.38,
                paused: false,
            },
            source: Source::Download,
            ..State::default()
        };
    }),
    ("paused", |s| {
        *s = State {
            install: Install::Transferring {
                done: 0.38,
                paused: true,
            },
            source: Source::Download,
            ..State::default()
        };
    }),
    ("installing", |s| {
        *s = State {
            install: Install::Installing {
                done: 0.64,
                repair: false,
            },
            ..State::default()
        }
    }),
    ("update-available", |s| {
        *s = State {
            patch: Patch::Available,
            auto_update: false,
            ..State::default()
        }
    }),
    ("updating", |s| {
        *s = State {
            patch: Patch::Downloading {
                done: 0.55,
                paused: false,
            },
            ..State::default()
        }
    }),
    ("playing", |s| {
        *s = State {
            launch: Launch::Playing,
            ..State::default()
        }
    }),
    ("servers", |s| {
        *s = State {
            overlay: Overlay::Servers,
            ..State::default()
        }
    }),
    ("servers-americas", |s| {
        *s = State {
            overlay: Overlay::Servers,
            region: Some(data::Region::Americas),
            server: "cindervale",
            ..State::default()
        };
    }),
    ("news", |s| {
        *s = State {
            page: Page::News,
            ..State::default()
        }
    }),
    ("news-maintenance", |s| {
        *s = State {
            page: Page::News,
            article: 2,
            ..State::default()
        }
    }),
    // The Updates scenes show the page after the checks at start have run.
    ("updates", |s| {
        *s = State {
            page: Page::Updates,
            checked: true,
            launcher_checked: true,
            launcher_update: LauncherUpdate::Ready,
            ..State::default()
        }
    }),
    ("updates-downloading", |s| {
        *s = State {
            page: Page::Updates,
            patch: Patch::Downloading {
                done: 0.55,
                paused: false,
            },
            checked: true,
            launcher_checked: true,
            launcher_update: LauncherUpdate::Ready,
            ..State::default()
        };
    }),
    ("settings", |s| {
        *s = State {
            page: Page::Settings,
            ..State::default()
        }
    }),
    ("account", |s| {
        *s = State {
            page: Page::Account,
            ..State::default()
        }
    }),
    ("signed-out", |s| {
        *s = State {
            page: Page::Account,
            session: Session::SignedOut,
            ..State::default()
        }
    }),
    ("about", |s| {
        *s = State {
            page: Page::About,
            ..State::default()
        }
    }),
];

fn poll(s: &mut State, now: f64, _: &mut rune::Tx) -> bool {
    s.advance(now)
}

fn spec() -> AppSpec<State> {
    AppSpec {
        min_size: Some((960.0, 640.0)),
        scenes: SCENES,
        fonts: FONTS,
        families: (tokens::BODY_FAMILY, "ui-monospace"),
        poll: Some(poll),
        on_key: Some(views::on_key),
        ..AppSpec::new("Everfall", (1280.0, 800.0), State::load, views::root)
    }
}

fn main() {
    rune::run(spec());
}

#[cfg(test)]
mod tests;
