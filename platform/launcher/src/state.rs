//! Prototype state. Install, update and play are simulated on the frame clock: nothing is
//! downloaded, nothing is installed, and Play never starts the game. The one thing written
//! to disk is the world choice (see `prefs`).

use crate::data::{self, Region, game};
use crate::prefs::Prefs;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    Play,
    News,
    Updates,
    Settings,
    About,
    Account,
}

impl Page {
    /// The pages in the top bar, in `Ctrl+1` to `Ctrl+5` order. Account opens from its chip.
    pub(crate) const NAV: [Page; 5] = [
        Page::Play,
        Page::News,
        Page::Updates,
        Page::Settings,
        Page::About,
    ];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Page::Play => "Play",
            Page::News => "News",
            Page::Updates => "Updates",
            Page::Settings => "Settings",
            Page::About => "About",
            Page::Account => "Account",
        }
    }

    pub(crate) fn key(self) -> &'static str {
        match self {
            Page::Play => "nav/play",
            Page::News => "nav/news",
            Page::Updates => "nav/updates",
            Page::Settings => "nav/settings",
            Page::About => "nav/about",
            Page::Account => "nav/account",
        }
    }

    pub(crate) fn shortcut(self) -> Option<char> {
        match self {
            Page::Play => Some('1'),
            Page::News => Some('2'),
            Page::Updates => Some('3'),
            Page::Settings => Some('4'),
            Page::About => Some('5'),
            Page::Account => None,
        }
    }
}

/// What floats over the page. One at a time; Escape closes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Overlay {
    None,
    Servers,
    Install,
}

/// Where the game files come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    /// Copied from the New World install the player owns; that folder is only read.
    Original,
    Download,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Install {
    Missing,
    /// `done` runs 0 to 1.
    Transferring {
        done: f32,
        paused: bool,
    },
    /// Verifying and unpacking; `repair` when started from Settings on an installed game.
    Installing {
        done: f32,
        repair: bool,
    },
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Patch {
    Current,
    Checking { done: f32 },
    Available,
    Downloading { done: f32, paused: bool },
    Applying { done: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Launch {
    Idle,
    Starting {
        done: f32,
    },
    /// The sample session: the game did not start.
    Playing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LauncherUpdate {
    Current,
    Checking {
        done: f32,
    },
    /// Found with automatic launcher updates off: it waits for the player to download it.
    Available,
    /// Downloaded; it applies on restart.
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Speed {
    Unlimited,
    Fifty,
    Ten,
}

impl Speed {
    pub(crate) const ALL: [Speed; 3] = [Speed::Unlimited, Speed::Fifty, Speed::Ten];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Speed::Unlimited => "Unlimited",
            Speed::Fifty => "50 MB/s",
            Speed::Ten => "10 MB/s",
        }
    }

    fn cap(self) -> f32 {
        match self {
            Speed::Unlimited => f32::INFINITY,
            Speed::Fifty => 50.0,
            Speed::Ten => 10.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OnLaunch {
    KeepOpen,
    Minimize,
    Close,
}

impl OnLaunch {
    pub(crate) const ALL: [OnLaunch; 3] = [OnLaunch::KeepOpen, OnLaunch::Minimize, OnLaunch::Close];

    pub(crate) fn label(self) -> &'static str {
        match self {
            OnLaunch::KeepOpen => "Keep open",
            OnLaunch::Minimize => "Minimize",
            OnLaunch::Close => "Close",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Session {
    SignedIn,
    SignedOut,
}

/// Prototype seconds for each simulated step, so a review sees the whole flow in under a
/// minute. The figures on screen are computed from real sizes and speeds instead.
pub(crate) mod pace {
    pub(crate) const DOWNLOAD: f32 = 16.0;
    pub(crate) const COPY: f32 = 6.0;
    pub(crate) const INSTALL: f32 = 4.0;
    pub(crate) const PATCH: f32 = 6.0;
    pub(crate) const APPLY: f32 = 2.5;
    pub(crate) const LAUNCH: f32 = 2.5;
    pub(crate) const CHECK: f32 = 1.2;
}

/// A transfer as the player reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Transfer {
    pub(crate) done_gb: f32,
    pub(crate) total_gb: f32,
    pub(crate) mb_s: f32,
    pub(crate) seconds_left: f32,
    pub(crate) paused: bool,
}

#[derive(Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each bool is one independent switch on the Settings page"
)]
pub(crate) struct State {
    pub(crate) page: Page,
    pub(crate) overlay: Overlay,
    /// `None` shows every region with the favorite and recent sections.
    pub(crate) region: Option<Region>,
    pub(crate) server: &'static str,
    pub(crate) favorites: Vec<&'static str>,
    pub(crate) recent: Vec<&'static str>,
    pub(crate) install: Install,
    pub(crate) source: Source,
    pub(crate) folder: usize,
    pub(crate) desktop_shortcut: bool,
    pub(crate) version: &'static str,
    pub(crate) patch: Patch,
    /// Whether a game update check finished since the launcher started.
    pub(crate) checked: bool,
    /// The sample update server has 1.4.3 waiting until it is applied.
    pub(crate) update_published: bool,
    pub(crate) launcher_update: LauncherUpdate,
    pub(crate) launcher_checked: bool,
    pub(crate) launcher_version: &'static str,
    pub(crate) launch: Launch,
    pub(crate) auto_update: bool,
    pub(crate) background: bool,
    pub(crate) launcher_auto: bool,
    pub(crate) speed: Speed,
    pub(crate) original_linked: bool,
    pub(crate) start_with_windows: bool,
    pub(crate) on_launch: OnLaunch,
    pub(crate) session: Session,
    pub(crate) remember_device: bool,
    pub(crate) article: usize,
    pub(crate) release: usize,
    pub(crate) hovered_news: Option<usize>,
    /// Frame clock in seconds (virtual when headless).
    pub(crate) now: f64,
    /// Where the world choice is saved; `None` in tests and preview scenes.
    pub(crate) prefs: Option<Prefs>,
}

impl Default for State {
    fn default() -> Self {
        State {
            page: Page::Play,
            overlay: Overlay::None,
            region: None,
            server: "ashfall",
            favorites: vec!["ashfall", "saltmarrow"],
            recent: vec!["ashfall", "greywater", "cindervale"],
            install: Install::Ready,
            source: Source::Original,
            folder: 0,
            desktop_shortcut: true,
            version: game::VERSION,
            patch: Patch::Current,
            checked: false,
            update_published: true,
            launcher_update: LauncherUpdate::Current,
            launcher_checked: false,
            launcher_version: game::LAUNCHER_VERSION,
            launch: Launch::Idle,
            auto_update: true,
            background: true,
            launcher_auto: true,
            speed: Speed::Unlimited,
            original_linked: true,
            start_with_windows: false,
            on_launch: OnLaunch::Minimize,
            session: Session::SignedIn,
            remember_device: true,
            article: 0,
            release: 0,
            hovered_news: None,
            now: 0.0,
            prefs: None,
        }
    }
}

impl State {
    /// The window's first state: the sample defaults, the saved world choice, then the
    /// checks the automatic update switches ask for.
    pub(crate) fn load() -> State {
        let mut s = State::default();
        if let Some(prefs) = Prefs::locate() {
            prefs.apply(&mut s);
            s.prefs = Some(prefs);
        }
        s.start();
        s
    }

    /// What the launcher does on its own when it opens.
    pub(crate) fn start(&mut self) {
        if self.auto_update {
            self.check_for_updates();
        }
        if self.launcher_auto {
            self.check_launcher();
        }
    }

    pub(crate) fn selected(&self) -> &'static data::Server {
        data::server(self.server).unwrap_or(&data::SERVERS[0])
    }

    pub(crate) fn select_server(&mut self, id: &'static str) {
        self.server = id;
        self.recent.retain(|recent| *recent != id);
        self.recent.insert(0, id);
        self.recent.truncate(3);
        self.overlay = Overlay::None;
        self.save();
    }

    pub(crate) fn toggle_favorite(&mut self, id: &'static str) {
        if self.favorites.contains(&id) {
            self.favorites.retain(|favorite| *favorite != id);
        } else {
            self.favorites.push(id);
        }
        self.save();
    }

    fn save(&self) {
        if let Some(prefs) = &self.prefs
            && let Err(error) = prefs.save(self)
        {
            eprintln!("everfall-launcher: the world choice was not saved: {error}");
        }
    }

    pub(crate) fn installed(&self) -> bool {
        matches!(
            self.install,
            Install::Ready | Install::Installing { repair: true, .. }
        )
    }

    // --- Install -------------------------------------------------------------------------

    pub(crate) fn begin_install(&mut self) {
        self.install = Install::Transferring {
            done: 0.0,
            paused: false,
        };
        self.overlay = Overlay::None;
        self.page = Page::Play;
    }

    pub(crate) fn toggle_pause(&mut self) {
        match &mut self.install {
            Install::Transferring { paused, .. } => *paused = !*paused,
            _ => {
                if let Patch::Downloading { paused, .. } = &mut self.patch {
                    *paused = !*paused;
                }
            }
        }
    }

    /// Why the game files cannot be verified or removed right now, if they cannot.
    pub(crate) fn files_busy(&self) -> Option<&'static str> {
        if self.install != Install::Ready {
            Some("Available once the game is installed")
        } else if self.launch != Launch::Idle {
            Some("Unavailable while you play; end the session first")
        } else if matches!(
            self.patch,
            Patch::Downloading { .. } | Patch::Applying { .. }
        ) {
            Some("Unavailable while an update is under way")
        } else {
            None
        }
    }

    pub(crate) fn repair(&mut self) {
        if self.files_busy().is_none() {
            self.install = Install::Installing {
                done: 0.0,
                repair: true,
            };
        }
    }

    pub(crate) fn uninstall(&mut self) {
        if self.files_busy().is_none() {
            self.install = Install::Missing;
            self.patch = Patch::Current;
        }
    }

    // --- Updates -------------------------------------------------------------------------

    pub(crate) fn check_for_updates(&mut self) {
        if self.patch == Patch::Current && self.install == Install::Ready {
            self.patch = Patch::Checking { done: 0.0 };
        }
    }

    pub(crate) fn begin_patch(&mut self) {
        if self.patch == Patch::Available {
            self.patch = Patch::Downloading {
                done: 0.0,
                paused: false,
            };
        }
    }

    /// Turning automatic updates on catches up at once: a waiting update starts, and a
    /// launcher that has not checked yet checks.
    pub(crate) fn toggle_auto_update(&mut self) {
        self.auto_update = !self.auto_update;
        if self.auto_update {
            match self.patch {
                Patch::Available => self.begin_patch(),
                Patch::Current if !self.checked => self.check_for_updates(),
                _ => {}
            }
        }
    }

    pub(crate) fn toggle_launcher_auto(&mut self) {
        self.launcher_auto = !self.launcher_auto;
        if self.launcher_auto {
            match self.launcher_update {
                LauncherUpdate::Available => self.download_launcher(),
                LauncherUpdate::Current if !self.launcher_checked => self.check_launcher(),
                _ => {}
            }
        }
    }

    pub(crate) fn check_launcher(&mut self) {
        if self.launcher_update == LauncherUpdate::Current {
            self.launcher_update = LauncherUpdate::Checking { done: 0.0 };
        }
    }

    /// The launcher update is small; the prototype has it downloaded at once.
    pub(crate) fn download_launcher(&mut self) {
        if self.launcher_update == LauncherUpdate::Available {
            self.launcher_update = LauncherUpdate::Ready;
        }
    }

    pub(crate) fn restart_launcher(&mut self) {
        if self.launcher_update == LauncherUpdate::Ready {
            self.launcher_update = LauncherUpdate::Current;
            self.launcher_version = game::LAUNCHER_NEXT;
        }
    }

    // --- Play ----------------------------------------------------------------------------

    /// Whether Play can start: installed, patched, idle, signed in, and the world is up.
    pub(crate) fn can_play(&self) -> bool {
        self.install == Install::Ready
            && matches!(self.patch, Patch::Current | Patch::Checking { .. })
            && self.launch == Launch::Idle
            && self.session == Session::SignedIn
            && self.selected().playable()
    }

    pub(crate) fn play(&mut self) {
        if self.can_play() {
            self.launch = Launch::Starting { done: 0.0 };
        }
    }

    pub(crate) fn end_session(&mut self) {
        self.launch = Launch::Idle;
    }

    // --- Figures -------------------------------------------------------------------------

    fn rate(&self, base: f32) -> f32 {
        base.min(self.speed.cap())
    }

    /// The transfer under way, if any, in real sizes and speeds.
    pub(crate) fn transfer(&self) -> Option<Transfer> {
        let (done, paused, total, base) = match (self.install, self.patch) {
            (Install::Transferring { done, paused }, _) => {
                let base = match self.source {
                    Source::Original => game::COPY_MB_S,
                    Source::Download => game::DOWNLOAD_MB_S,
                };
                (done, paused, game::SIZE_GB, base)
            }
            (_, Patch::Downloading { done, paused }) => {
                (done, paused, game::PATCH_GB, game::DOWNLOAD_MB_S)
            }
            _ => return None,
        };
        let mb_s = if paused { 0.0 } else { self.rate(base) };
        let rate = self.rate(base);
        Some(Transfer {
            done_gb: total * done,
            total_gb: total,
            mb_s,
            seconds_left: total * (1.0 - done) * 1024.0 / rate,
            paused,
        })
    }

    /// Overall progress of whatever is running, 0 to 1, for the dock and the top bar.
    pub(crate) fn progress(&self) -> Option<f32> {
        match (self.install, self.patch, self.launch) {
            (Install::Transferring { done, .. } | Install::Installing { done, .. }, _, _)
            | (_, Patch::Downloading { done, .. } | Patch::Applying { done }, _)
            | (_, _, Launch::Starting { done }) => Some(done),
            _ => None,
        }
    }

    /// Advances the simulation; true only while something on screen moves, so a paused or
    /// held transfer asks for no frames.
    pub(crate) fn advance(&mut self, now: f64) -> bool {
        let dt = ((now - self.now) as f32).clamp(0.0, 0.1);
        self.now = now;
        let step = |done: &mut f32, seconds: f32| {
            *done = (*done + dt / seconds).min(1.0);
            *done >= 1.0
        };
        let mut moving = false;
        match &mut self.install {
            Install::Transferring { done, paused } => {
                let paused = *paused;
                let seconds = match self.source {
                    Source::Original => pace::COPY,
                    Source::Download => pace::DOWNLOAD,
                };
                if !paused && step(done, seconds) {
                    self.install = Install::Installing {
                        done: 0.0,
                        repair: false,
                    };
                }
                moving = !paused;
            }
            Install::Installing { done, .. } => {
                if step(done, pace::INSTALL) {
                    self.install = Install::Ready;
                }
                moving = true;
            }
            Install::Missing | Install::Ready => {}
        }
        match &mut self.patch {
            Patch::Checking { done } => {
                if step(done, pace::CHECK) {
                    self.checked = true;
                    self.patch = match (self.update_published, self.auto_update) {
                        (false, _) => Patch::Current,
                        (true, false) => Patch::Available,
                        (true, true) => Patch::Downloading {
                            done: 0.0,
                            paused: false,
                        },
                    };
                }
                moving = true;
            }
            Patch::Downloading { done, paused } => {
                let held = *paused || (self.launch != Launch::Idle && !self.background);
                if !held && step(done, pace::PATCH) {
                    self.patch = Patch::Applying { done: 0.0 };
                }
                moving |= !held;
            }
            // A downloaded update waits for the session to end: files in use are not replaced.
            Patch::Applying { done } if self.launch == Launch::Idle => {
                if step(done, pace::APPLY) {
                    self.patch = Patch::Current;
                    self.version = game::NEXT_VERSION;
                    self.update_published = false;
                }
                moving = true;
            }
            Patch::Applying { .. } | Patch::Current | Patch::Available => {}
        }
        if let LauncherUpdate::Checking { done } = &mut self.launcher_update {
            if step(done, pace::CHECK) {
                self.launcher_checked = true;
                self.launcher_update = match (
                    self.launcher_version == game::LAUNCHER_NEXT,
                    self.launcher_auto,
                ) {
                    (true, _) => LauncherUpdate::Current,
                    (false, false) => LauncherUpdate::Available,
                    (false, true) => LauncherUpdate::Ready,
                };
            }
            moving = true;
        }
        if let Launch::Starting { done } = &mut self.launch {
            if step(done, pace::LAUNCH) {
                self.launch = Launch::Playing;
            }
            moving = true;
        }
        moving
    }
}

/// "15 min left", "48 s left", "1 h 4 min left".
pub(crate) fn time_left(seconds: f32) -> String {
    let seconds = seconds.max(0.0).round() as u32;
    match seconds {
        0..60 => format!("{seconds} s left"),
        60..3600 => format!("{} min left", seconds.div_ceil(60)),
        _ => format!("{} h {} min left", seconds / 3600, (seconds % 3600) / 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(s: &mut State, seconds: f64) {
        let end = s.now + seconds;
        let mut t = s.now;
        while t < end {
            t += 1.0 / 30.0;
            s.advance(t);
        }
    }

    #[test]
    fn an_install_downloads_pauses_resumes_and_finishes() {
        let mut s = State {
            install: Install::Missing,
            source: Source::Download,
            ..State::default()
        };
        s.begin_install();
        run(&mut s, f64::from(pace::DOWNLOAD) / 2.0);
        let Install::Transferring { done, .. } = s.install else {
            unreachable!("the install is transferring")
        };
        assert!((0.4..0.6).contains(&done), "half way, got {done}");
        s.toggle_pause();
        run(&mut s, 5.0);
        assert_eq!(s.install, Install::Transferring { done, paused: true });
        assert_eq!(s.transfer().map(|t| t.mb_s), Some(0.0));
        s.toggle_pause();
        run(&mut s, f64::from(pace::DOWNLOAD + pace::INSTALL));
        assert_eq!(s.install, Install::Ready);
    }

    #[test]
    fn a_check_finds_the_update_and_auto_update_applies_it() {
        let mut s = State::default();
        s.check_for_updates();
        run(
            &mut s,
            f64::from(pace::CHECK + pace::PATCH + pace::APPLY) + 1.0,
        );
        assert_eq!(s.patch, Patch::Current);
        assert_eq!(s.version, game::NEXT_VERSION);
        s.check_for_updates();
        run(&mut s, f64::from(pace::CHECK) + 0.5);
        assert_eq!(s.patch, Patch::Current, "nothing newer is published");
    }

    #[test]
    fn without_auto_update_a_found_update_waits() {
        let mut s = State {
            auto_update: false,
            ..State::default()
        };
        s.check_for_updates();
        run(&mut s, f64::from(pace::CHECK) + 0.5);
        assert_eq!(s.patch, Patch::Available);
        assert!(!s.can_play(), "an update gates Play");
    }

    #[test]
    fn the_launcher_checks_at_start_only_with_its_switches_on() {
        let mut s = State::default();
        s.start();
        run(&mut s, f64::from(pace::CHECK) + 0.5);
        assert!(s.checked && s.launcher_checked);
        assert_eq!(s.launcher_update, LauncherUpdate::Ready);
        assert!(
            matches!(s.patch, Patch::Downloading { .. }),
            "automatic updates start the download, got {:?}",
            s.patch
        );

        let mut s = State {
            auto_update: false,
            launcher_auto: false,
            ..State::default()
        };
        s.start();
        run(&mut s, f64::from(pace::CHECK) + 0.5);
        assert!(!s.checked && !s.launcher_checked);
        assert_eq!(
            (s.patch, s.launcher_update),
            (Patch::Current, LauncherUpdate::Current)
        );
    }

    #[test]
    fn the_launcher_switch_decides_whether_its_update_downloads() {
        let mut s = State {
            launcher_auto: false,
            ..State::default()
        };
        s.check_launcher();
        run(&mut s, f64::from(pace::CHECK) + 0.5);
        assert_eq!(s.launcher_update, LauncherUpdate::Available);
        s.toggle_launcher_auto();
        assert_eq!(s.launcher_update, LauncherUpdate::Ready);
        s.restart_launcher();
        assert_eq!(s.launcher_version, game::LAUNCHER_NEXT);
        s.launcher_update = LauncherUpdate::Current;
        s.check_launcher();
        run(&mut s, f64::from(pace::CHECK) + 0.5);
        assert_eq!(s.launcher_update, LauncherUpdate::Current, "nothing newer");
    }

    #[test]
    fn turning_automatic_updates_on_starts_a_waiting_update() {
        let mut s = State {
            auto_update: false,
            patch: Patch::Available,
            ..State::default()
        };
        s.toggle_auto_update();
        assert!(matches!(s.patch, Patch::Downloading { .. }));
    }

    #[test]
    fn an_update_downloaded_while_playing_applies_when_the_game_closes() {
        let mut s = State {
            launch: Launch::Playing,
            ..State::default()
        };
        s.check_for_updates();
        run(
            &mut s,
            f64::from(pace::CHECK + pace::PATCH + pace::APPLY) + 1.0,
        );
        assert_eq!(s.patch, Patch::Applying { done: 0.0 }, "held while playing");
        assert_eq!(s.version, game::VERSION);
        assert!(!s.advance(s.now + 0.1), "a held update asks for no frames");
        s.end_session();
        run(&mut s, f64::from(pace::APPLY) + 0.5);
        assert_eq!(s.patch, Patch::Current);
        assert_eq!(s.version, game::NEXT_VERSION);
    }

    #[test]
    fn paused_or_held_downloads_ask_for_no_frames() {
        let mut s = State {
            install: Install::Transferring {
                done: 0.4,
                paused: true,
            },
            ..State::default()
        };
        assert!(!s.advance(0.1));
        s.toggle_pause();
        assert!(s.advance(0.2));
        let mut s = State {
            patch: Patch::Downloading {
                done: 0.4,
                paused: false,
            },
            launch: Launch::Playing,
            background: false,
            ..State::default()
        };
        assert!(
            !s.advance(0.1),
            "held while playing without background downloads"
        );
        s.end_session();
        assert!(s.advance(0.2));
    }

    #[test]
    fn files_stay_put_while_playing_or_updating() {
        let mut s = State {
            launch: Launch::Playing,
            ..State::default()
        };
        assert!(s.files_busy().is_some());
        s.repair();
        s.uninstall();
        assert_eq!(s.install, Install::Ready);
        s.end_session();
        s.patch = Patch::Applying { done: 0.2 };
        s.uninstall();
        assert_eq!(s.install, Install::Ready);
        s.patch = Patch::Current;
        assert_eq!(s.files_busy(), None);
        s.repair();
        assert!(matches!(
            s.install,
            Install::Installing { repair: true, .. }
        ));
    }

    #[test]
    fn a_world_under_maintenance_cannot_be_played() {
        let mut s = State::default();
        s.select_server("emberfen");
        assert!(!s.can_play());
        s.play();
        assert_eq!(s.launch, Launch::Idle);
        s.select_server("ashfall");
        s.play();
        run(&mut s, f64::from(pace::LAUNCH) + 0.5);
        assert_eq!(s.launch, Launch::Playing);
    }

    #[test]
    fn recent_worlds_keep_the_last_three() {
        let mut s = State::default();
        for id in ["thornhold", "greywater", "tidecaller", "greywater"] {
            s.select_server(id);
        }
        assert_eq!(s.recent, ["greywater", "tidecaller", "thornhold"]);
    }

    #[test]
    fn the_speed_limit_sets_the_estimate() {
        let s = State {
            install: Install::Transferring {
                done: 0.5,
                paused: false,
            },
            source: Source::Download,
            speed: Speed::Ten,
            ..State::default()
        };
        let t = s.transfer().expect("a transfer");
        assert!((t.mb_s - 10.0).abs() < f32::EPSILON);
        assert_eq!(time_left(t.seconds_left), "53 min left");
        assert_eq!(time_left(48.2), "48 s left");
        assert_eq!(time_left(3840.0), "1 h 4 min left");
    }
}
