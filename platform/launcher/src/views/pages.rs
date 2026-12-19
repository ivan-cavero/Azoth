//! The pages behind the top bar's other tabs: News, Updates, Settings, Account and About.

use rune::{Color, El, col, el, row, spacer, text};

use super::play::{sky, thumb};
use super::{page_header, page_shell};
use crate::art;
use crate::components::{
    Emphasis, Icon, Mark, Size, button, button_with, card, card_title, emblem, fact, fact_words,
    keycap, mark, monogram, progress, rule, segmented, setting, setting_path, switch,
};
use crate::data::{self, CHARACTERS, NEWS, RELEASES, game};
use crate::state::{
    Install, Launch, LauncherUpdate, OnLaunch, Page, Patch, Session, Source, Speed, State,
    time_left,
};
use crate::tokens::{self, radius, type_};

// --- News ---------------------------------------------------------------------------------

pub(super) fn news(s: &State, margin: f32) -> El {
    let mut list = col()
        .key("news/list")
        .role("tablist")
        .label("Articles")
        .w(340.0)
        .gap(4.0);
    for (i, article) in NEWS.iter().enumerate() {
        let on = s.article == i;
        list = list.child(
            row()
                .key(format!("news/item-{i}"))
                .role("tab")
                .label(article.title)
                .checked(on)
                .focusable(true)
                .padding(8.0)
                .gap(12.0)
                .radius(radius::CARD)
                .center_y()
                .fill(if on {
                    tokens::INK_850.color()
                } else {
                    Color::TRANSPARENT
                })
                .border(
                    1.0,
                    if on {
                        tokens::hairline()
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .hover_fill(tokens::INK_850.color())
                .focus_ring(2.0, 0.0, tokens::BRASS_300.color())
                .motion(tokens::motion::STATE_CHANGE)
                .on_press(move |s: &mut State| s.article = i)
                .child(thumb(article.art, 88.0, 60.0))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(4.0)
                        .child(
                            text(format!("{} · {}", article.kind, article.date))
                                .font(type_::META)
                                .color(tokens::VELLUM_500.color())
                                .truncate(),
                        )
                        .child(
                            text(article.title)
                                .wrap()
                                .max_lines(2)
                                .font(type_::LABEL)
                                .color(tokens::VELLUM_100.color()),
                        ),
                ),
        );
    }
    let article = &NEWS[s.article.min(NEWS.len() - 1)];
    let kind = article.art;
    let mut reading = col()
        .key("news/article")
        .role("article")
        .label(article.title)
        .grow(1.0)
        .min_w(0.0)
        .gap(16.0)
        .child(
            el().h(200.0)
                .w_full()
                .radius(radius::CARD)
                .clip_rounded(radius::CARD)
                .linear_gradient(std::f32::consts::PI, sky())
                .border(1.0, tokens::hairline())
                .shape_with(move |size, _| art::thumbnail(kind, size[0], size[1])),
        )
        .child(
            text(format!("{} · {}", article.kind, article.date))
                .font(type_::META)
                .color(tokens::BRASS_400.color()),
        )
        .child(
            text(article.title)
                .wrap()
                .font(type_::DISPLAY_LG)
                .color(tokens::VELLUM_100.color())
                .max_w(640.0),
        )
        .child(
            text(article.lede)
                .wrap()
                .font(type_::BODY)
                .color(tokens::VELLUM_100.color())
                .max_w(640.0),
        );
    for paragraph in article.body {
        reading = reading.child(
            text(paragraph)
                .wrap()
                .font(type_::BODY)
                .color(tokens::VELLUM_300.color())
                .max_w(640.0),
        );
    }
    page_shell(
        "news",
        margin,
        vec![
            page_header("News", None),
            row().gap(32.0).items_start().child(list).child(reading),
        ],
    )
}

// --- Updates ------------------------------------------------------------------------------

fn pick_release(s: &mut State, i: usize) {
    s.release = i;
}

fn pick_speed(s: &mut State, i: usize) {
    s.speed = Speed::ALL[i];
}

fn speed_control(s: &State, key: &'static str) -> El {
    let labels = Speed::ALL.map(Speed::label);
    let chosen = Speed::ALL
        .iter()
        .position(|speed| *speed == s.speed)
        .unwrap_or(0);
    segmented(key, "Download speed", &labels, chosen, pick_speed)
}

/// The newest version the launcher knows of: a newer one is known only once a check found it.
fn latest(s: &State) -> &'static str {
    match s.patch {
        Patch::Available | Patch::Downloading { .. } | Patch::Applying { .. } => game::NEXT_VERSION,
        Patch::Current | Patch::Checking { .. } => s.version,
    }
}

fn game_card(s: &State) -> El {
    let latest = latest(s);
    let (status_mark, word) = match (s.install, s.patch) {
        (Install::Missing, _) => (Mark::Pending, "Not installed"),
        (Install::Transferring { .. } | Install::Installing { .. }, _) => {
            (Mark::Active, "Installing")
        }
        (_, Patch::Current) => (Mark::Ok, "Up to date"),
        (_, Patch::Checking { .. }) => (Mark::Active, "Checking"),
        (_, Patch::Available) => (Mark::Held, "Update available"),
        (_, Patch::Downloading { .. } | Patch::Applying { .. }) => (Mark::Active, "Updating"),
    };
    let mut card = card()
        .key("updates/game")
        .child(
            card_title("Everfall").child(mark(status_mark, 12.0)).child(
                text(word)
                    .font(type_::META)
                    .color(tokens::VELLUM_300.color()),
            ),
        )
        .child(
            col()
                .child(fact(
                    "Installed version",
                    if s.installed() {
                        s.version.to_owned()
                    } else {
                        "—".to_owned()
                    },
                ))
                .child(fact("Latest version", latest.to_owned()))
                .child(fact("Install folder", game::FOLDERS[s.folder].to_owned())),
        );
    let controls = match s.patch {
        _ if s.install == Install::Missing => row().child(
            button_with(
                "updates/install",
                "Install",
                Some(Icon::Download),
                Emphasis::Primary,
                Size::Regular,
            )
            .on_press(|s: &mut State| s.overlay = crate::state::Overlay::Install),
        ),
        Patch::Current => row()
            .gap(12.0)
            .center_y()
            .child(
                button_with(
                    "updates/check",
                    "Check for updates",
                    Some(Icon::Refresh),
                    Emphasis::Secondary,
                    Size::Regular,
                )
                .on_press(State::check_for_updates),
            )
            .child(
                text(if s.checked {
                    "Checked this session"
                } else {
                    "Not checked yet"
                })
                .font(type_::META)
                .color(tokens::VELLUM_500.color()),
            ),
        Patch::Checking { done } => col()
            .gap(8.0)
            .child(progress(
                "updates/bar",
                "Checking for updates".to_owned(),
                done,
                tokens::VERDIGRIS_400.color(),
            ))
            .child(
                text("Checking for updates…")
                    .font(type_::META)
                    .color(tokens::VELLUM_300.color()),
            ),
        Patch::Available => row()
            .gap(12.0)
            .center_y()
            .child(
                button_with(
                    "updates/apply",
                    "Update now",
                    Some(Icon::Download),
                    Emphasis::Primary,
                    Size::Regular,
                )
                .on_press(State::begin_patch),
            )
            .child(
                text(format!("{:.1} GB to download", game::PATCH_GB))
                    .font(type_::META)
                    .color(tokens::VELLUM_300.color()),
            ),
        Patch::Downloading { done, paused } => {
            let t = s.transfer();
            let figures = t.map_or(String::new(), |t| {
                if t.paused {
                    format!("{:.1} of {:.1} GB · paused", t.done_gb, t.total_gb)
                } else {
                    format!(
                        "{:.1} of {:.1} GB · {}",
                        t.done_gb,
                        t.total_gb,
                        time_left(t.seconds_left)
                    )
                }
            });
            col()
                .gap(8.0)
                .child(progress(
                    "updates/bar",
                    "Update download".to_owned(),
                    done,
                    if paused {
                        tokens::VELLUM_500.color()
                    } else {
                        tokens::BRASS_400.color()
                    },
                ))
                .child(
                    row()
                        .gap(12.0)
                        .center_y()
                        .child(
                            text(figures)
                                .font(type_::META)
                                .color(tokens::VELLUM_300.color()),
                        )
                        .child(spacer())
                        .child(
                            button(
                                "updates/pause",
                                if paused { "Resume" } else { "Pause" },
                                Emphasis::Secondary,
                                Size::Small,
                            )
                            .on_press(State::toggle_pause),
                        ),
                )
        }
        Patch::Applying { .. } if s.launch != Launch::Idle => row().gap(12.0).center_y().child(
            text(format!(
                "{} is downloaded · it applies when the game closes",
                game::NEXT_VERSION
            ))
            .font(type_::META)
            .color(tokens::VELLUM_300.color()),
        ),
        Patch::Applying { done } => col()
            .gap(8.0)
            .child(progress(
                "updates/bar",
                "Applying the update".to_owned(),
                done,
                tokens::VERDIGRIS_400.color(),
            ))
            .child(
                text("Applying the update…")
                    .font(type_::META)
                    .color(tokens::VELLUM_300.color()),
            ),
    };
    card = card.child(controls);
    card
}

fn launcher_card(s: &State) -> El {
    let (glyph, status) = match s.launcher_update {
        LauncherUpdate::Current if s.launcher_checked => (Mark::Ok, "Up to date"),
        LauncherUpdate::Current => (Mark::Pending, "Not checked"),
        LauncherUpdate::Checking { .. } => (Mark::Pending, "Checking…"),
        LauncherUpdate::Available => (Mark::Held, "Update available"),
        LauncherUpdate::Ready => (Mark::Held, "Restart to apply"),
    };
    let card = card()
        .key("updates/launcher")
        .child(
            card_title("Launcher").child(mark(glyph, 12.0)).child(
                text(status)
                    .font(type_::META)
                    .color(tokens::VELLUM_300.color()),
            ),
        )
        .child(fact("Version", s.launcher_version.to_owned()));
    let action = |line: String, key: &'static str, label: &'static str, on: fn(&mut State)| {
        row()
            .gap(12.0)
            .center_y()
            .child(
                text(line)
                    .grow(1.0)
                    .min_w(0.0)
                    .font(type_::BODY_SM)
                    .color(tokens::VELLUM_300.color()),
            )
            .child(button(key, label, Emphasis::Secondary, Size::Small).on_press(on))
    };
    match s.launcher_update {
        LauncherUpdate::Current if s.launcher_checked => card,
        LauncherUpdate::Current => card.child(action(
            "Not checked yet".to_owned(),
            "updates/launcher-check",
            "Check now",
            State::check_launcher,
        )),
        LauncherUpdate::Checking { .. } => card,
        LauncherUpdate::Available => card.child(action(
            format!("{} is available", game::LAUNCHER_NEXT),
            "updates/launcher-download",
            "Download",
            State::download_launcher,
        )),
        LauncherUpdate::Ready => card.child(action(
            format!("{} is downloaded and ready", game::LAUNCHER_NEXT),
            "updates/restart",
            "Restart now",
            State::restart_launcher,
        )),
    }
}

fn automatic_card(s: &State) -> El {
    card()
        .key("updates/auto")
        .child(card_title("Automatic updates"))
        .child(setting(
            "Update the game automatically",
            "Checks when the launcher starts, then downloads and applies what it finds",
            switch(
                "updates/auto-game",
                "Update the game automatically",
                s.auto_update,
            )
            .on_press(State::toggle_auto_update),
        ))
        .child(setting(
            "Download while playing",
            "Updates download in the background and apply when the game closes",
            switch("updates/background", "Download while playing", s.background)
                .on_press(|s: &mut State| s.background = !s.background),
        ))
        .child(setting(
            "Update the launcher automatically",
            "Checks when the launcher starts and downloads it, ready for a restart",
            switch(
                "updates/auto-launcher",
                "Update the launcher automatically",
                s.launcher_auto,
            )
            .on_press(State::toggle_launcher_auto),
        ))
        .child(rule())
        .child(
            row()
                .gap(16.0)
                .center_y()
                .child(
                    text("Download speed")
                        .grow(1.0)
                        .min_w(0.0)
                        .font(type_::LABEL)
                        .color(tokens::VELLUM_100.color()),
                )
                .child(speed_control(s, "updates/speed")),
        )
}

fn release_notes(s: &State) -> El {
    // Releases are listed newest first; versions compare as text while they stay x.y.z.
    let known: Vec<&data::Release> = RELEASES
        .iter()
        .filter(|release| release.version <= latest(s))
        .collect();
    let chosen = s.release.min(known.len() - 1);
    let release = known[chosen];
    let versions: Vec<&'static str> = known.iter().map(|release| release.version).collect();
    let mut notes = card()
        .key("updates/notes")
        .grow(1.0)
        .min_w(0.0)
        .gap(20.0)
        .child(card_title("Release notes").child(segmented(
            "updates/versions",
            "Version",
            &versions,
            chosen,
            pick_release,
        )))
        .child(
            col()
                .gap(4.0)
                .child(
                    text(release.title)
                        .font(type_::HEADLINE)
                        .color(tokens::VELLUM_100.color()),
                )
                .child(
                    text(if release.version == s.version {
                        format!("Version {} · {} · installed", release.version, release.date)
                    } else {
                        format!("Version {} · {}", release.version, release.date)
                    })
                    .font(type_::META)
                    .color(tokens::VELLUM_500.color()),
                ),
        );
    for (group, items) in release.groups {
        let mut list = col().role("list").label(group).gap(6.0);
        for item in items {
            list = list.child(
                row()
                    .role("listitem")
                    .label(item)
                    .gap(12.0)
                    .child(
                        el().size(5.0, 5.0)
                            .mt(8.0)
                            .radius(1.0)
                            .fill(tokens::BRASS_400.color()),
                    )
                    .child(
                        text(item)
                            .wrap()
                            .grow(1.0)
                            .min_w(0.0)
                            .font(type_::BODY_SM)
                            .color(tokens::VELLUM_300.color()),
                    ),
            );
        }
        notes = notes.child(
            col()
                .gap(8.0)
                .child(
                    text(group)
                        .font(type_::LABEL)
                        .color(tokens::VELLUM_100.color()),
                )
                .child(list),
        );
    }
    notes
}

pub(super) fn updates(s: &State, margin: f32) -> El {
    let left = col()
        .w(400.0)
        .gap(16.0)
        .child(game_card(s))
        .child(launcher_card(s))
        .child(automatic_card(s));
    page_shell(
        "updates",
        margin,
        vec![
            page_header("Updates", None),
            row()
                .gap(24.0)
                .items_start()
                .child(left)
                .child(release_notes(s)),
        ],
    )
}

// --- Settings -----------------------------------------------------------------------------

fn pick_on_launch(s: &mut State, i: usize) {
    s.on_launch = OnLaunch::ALL[i];
}

pub(super) fn settings(s: &State, margin: f32) -> El {
    // While playing or updating the buttons stay visible but disabled, and the row says why.
    let busy = s.files_busy();
    let installed = busy.is_none();
    let verify = if installed {
        button(
            "settings/verify",
            "Verify files",
            Emphasis::Secondary,
            Size::Small,
        )
        .on_press(State::repair)
    } else {
        crate::components::button_disabled("settings/verify", "Verify files", Size::Small)
    };
    let uninstall = if installed {
        button(
            "settings/uninstall",
            "Uninstall",
            Emphasis::Secondary,
            Size::Small,
        )
        .on_press(State::uninstall)
    } else {
        crate::components::button_disabled("settings/uninstall", "Uninstall", Size::Small)
    };
    let game_card = card()
        .key("settings/game")
        .child(card_title("Game"))
        .child(setting_path(
            "Install folder",
            game::FOLDERS[s.folder],
            button_with(
                "settings/folder",
                "Change",
                Some(Icon::Folder),
                Emphasis::Secondary,
                Size::Small,
            )
            .on_press(|s: &mut State| s.folder = (s.folder + 1) % game::FOLDERS.len()),
        ))
        .child(rule())
        .child(setting(
            "Verify and repair",
            busy.unwrap_or("Checks every file against the release and replaces any that differ"),
            verify,
        ))
        .child(rule())
        .child(setting(
            "Uninstall",
            busy.unwrap_or("Removes the Everfall files. Your New World install is not touched."),
            uninstall,
        ));
    let linked = if s.original_linked {
        row().gap(8.0).center_y().child(mark(Mark::Ok, 12.0)).child(
            text("Linked")
                .font(type_::META)
                .color(tokens::VELLUM_300.color()),
        )
    } else {
        row()
            .gap(8.0)
            .center_y()
            .child(mark(Mark::Pending, 12.0))
            .child(
                text("Not linked")
                    .font(type_::META)
                    .color(tokens::VELLUM_500.color()),
            )
    };
    let original_card = card()
        .key("settings/original")
        .child(card_title("New World install").child(icon_shield()))
        .child(setting_path("Location", game::ORIGINAL, linked))
        .child(rule())
        .child(setting(
            "Copy game files from it",
            "Installs and repairs copy from this folder instead of downloading",
            switch("settings/use-original", "Copy game files from it", s.source == Source::Original).on_press(|s: &mut State| {
                s.source = if s.source == Source::Original { Source::Download } else { Source::Original };
            }),
        ))
        .child(
            text("Everfall only reads this folder to copy the files you own. It never writes to it, moves it or starts it.")
                .wrap()
                .font(type_::BODY_SM)
                .color(tokens::VELLUM_500.color()),
        );
    let downloads_card = card()
        .key("settings/downloads")
        .child(card_title("Downloads"))
        .child(setting(
            "Update the game automatically",
            "Checks when the launcher starts, then downloads and applies what it finds",
            switch(
                "settings/auto-game",
                "Update the game automatically",
                s.auto_update,
            )
            .on_press(State::toggle_auto_update),
        ))
        .child(rule())
        .child(setting(
            "Download speed",
            "Limits every download, game and launcher",
            speed_control(s, "settings/speed"),
        ));
    let on_launch = OnLaunch::ALL.map(OnLaunch::label);
    let chosen = OnLaunch::ALL
        .iter()
        .position(|o| *o == s.on_launch)
        .unwrap_or(0);
    let launcher_card = card()
        .key("settings/launcher")
        .child(card_title("Launcher"))
        .child(setting(
            "Start with Windows",
            "Opens minimized, so updates are ready before you play",
            switch("settings/start", "Start with Windows", s.start_with_windows)
                .on_press(|s: &mut State| s.start_with_windows = !s.start_with_windows),
        ))
        .child(rule())
        .child(setting(
            "When the game starts",
            "What the launcher does while you play",
            segmented(
                "settings/on-launch",
                "When the game starts",
                &on_launch,
                chosen,
                pick_on_launch,
            ),
        ));
    let notice = text("Unofficial fan project. Not affiliated with Amazon or Amazon Games.")
        .font(type_::BODY_SM)
        .color(tokens::VELLUM_500.color());
    let column = col()
        .key("settings/cards")
        .max_w(760.0)
        .w_full()
        .gap(16.0)
        .child(game_card)
        .child(original_card)
        .child(downloads_card)
        .child(launcher_card)
        .child(notice);
    page_shell(
        "settings",
        margin,
        vec![page_header("Settings", None), column],
    )
}

fn icon_shield() -> El {
    row()
        .gap(6.0)
        .center_y()
        .child(crate::components::icon(
            Icon::Shield,
            tokens::VERDIGRIS_400.color(),
        ))
        .child(
            text("Read-only")
                .font(type_::META)
                .color(tokens::VERDIGRIS_400.color()),
        )
}

// --- Account ------------------------------------------------------------------------------

pub(super) fn account(s: &State, margin: f32) -> El {
    if s.session == Session::SignedOut {
        let panel = card()
            .key("account/sign-in-card")
            .w(440.0)
            .padding(32.0)
            .gap(16.0)
            .child(emblem(40.0))
            .child(text("Sign in to Everfall").font(type_::HEADLINE).color(tokens::VELLUM_100.color()))
            .child(
                text("Your characters and worlds appear once you sign in. This prototype asks for no password and stores none.")
                    .wrap()
                    .font(type_::BODY_SM)
                    .color(tokens::VELLUM_300.color()),
            )
            .child(
                row().child(
                    button("account/sign-in", "Sign in", Emphasis::Primary, Size::Regular)
                        .default_button()
                        .on_press(|s: &mut State| s.session = Session::SignedIn),
                ),
            );
        return page_shell("account", margin, vec![page_header("Account", None), panel]);
    }
    let profile = card().key("account/profile").child(
        row()
            .gap(16.0)
            .center_y()
            .child(monogram("RV", 56.0))
            .child(
                col()
                    .gap(4.0)
                    .child(
                        text("Rowan Vale")
                            .font(type_::HEADLINE)
                            .color(tokens::VELLUM_100.color()),
                    )
                    .child(
                        text("Signed in · Europe · member since 2026-03-02")
                            .font(type_::META)
                            .color(tokens::VELLUM_500.color()),
                    ),
            ),
    );
    let mut characters = col()
        .key("account/characters")
        .role("list")
        .label("Characters")
        .gap(4.0);
    for (i, character) in CHARACTERS.iter().enumerate() {
        let world = data::SERVERS
            .iter()
            .find(|server| server.name == character.world)
            .map_or("ashfall", |server| server.id);
        characters = characters.child(
            row()
                .key(format!("account/character-{i}"))
                .role("listitem")
                .label(format!(
                    "{}, level {}, {}",
                    character.name, character.level, character.world
                ))
                .h(64.0)
                .px(12.0)
                .gap(14.0)
                .radius(radius::CONTROL)
                .center_y()
                .hover_fill(tokens::INK_800.color())
                .child(monogram(character.initials, 40.0))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(character.name)
                                .font(type_::LABEL)
                                .color(tokens::VELLUM_100.color()),
                        )
                        .child(
                            text(format!(
                                "Level {} · {} · last played {}",
                                character.level, character.world, character.last_played
                            ))
                            .font(type_::META)
                            .color(tokens::VELLUM_500.color())
                            .truncate(),
                        ),
                )
                .child(
                    button_with(
                        if i == 0 {
                            "account/play-0"
                        } else if i == 1 {
                            "account/play-1"
                        } else {
                            "account/play-2"
                        },
                        "Play",
                        Some(Icon::ChevronRight),
                        Emphasis::Quiet,
                        Size::Small,
                    )
                    .label(format!("Play {} on {}", character.name, character.world))
                    .on_press(move |s: &mut State| {
                        s.select_server(world);
                        s.page = Page::Play;
                    }),
                ),
        );
    }
    let left = col().grow(1.0).min_w(0.0).gap(16.0).child(profile).child(
        card()
            .key("account/characters-card")
            .child(card_title("Characters"))
            .child(characters),
    );
    let security = card()
        .key("account/security")
        .w(320.0)
        .child(card_title("Security"))
        .child(setting(
            "Remember this device",
            "Windows keeps the session encrypted for this user",
            switch(
                "account/remember",
                "Remember this device",
                s.remember_device,
            )
            .on_press(|s: &mut State| s.remember_device = !s.remember_device),
        ))
        .child(rule())
        .child(fact_words("Two-step sign-in", "On"))
        .child(fact("Last sign-in", "2026-12-19 18:42".to_owned()))
        .child(
            row().child(
                button(
                    "account/sign-out",
                    "Sign out",
                    Emphasis::Secondary,
                    Size::Regular,
                )
                .on_press(|s: &mut State| s.session = Session::SignedOut),
            ),
        );
    page_shell(
        "account",
        margin,
        vec![
            page_header("Account", None),
            row().gap(24.0).items_start().child(left).child(security),
        ],
    )
}

// --- About --------------------------------------------------------------------------------

fn shortcut(keys: &'static str, what: &'static str) -> El {
    row()
        .h(32.0)
        .gap(16.0)
        .center_y()
        .child(row().w(84.0).child(keycap(keys)))
        .child(
            text(what)
                .font(type_::BODY_SM)
                .color(tokens::VELLUM_300.color()),
        )
}

pub(super) fn about(margin: f32) -> El {
    let mut reading = col()
        .key("about/reading")
        .grow(1.0)
        .min_w(0.0)
        .max_w(600.0)
        .gap(16.0);
    for paragraph in [
        "Everfall is a fan preservation project for people who already own New World. This launcher installs, updates and starts the Everfall client from the copy you own.",
        "This build is a prototype. Worlds, news, sizes and progress are sample values: nothing is downloaded, nothing is installed, and Play does not start the game. Only your world choice is saved, on this PC.",
    ] {
        reading = reading.child(
            text(paragraph)
                .wrap()
                .font(type_::BODY)
                .color(tokens::VELLUM_300.color()),
        );
    }
    let credits = card()
        .key("about/credits")
        .gap(4.0)
        .child(card_title("Credits"))
        .child(fact(
            "Launcher",
            format!("{} · prototype", game::LAUNCHER_VERSION),
        ))
        .child(fact_words("Interface", "Rune · MIT"))
        .child(fact_words(
            "Typefaces",
            "Newsreader and Inter · SIL OFL 1.1",
        ))
        .child(fact_words("Key art", "Drawn in code for this launcher"));
    reading = reading.child(credits).child(
        text("Unofficial fan project. Not affiliated with Amazon or Amazon Games. It uses no New World images, logos or fonts.")
            .wrap()
            .font(type_::BODY_SM)
            .color(tokens::VELLUM_500.color()),
    );
    let shortcuts = card()
        .key("about/shortcuts")
        .w(320.0)
        .gap(4.0)
        .child(card_title("Shortcuts"))
        .child(shortcut("Ctrl 1–5", "Open a section"))
        .child(shortcut("Enter", "Play, or confirm a sheet"))
        .child(shortcut("Esc", "Close a panel"))
        .child(shortcut("Tab", "Next control"))
        .child(shortcut("Space", "Press the focused control"));
    page_shell(
        "about",
        margin,
        vec![
            page_header("About", None),
            row()
                .gap(32.0)
                .items_start()
                .child(reading)
                .child(shortcuts),
        ],
    )
}
