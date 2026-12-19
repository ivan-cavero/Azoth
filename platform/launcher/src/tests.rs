//! Headless interaction tests: real layout, real input routing, no window.

use rune::{Env, Key, KeyEvent, Mods, Runtime};

use crate::state::{Install, Launch, LauncherUpdate, Overlay, Page, Patch, Session, Source, State};
use crate::views;

fn runtime_at(state: State, size: (f32, f32)) -> Runtime<State> {
    let env = Env {
        system_dark: true,
        scale: 1.0,
    };
    let mut rt = Runtime::new(state, views::root, size, env);
    // The window wires this from `AppSpec::on_key`; a headless runtime takes it directly.
    rt.on_key = Some(views::on_key);
    rt.poll = Some(crate::poll);
    rt.frame(0.0);
    rt
}

fn runtime(state: State) -> Runtime<State> {
    runtime_at(state, (1280.0, 800.0))
}

fn settle(rt: &mut Runtime<State>) {
    for _ in 0..4 {
        rt.frame(1.0 / 60.0);
    }
}

fn press(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt
        .find(key)
        .unwrap_or_else(|| unreachable!("no element keyed {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

fn key(rt: &mut Runtime<State>, key: Key, cmd: bool) {
    rt.key(KeyEvent {
        key,
        mods: Mods {
            cmd,
            ctrl: cmd,
            ..Mods::default()
        },
    });
    settle(rt);
}

#[test]
fn every_section_opens_from_the_top_bar() {
    let mut rt = runtime(State::default());
    for page in Page::NAV.into_iter().rev() {
        press(&mut rt, page.key());
        assert_eq!(rt.state.page, page);
    }
    press(&mut rt, "nav/account");
    assert_eq!(rt.state.page, Page::Account);
}

#[test]
fn ctrl_digits_switch_sections_and_escape_closes_the_world_list() {
    let mut rt = runtime(State::default());
    key(&mut rt, Key::Command('3'), true);
    assert_eq!(rt.state.page, Page::Updates);
    key(&mut rt, Key::Command('1'), true);
    assert_eq!(rt.state.page, Page::Play);
    press(&mut rt, "dock/world");
    assert_eq!(rt.state.overlay, Overlay::Servers);
    key(&mut rt, Key::Escape, false);
    assert_eq!(rt.state.overlay, Overlay::None);
}

#[test]
fn enter_presses_play() {
    let mut rt = runtime(State::default());
    key(&mut rt, Key::Enter, false);
    assert!(matches!(rt.state.launch, Launch::Starting { .. }));
}

#[test]
fn space_toggles_the_focused_switch() {
    let mut rt = runtime(State {
        page: Page::Updates,
        ..State::default()
    });
    rt.focus_by_role("switch", "Download while playing");
    key(&mut rt, Key::Text(" ".to_owned()), false);
    assert!(!rt.state.background);
}

#[test]
fn picking_a_world_saves_it_closes_the_list_and_marks_it_recent() {
    let mut rt = runtime(State::default());
    press(&mut rt, "dock/world");
    press(&mut rt, "server/greywater");
    assert_eq!(rt.state.server, "greywater");
    assert_eq!(rt.state.overlay, Overlay::None);
    assert_eq!(rt.state.recent[0], "greywater");
}

#[test]
fn the_star_toggles_a_favorite_without_choosing_the_world() {
    let mut rt = runtime(State {
        overlay: Overlay::Servers,
        ..State::default()
    });
    press(&mut rt, "star/thornhold");
    assert!(rt.state.favorites.contains(&"thornhold"));
    assert_eq!(rt.state.server, "ashfall");
    assert_eq!(rt.state.overlay, Overlay::Servers);
}

#[test]
fn the_region_filter_shows_only_that_region() {
    let mut rt = runtime(State {
        overlay: Overlay::Servers,
        ..State::default()
    });
    assert!(rt.find("server/tidecaller").is_some());
    press(&mut rt, "servers/region/1");
    assert!(rt.find("server/greywater").is_some());
    assert!(rt.find("server/tidecaller").is_none());
    assert!(rt.find("server/cindervale").is_none());
}

#[test]
fn install_from_the_dock_through_the_sheet() {
    let mut rt = runtime(State {
        install: Install::Missing,
        ..State::default()
    });
    press(&mut rt, "dock/play");
    assert_eq!(rt.state.overlay, Overlay::Install);
    press(&mut rt, "install/source-download");
    assert_eq!(rt.state.source, Source::Download);
    press(&mut rt, "install/confirm");
    assert_eq!(rt.state.overlay, Overlay::None);
    assert!(matches!(
        rt.state.install,
        Install::Transferring { paused: false, .. }
    ));
    press(&mut rt, "dock/play");
    assert!(matches!(
        rt.state.install,
        Install::Transferring { paused: true, .. }
    ));
    press(&mut rt, "dock/play");
    assert!(matches!(
        rt.state.install,
        Install::Transferring { paused: false, .. }
    ));
}

#[test]
fn a_folder_without_space_blocks_the_install() {
    let mut rt = runtime(State {
        install: Install::Missing,
        overlay: Overlay::Install,
        ..State::default()
    });
    press(&mut rt, "install/change-folder");
    assert_eq!(rt.state.folder, 1);
    press(&mut rt, "install/confirm");
    assert_eq!(rt.state.install, Install::Missing);
}

#[test]
fn an_available_update_takes_the_play_button() {
    let mut rt = runtime(State {
        patch: Patch::Available,
        auto_update: false,
        ..State::default()
    });
    press(&mut rt, "dock/play");
    assert!(matches!(rt.state.patch, Patch::Downloading { .. }));
}

#[test]
fn hovering_a_news_card_lights_it_and_pressing_opens_the_article() {
    let mut rt = runtime(State::default());
    let (x, y) = rt.find("news/card-2").expect("the third news card");
    rt.pointer_move(x, y);
    settle(&mut rt);
    assert_eq!(rt.state.hovered_news, Some(2));
    press(&mut rt, "news/card-2");
    assert_eq!((rt.state.page, rt.state.article), (Page::News, 2));
}

#[test]
fn sign_out_and_back_in() {
    let mut rt = runtime(State {
        page: Page::Account,
        ..State::default()
    });
    press(&mut rt, "account/sign-out");
    assert_eq!(rt.state.session, Session::SignedOut);
    assert!(!rt.state.can_play());
    press(&mut rt, "account/sign-in");
    assert_eq!(rt.state.session, Session::SignedIn);
}

/// Every preview scene, plus states no scene shows, each built from the sample defaults.
fn layout_states() -> Vec<(String, State)> {
    let mut states: Vec<(String, State)> = crate::SCENES
        .iter()
        .map(|(name, set_up)| {
            let mut s = State::default();
            set_up(&mut s);
            ((*name).to_owned(), s)
        })
        .collect();
    let extra = [
        (
            "playing-update-waits",
            State {
                launch: Launch::Playing,
                patch: Patch::Applying { done: 0.0 },
                ..State::default()
            },
        ),
        (
            "settings-while-playing",
            State {
                page: Page::Settings,
                launch: Launch::Playing,
                ..State::default()
            },
        ),
        (
            "updates-launcher-available",
            State {
                page: Page::Updates,
                launcher_update: LauncherUpdate::Available,
                launcher_checked: true,
                patch: Patch::Available,
                auto_update: false,
                ..State::default()
            },
        ),
        (
            "updates-paused",
            State {
                page: Page::Updates,
                patch: Patch::Downloading {
                    done: 0.3,
                    paused: true,
                },
                ..State::default()
            },
        ),
        (
            "news-paused-copy",
            State {
                page: Page::News,
                install: Install::Transferring {
                    done: 0.5,
                    paused: true,
                },
                ..State::default()
            },
        ),
    ];
    states.extend(extra.map(|(name, s)| (name.to_owned(), s)));
    states
}

#[test]
fn no_text_overflows_or_is_cut_at_the_minimum_size() {
    let mut problems = Vec::new();
    for size in [(960.0, 640.0), (1280.0, 800.0)] {
        for (name, state) in layout_states() {
            let mut rt = runtime_at(state, size);
            settle(&mut rt);
            for warning in rt.overflow_warnings() {
                problems.push(format!("{name} at {size:?}: {}", warning.message));
            }
            for element in rt.elements() {
                let Some(full) = element.text else {
                    continue;
                };
                let key = element.key.unwrap_or(element.path);
                let shown = rt
                    .element_details(&key)
                    .and_then(|d| d.displayed_text().map(str::to_owned))
                    .unwrap_or_default();
                if shown.ends_with('…') && !full.ends_with('…') {
                    problems.push(format!("{name} at {size:?}: {key} shows {shown:?}"));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn verify_and_uninstall_wait_for_the_session_to_end() {
    let mut rt = runtime(State {
        page: Page::Settings,
        launch: Launch::Playing,
        ..State::default()
    });
    press(&mut rt, "settings/verify");
    press(&mut rt, "settings/uninstall");
    assert_eq!(rt.state.install, Install::Ready);
    let disabled = |rt: &Runtime<State>, key: &str| {
        rt.elements()
            .into_iter()
            .any(|e| e.key.as_deref() == Some(key) && e.disabled)
    };
    assert!(disabled(&rt, "settings/verify") && disabled(&rt, "settings/uninstall"));
    let tree = format!("{:?}", rt.accessibility_json());
    assert!(
        tree.contains("Unavailable while you play"),
        "the reason is shown"
    );
    let mut rt = runtime(State {
        page: Page::Settings,
        ..State::default()
    });
    press(&mut rt, "settings/verify");
    assert!(matches!(
        rt.state.install,
        Install::Installing { repair: true, .. }
    ));
}

#[test]
fn the_launcher_switch_takes_effect() {
    let mut rt = runtime(State {
        page: Page::Updates,
        launcher_auto: false,
        ..State::default()
    });
    press(&mut rt, "updates/launcher-check");
    for i in 1..=60 {
        rt.frame(f64::from(i) / 30.0);
    }
    assert_eq!(rt.state.launcher_update, LauncherUpdate::Available);
    rt.focus_by_role("switch", "Update the launcher automatically");
    key(&mut rt, Key::Text(" ".to_owned()), false);
    assert!(rt.state.launcher_auto);
    assert_eq!(rt.state.launcher_update, LauncherUpdate::Ready);
    assert!(rt.find("updates/restart").is_some());
}

#[test]
fn the_accessibility_tree_names_the_controls() {
    let rt = runtime(State::default());
    let tree = format!("{:?}", rt.accessibility_json());
    for name in [
        "Play",
        "News",
        "Updates",
        "Settings",
        "About",
        "Account: Rowan Vale",
        "World: Ashfall",
        "Sample data",
    ] {
        assert!(tree.contains(name), "the accessibility tree lacks {name}");
    }
}
