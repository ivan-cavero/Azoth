//! The window's state: what the threads report, which page is open and what its buttons do.
use crate::{
    arsenal::{self, Arsenal},
    as_agent, capture,
    chart::{EntityId, Map},
    client::{self, SLOTS, Slot},
    control::{self, Event, Holder, Owner, now_ms},
    input,
    metrics::{Client, Query, Sample, Usage},
    progress::{self, Line, Stage},
    restart,
    server::{self, Player, World},
    services::{self, Change, Changed, Names, Report, Service, Status},
    trust::{self, Certificate},
};
use rune::Pixels;
use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::Duration,
};

pub(crate) const TITLE: &str = "Everfall Console";
/// Seconds of history behind the graphs of a client's page.
pub(crate) const HISTORY: usize = 600;
/// Captures shown per run. The folder has the rest.
pub(crate) const CAPTURES: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    Clients,
    Preview,
    Client(Slot),
    Map,
    Server,
    Sessions,
    Arsenal,
}

/// What a client's page shows beside its picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tab {
    Activity,
    Game,
    Server,
    Captures,
}

/// How much of a log is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Detail {
    Main,
    All,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Start(Slot, Owner),
    Enter(Slot),
    Restart(Slot),
    TakeOver(Slot),
    Release(Slot),
    Capture(Slot),
    Close(Slot),
    Services(Change, Vec<Service>),
    Trust,
    Verify,
    Open(PathBuf),
}

/// What an action works on. Each one is worked on by one action at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Client(Slot),
    Services,
    Build,
    Folder,
}

impl Action {
    fn target(&self) -> Target {
        match self {
            Self::Start(slot, _)
            | Self::Enter(slot)
            | Self::Restart(slot)
            | Self::TakeOver(slot)
            | Self::Release(slot)
            | Self::Capture(slot)
            | Self::Close(slot) => Target::Client(*slot),
            Self::Services(..) | Self::Trust => Target::Services,
            Self::Verify => Target::Build,
            Self::Open(_) => Target::Folder,
        }
    }

    /// What the window says while it works.
    fn doing(&self) -> String {
        match self {
            Self::TakeOver(_) => {
                "You are inside. Use the bar at the top or Ctrl+F12 to come back".into()
            }
            Self::Start(slot, _) => format!("Checking the build and launching client {slot}"),
            Self::Enter(slot) => format!("Taking client {slot} into the world"),
            Self::Restart(slot) => format!("Relaunching client {slot}"),
            Self::Services(change, chosen) => {
                let names: Vec<_> = chosen.iter().map(|service| service.title()).collect();
                let verb = match change {
                    Change::Start => "Starting",
                    Change::Stop => "Stopping",
                    Change::Restart => "Restarting",
                };
                format!("{verb}: {}", names.join(", "))
            }
            Self::Trust => "Windows may ask you to confirm the certificate".into(),
            _ => "Working".into(),
        }
    }
}

/// A button on a client, and why it cannot be pressed now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Offer {
    pub key: &'static str,
    pub name: &'static str,
    pub action: Action,
    pub why_not: Option<String>,
}

/// Everything a person can do with a running client.
pub(crate) fn offers(client: &Client) -> Vec<Offer> {
    let slot = client.slot;
    let stage = client.progress.as_ref().map(|p| p.stage);
    let at_menu = matches!(stage, Some(Stage::Starting | Stage::Title | Stage::Menu));
    let probed = client
        .probe
        .as_ref()
        .map(|probe| format!("Probe {} is attached. Wait for it to end", probe.label));
    // These run as an agent would, so they wait for whoever has the client.
    let held = match &client.holder {
        Holder::Free | Holder::Manual => None,
        Holder::Agent(lease) => Some(format!("{} is using it", lease.agent)),
        Holder::Human => Some("You have it. Release it first".into()),
    };
    let offer = |key, name, action, why_not| Offer {
        key,
        name,
        action,
        why_not,
    };
    let mut offers = Vec::new();
    if client.holder == Holder::Human {
        let release = Action::Release(slot);
        offers.push(offer("release", "Release", release, None));
        offers.push(offer("take", "Go back in", Action::TakeOver(slot), None));
    } else {
        let why = (client.holder == Holder::Manual)
            .then(|| "This client is already on your desktop".into());
        offers.push(offer("take", "Take control", Action::TakeOver(slot), why));
    }
    if at_menu && client.holder != Holder::Manual {
        let enter = Action::Enter(slot);
        offers.push(offer("enter", "Enter world", enter, held.clone()));
    }
    let restart = Action::Restart(slot);
    offers.push(offer(
        "restart",
        "Relaunch",
        restart,
        probed.clone().or(held),
    ));
    offers.push(offer("shot", "Screenshot", Action::Capture(slot), None));
    offers.push(offer("close", "Close", Action::Close(slot), probed));
    offers
}

/// One launch of a client, past or current.
#[derive(Clone, Debug)]
pub(crate) struct Run {
    pub slot: Slot,
    pub created_ms: u64,
    pub path: PathBuf,
    /// Newest first.
    pub captures: Vec<PathBuf>,
    pub events: Vec<Event>,
}

/// A saved picture, read in the background.
pub(crate) enum Picture {
    Reading,
    Ready(Pixels),
    Unreadable,
}

/// What the clients need from this computer besides the services.
#[derive(Clone, Debug)]
pub(crate) struct Checks {
    pub names: Result<Names, String>,
    pub certificate: Certificate,
}

impl Checks {
    fn make() -> Self {
        Self {
            names: services::names().map_err(|e| e.to_string()),
            certificate: trust::status(),
        }
    }
}

/// What the programs wrote, as of the last sample.
#[derive(Default)]
pub(crate) struct Written {
    pub events: Vec<Event>,
    pub games: [Vec<Line>; SLOTS.len()],
    /// Pictures of each client's current run, newest first.
    pub captures: [Vec<PathBuf>; SLOTS.len()],
    pub gateway: Vec<Line>,
    pub caddy: Vec<Line>,
}

impl Written {
    fn read(open: &Open) -> Self {
        let service = |service| {
            let is_open = open.server.load(Relaxed);
            let lines = is_open.then(|| services::log_lines(service, 200));
            lines.and_then(Result::ok).unwrap_or_default()
        };
        Self {
            events: control::recent(usize::MAX).unwrap_or_default(),
            games: SLOTS.map(|slot| progress::game_lines(slot, 200).unwrap_or_default()),
            captures: SLOTS.map(|slot| {
                let mut found =
                    client::running(slot).map_or_else(|_| Vec::new(), |run| captures(&run.2));
                found.truncate(CAPTURES);
                found
            }),
            gateway: service(Service::Gateway),
            caddy: service(Service::Caddy),
        }
    }
}

/// The pictures in a run's folder, newest first: their names are the time they were taken.
fn captures(run: &Path) -> Vec<PathBuf> {
    let mut found: Vec<_> = std::fs::read_dir(run)
        .into_iter()
        .flatten()
        .flatten()
        .map(|file| file.path())
        .filter(|path| path.extension().is_some_and(|e| e == "png" || e == "bmp"))
        .collect();
    found.sort_unstable_by(|a, b| b.cmp(a));
    found
}

pub(crate) enum Update {
    Sample(Box<Result<Sample, String>>, Box<Written>),
    World(Box<Result<World, String>>),
    Checks(Box<Checks>),
    Runs(Vec<Run>),
    Arsenal(Box<Result<Arsenal, String>>),
    Picture(PathBuf, Option<capture::Frame>),
    FirstFrame,
    /// A finished action: what it worked on and what to tell the user.
    Done(Target, Result<String, String>),
}

/// The pages whose data is read only while they are on screen.
#[derive(Debug, Default)]
pub(crate) struct Open {
    map: AtomicBool,
    server: AtomicBool,
}

pub(crate) struct State {
    wake: rune::Waker,
    updates: Receiver<Update>,
    sender: Sender<Update>,
    open: Arc<Open>,
    /// Milliseconds between live pictures. Shared with the threads that take them.
    pub interval: Arc<AtomicU64>,
    /// Live pictures, replaced in place by one thread per client.
    pub frames: [Pixels; SLOTS.len()],
    /// When each picture last changed, in Unix milliseconds; 0 without one.
    pub shown: Arc<[AtomicU64; SLOTS.len()]>,

    /// None until Windows answered once.
    pub sample: Option<Sample>,
    pub system: VecDeque<Usage>,
    /// Per client: FPS, CPU %, GPU % and RAM in GB.
    pub tracks: [VecDeque<[f32; 4]>; SLOTS.len()],
    pub written: Written,
    /// None until the server's log was read once.
    pub world: Option<Result<World, String>>,
    pub checks: Option<Checks>,
    /// None until they were read once.
    pub runs: Option<Vec<Run>>,
    /// Places, routes, scenarios and recent results for the Arsenal page.
    pub arsenal: Option<Result<Arsenal, String>>,
    /// Which recent result is open.
    pub arsenal_run: usize,
    pub pictures: HashMap<PathBuf, Picture>,

    pub page: Page,
    pub tab: Tab,
    /// The activity of all clients: with the game's and the server's lines, or without.
    pub activity: Detail,
    /// The service whose log is open, and how much of it.
    pub log: (Service, Detail),
    pub map: Map,
    /// Which of the runs is open.
    pub run: usize,

    busy: Vec<Target>,
    /// An action that waits for a yes: it would end somebody else's work.
    pub question: Option<Action>,
    pub message: Result<String, String>,
    /// Fixed data for tests, and the moment it stands for: live updates are ignored and actions
    /// only report themselves.
    pub demo: Option<u64>,
}

impl State {
    pub(crate) fn now(&self) -> u64 {
        self.demo.unwrap_or_else(now_ms)
    }

    pub(crate) fn clients(&self) -> &[Client] {
        self.sample.as_ref().map_or(&[], |sample| &sample.clients)
    }

    pub(crate) fn client(&self, slot: Slot) -> Option<&Client> {
        self.clients().iter().find(|client| client.slot == slot)
    }

    /// None also when Windows did not answer: then nobody knows what runs.
    pub(crate) fn report(&self) -> Option<&Report> {
        let report = self.sample.as_ref().map(|sample| &sample.services);
        report.filter(|report| !report.services.is_empty())
    }

    pub(crate) fn service(&self, service: Service) -> Option<&Status> {
        let mut all = self.report()?.services.iter();
        all.find(|status| status.service == service)
    }

    /// Who is connected. Nobody is, whatever the log says, once the server stopped.
    pub(crate) fn players(&self) -> &[Player] {
        let runs = self.service(Service::World).is_some_and(|s| s.running);
        match &self.world {
            Some(Ok(world)) if runs => &world.players,
            _ => &[],
        }
    }

    pub(crate) fn player(&self, slot: Slot) -> Option<&Player> {
        self.players()
            .iter()
            .find(|player| player.client == Some(slot))
    }

    fn places(&self) -> Vec<[f32; 2]> {
        let placed = self.players().iter().filter_map(|player| player.place);
        placed.map(|place| place.position).collect()
    }

    pub(crate) fn server_lines(&self) -> &[server::Line] {
        match &self.world {
            Some(Ok(world)) => &world.lines,
            _ => &[],
        }
    }

    /// Whether something else is being done to the same client, or to the services. A person can
    /// always walk in, also while an agent's command runs, and a folder can always be opened.
    pub(crate) fn is_busy(&self, action: &Action) -> bool {
        !matches!(action, Action::TakeOver(_) | Action::Open(_))
            && self.busy.contains(&action.target())
    }

    /// Does slow work away from the window and reports back.
    fn later(&self, work: impl FnOnce() -> Update + Send + 'static) {
        let (tx, wake) = (self.sender.clone(), Arc::clone(&self.wake));
        thread::spawn(move || {
            let _ = tx.send(work());
            wake();
        });
    }

    /// How far apart two players still see each other.
    pub(crate) fn radius(&self) -> Option<f32> {
        match &self.world {
            Some(Ok(world)) => world.radius,
            _ => None,
        }
    }

    pub(crate) fn show_everybody(&mut self) {
        let places = self.places();
        self.map.show_all(&places);
    }

    /// The chart got its size, or somebody moved.
    pub(crate) fn follow(&mut self) {
        let places = self.places();
        self.map.follow(&places);
    }
}

pub(crate) fn index(slot: Slot) -> usize {
    SLOTS.iter().position(|s| *s == slot).unwrap_or(0)
}

pub(crate) fn go(s: &mut State, page: Page) {
    s.page = page;
    s.open.map.store(page == Page::Map, Relaxed);
    s.open.server.store(page == Page::Server, Relaxed);
    if s.demo.is_some() {
        return;
    }
    match page {
        Page::Server => {
            // The next sample is up to a second away.
            s.written.gateway = services::log_lines(Service::Gateway, 200).unwrap_or_default();
            s.written.caddy = services::log_lines(Service::Caddy, 200).unwrap_or_default();
            s.later(|| Update::Checks(Box::new(Checks::make())));
        }
        Page::Sessions => s.later(|| Update::Runs(read_runs())),
        Page::Arsenal => s.later(|| Update::Arsenal(Box::new(arsenal::read()))),
        Page::Clients | Page::Preview | Page::Client(_) | Page::Map => {}
    }
    read_pictures(s);
}

/// Opens the map on one player.
pub(crate) fn show_player(s: &mut State, port: u16) {
    s.map.selected = Some(EntityId::player(port));
    let player = s.players().iter().find(|player| player.port == port);
    if let Some(place) = player.and_then(|player| player.place) {
        s.map.reveal(place.position);
    }
    if s.page != Page::Map {
        go(s, Page::Map);
    }
}

/// Every recorded launch with what was logged until the next one of the same client.
fn read_runs() -> Vec<Run> {
    let events = control::history().unwrap_or_default();
    let mut runs = client::runs().unwrap_or_default();
    runs.sort_by_key(|(_, created, _)| std::cmp::Reverse(*created));
    let run = |(at, (slot, created, path)): (usize, &(Slot, u64, PathBuf))| {
        let next = runs[..at].iter().rev().find(|run| run.0 == *slot);
        let end = next.map_or(u64::MAX, |run| run.1);
        let inside = |event: &&Event| {
            event.client == *slot && (created.saturating_sub(2000)..end).contains(&event.at_ms)
        };
        Run {
            slot: *slot,
            created_ms: *created,
            path: path.clone(),
            captures: captures(path),
            events: events.iter().filter(inside).cloned().collect(),
        }
    };
    runs.iter().enumerate().map(run).collect()
}

pub(crate) fn open_run(s: &mut State, at: usize) {
    s.run = at;
    read_pictures(s);
}

pub(crate) fn open_arsenal(s: &mut State, at: usize) {
    s.arsenal_run = at;
}

pub(crate) fn open_tab(s: &mut State, tab: Tab) {
    s.tab = tab;
    read_pictures(s);
}

/// The saved pictures the open page shows.
fn pictures_on_screen(s: &State) -> &[PathBuf] {
    match s.page {
        Page::Client(slot) if s.tab == Tab::Captures => &s.written.captures[index(slot)],
        Page::Sessions => {
            let runs = s.runs.as_deref().unwrap_or_default();
            let all = runs.get(s.run).map_or(&[][..], |run| &run.captures);
            &all[..all.len().min(CAPTURES)]
        }
        _ => &[],
    }
}

/// Reads the pictures that came on screen and forgets those that left it.
fn read_pictures(s: &mut State) {
    if s.demo.is_some() {
        return;
    }
    let wanted = pictures_on_screen(s).to_vec();
    s.pictures.retain(|path, _| wanted.contains(path));
    let missing: Vec<_> = wanted
        .into_iter()
        .filter(|path| !s.pictures.contains_key(path))
        .collect();
    if missing.is_empty() {
        return;
    }
    for path in &missing {
        s.pictures.insert(path.clone(), Picture::Reading);
    }
    let (tx, wake) = (s.sender.clone(), Arc::clone(&s.wake));
    thread::spawn(move || {
        for path in missing {
            let frame = capture::load(&path).ok();
            if tx.send(Update::Picture(path, frame)).is_err() {
                break;
            }
            wake();
        }
    });
}

fn perform(action: Action) -> client::Result<String> {
    match action {
        Action::Start(slot, owner) => client::start(slot, owner),
        Action::Enter(slot) => {
            let result = as_agent(slot, "Enter the world", 600, || {
                input::enter_world(slot).map(|entered| entered.message)
            });
            let _ = control::unlock(slot);
            result
        }
        Action::Restart(slot) if control::holder(slot) == Holder::Manual => client::restart(slot),
        Action::Restart(slot) => {
            let result = restart(slot);
            let _ = control::unlock(slot);
            result
        }
        Action::TakeOver(slot) => take_over(slot),
        Action::Release(slot) => {
            control::set(slot, Owner::Ai)?;
            Ok(format!("Agents can use client {slot} again"))
        }
        Action::Capture(slot) => {
            let path = capture::capture(slot)?;
            control::log(slot, "Screenshot saved")?;
            Ok(format!("Saved {path}"))
        }
        Action::Close(slot) => client::close(slot),
        Action::Services(change, chosen) => Ok(summary(&services::change(change, &chosen, &[])?)),
        Action::Trust => match trust::apply()? {
            Certificate { trusted: true, .. } => {
                Ok("Windows trusts the certificate Caddy uses now".into())
            }
            _ => Err("Windows still does not trust the certificate Caddy uses".into()),
        },
        Action::Verify => client::doctor(),
        Action::Open(path) => {
            // A log folder may not exist yet. A file is opened by its own program.
            if path.extension().is_none() {
                std::fs::create_dir_all(&path)?;
            }
            std::process::Command::new("explorer.exe")
                .arg(plain(path.canonicalize()?))
                .spawn()?;
            Ok("Opened".into())
        }
    }
}

fn take_over(slot: Slot) -> client::Result<String> {
    // A separate process owns the desktop switch, so either one can bring the user back.
    use std::os::windows::process::CommandExt;
    let result = std::process::Command::new(std::env::current_exe()?)
        .args(["takeover", &slot.to_string()])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output();
    client::home()?;
    let output = result?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr)
            .trim()
            .to_owned()
            .into());
    }
    let left = match control::owner(slot) {
        Owner::Ai => format!("You left client {slot}. Agents can use it again"),
        _ => format!("Client {slot} is still yours. Release it when agents may continue"),
    };
    Ok(match control::probe(slot) {
        Some(probe) => format!("{left}. Probe {} is still attached", probe.label),
        None => left,
    })
}

/// What a change of the services did, for a person.
fn summary(done: &[Changed]) -> String {
    let named = |result: &str| {
        let changed = done.iter().filter(|changed| changed.result == result);
        let names: Vec<_> = changed.map(|changed| changed.service.title()).collect();
        names.join(", ")
    };
    let (started, stopped) = (named("started"), named("stopped"));
    match (started.as_str(), stopped.as_str()) {
        ("", "") => "Nothing had to change".into(),
        ("", stopped) => format!("Stopped: {stopped}"),
        (started, "") => format!("Started: {started}"),
        (started, _) => format!("Restarted: {started}"),
    }
}

/// Explorer does not open `\\?\` paths.
fn plain(path: PathBuf) -> PathBuf {
    path.to_str()
        .and_then(|p| p.strip_prefix(r"\\?\"))
        .map(PathBuf::from)
        .unwrap_or(path)
}

/// Does what a button says, or asks first when an agent would lose the client it works with.
pub(crate) fn request(s: &mut State, action: Action) {
    let in_use = |slot| {
        let client = s.client(slot);
        client.is_some_and(|client| matches!(client.holder, Holder::Agent(_)))
    };
    if matches!(action, Action::Close(slot) if in_use(slot)) {
        s.question = Some(action);
    } else {
        dispatch(s, action);
    }
}

/// The answer to the question is yes. Without one, dropping the question is a no.
pub(crate) fn confirm(s: &mut State) {
    if let Some(action) = s.question.take() {
        dispatch(s, action);
    }
}

fn dispatch(s: &mut State, action: Action) {
    if s.is_busy(&action) {
        return;
    }
    if s.demo.is_some() {
        s.message = Ok(format!("Demo: {action:?}"));
        return;
    }
    let target = action.target();
    s.busy.push(target);
    s.message = Ok(action.doing());
    s.later(move || Update::Done(target, perform(action).map_err(|e| e.to_string())));
}

pub(crate) fn pixels(f: capture::Frame) -> Pixels {
    Pixels::from_rgba(f.width, f.height, f.bytes)
}

/// Whether this program's own window is minimized. Another console has the same title.
#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
fn minimized() -> bool {
    use windows::{
        Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId, IsIconic},
        core::HSTRING,
    };
    let title = HSTRING::from(TITLE);
    let mut last = None;
    // SAFETY: walks the top-level windows with this title and only reads their owner and state.
    unsafe {
        while let Ok(window) = FindWindowExW(None, last, None, &title) {
            let mut owner = 0;
            GetWindowThreadProcessId(window, Some(&raw mut owner));
            if owner == std::process::id() {
                return IsIconic(window).as_bool();
            }
            last = Some(window);
        }
    }
    false
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "Rune's `setup` signature takes the waker by value"
)]
pub(crate) fn setup(s: &mut State, wake: rune::Waker) {
    s.wake = Arc::clone(&wake);
    let (tx, notify, open) = (s.sender.clone(), Arc::clone(&wake), Arc::clone(&s.open));
    thread::spawn(move || {
        let send = |sample| {
            // Read after sampling, which logs stage changes.
            let written = Box::new(Written::read(&open));
            let sent = tx.send(Update::Sample(Box::new(sample), written)).is_ok();
            notify();
            sent
        };
        // Clients and their logs first: the counters are slower to open.
        send(Query::clients_only().sample());
        let mut query = Query::open();
        loop {
            // CPU and disk rates need two readings, so the wait comes first.
            thread::sleep(Duration::from_secs(1));
            let sample = query
                .as_mut()
                .map_err(|e| e.clone())
                .and_then(Query::sample);
            if !send(sample) {
                break;
            }
        }
    });
    let (tx, notify, open) = (s.sender.clone(), Arc::clone(&wake), Arc::clone(&s.open));
    thread::spawn(move || {
        let mut log = server::Follower::whole();
        loop {
            let world = log.read().map(|()| log.world()).map_err(|e| e.to_string());
            if tx.send(Update::World(Box::new(world))).is_err() {
                break;
            }
            notify();
            // On the map people walk. Everywhere else a second is soon enough.
            let is_watched = open.map.load(Relaxed) && !minimized();
            thread::sleep(Duration::from_millis(if is_watched { 250 } else { 1000 }));
        }
    });
    for (at, slot) in SLOTS.into_iter().enumerate() {
        let (every, picture, shown) = (
            Arc::clone(&s.interval),
            s.frames[at].clone(),
            Arc::clone(&s.shown),
        );
        let (tx, wake) = (s.sender.clone(), Arc::clone(&wake));
        thread::spawn(move || {
            loop {
                // Nobody is looking: a minimized window costs nothing.
                if minimized() {
                    thread::sleep(Duration::from_millis(250));
                    continue;
                }
                // Setting the picture redraws it alone, without rebuilding the window.
                let show = |f: capture::Frame| {
                    picture.replace(f.width, f.height, f.bytes);
                    // The card has to be rebuilt once to make room for the first picture.
                    if shown[at].swap(now_ms(), Relaxed) == 0 {
                        let _ = tx.send(Update::FirstFrame);
                        wake();
                    }
                };
                // Not running, or no window yet: the card says so already.
                if capture::stream(slot, &every, &show).is_err() {
                    thread::sleep(Duration::from_millis(500));
                }
            }
        });
    }
}

pub(crate) fn init() -> State {
    let (sender, updates) = mpsc::channel();
    State {
        wake: Arc::new(|| {}),
        updates,
        sender,
        open: Arc::default(),
        interval: Arc::new(AtomicU64::new(50)),
        frames: Default::default(),
        shown: Arc::default(),
        sample: None,
        system: VecDeque::new(),
        tracks: Default::default(),
        written: Written::default(),
        world: None,
        checks: None,
        runs: None,
        arsenal: None,
        arsenal_run: 0,
        pictures: HashMap::new(),
        page: Page::Clients,
        tab: Tab::Activity,
        activity: Detail::All,
        log: (Service::World, Detail::Main),
        map: Map::default(),
        run: 0,
        busy: Vec::new(),
        question: None,
        message: Ok("Ready".into()),
        demo: None,
    }
}

fn push<T>(track: &mut VecDeque<T>, value: T) {
    if track.len() == HISTORY {
        track.pop_front();
    }
    track.push_back(value);
}

pub(crate) fn accept_sample(s: &mut State, sample: Sample) {
    if sample.system.cpu_percent.is_some() {
        push(&mut s.system, sample.system.clone());
    }
    for slot in SLOTS {
        let at = index(slot);
        if let Some(c) = sample.clients.iter().find(|c| c.slot == slot) {
            let u = &c.usage;
            let values = [
                c.fps,
                u.cpu_percent,
                u.gpu_percent,
                u.ram_mib.map(|v| v / 1024.),
            ];
            push(&mut s.tracks[at], values.map(|v| v.unwrap_or(0.) as f32));
        } else {
            s.shown[at].store(0, Relaxed);
            s.tracks[at].clear();
        }
    }
    s.sample = Some(sample);
}

pub(crate) fn poll(s: &mut State, _: f64, _: &mut rune::Tx) -> bool {
    let mut dirty = false;
    while let Ok(update) = s.updates.try_recv() {
        if s.demo.is_some() {
            continue;
        }
        dirty = true;
        match update {
            Update::Sample(sample, written) => {
                s.written = *written;
                match *sample {
                    Ok(sample) => accept_sample(s, sample),
                    Err(e) => s.message = Err(e),
                }
                read_pictures(s);
            }
            Update::World(world) => {
                s.world = Some(*world);
                s.follow();
            }
            Update::Checks(checks) => s.checks = Some(*checks),
            Update::Runs(runs) => {
                s.runs = Some(runs);
                read_pictures(s);
            }
            Update::Arsenal(arsenal) => s.arsenal = Some(*arsenal),
            Update::Picture(path, frame) => {
                // Only if it is still on screen.
                if let Some(picture) = s.pictures.get_mut(&path) {
                    *picture = frame.map_or(Picture::Unreadable, |f| Picture::Ready(pixels(f)));
                }
            }
            Update::FirstFrame => {}
            Update::Done(target, message) => {
                if let Some(at) = s.busy.iter().position(|busy| *busy == target) {
                    s.busy.swap_remove(at);
                }
                s.message = message;
                if target == Target::Services {
                    s.later(|| Update::Checks(Box::new(Checks::make())));
                }
            }
        }
    }
    dirty
}

/// The real clients and services, for headless pictures of the app.
pub(crate) fn snapshot(s: &mut State) {
    // One picture is enough, and a live view would never let the headless run finish.
    s.interval.store(3_600_000, Relaxed);
    // Rune's headless clock advances without waiting for the Windows sampling interval.
    match Query::open() {
        Ok(mut query) => {
            for _ in 0..8 {
                thread::sleep(Duration::from_millis(1000));
                match query.sample() {
                    Ok(sample) => accept_sample(s, sample),
                    Err(e) => s.message = Err(e),
                }
            }
        }
        Err(e) => s.message = Err(e),
    }
    s.open.server.store(true, Relaxed);
    s.written = Written::read(&s.open);
    let mut log = server::Follower::whole();
    s.world = Some(log.read().map(|()| log.world()).map_err(|e| e.to_string()));
    s.checks = Some(Checks::make());
    s.runs = Some(read_runs());
    for slot in SLOTS {
        if let Ok(f) = capture::preview(slot) {
            s.frames[index(slot)] = pixels(f);
            s.shown[index(slot)].store(now_ms(), Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::{Lease, Probe};

    fn client(holder: Holder, stage: Stage, probe: Option<Probe>) -> Client {
        Client {
            slot: SLOTS[0],
            pid: 1,
            holder,
            probe,
            fps: None,
            progress: Some(progress::Progress {
                stage,
                stage_seconds: 0,
                up_seconds: 0,
                seconds_to_world: None,
                moving: None,
                attention: None,
                position: None,
                launched_ms: 0,
                timeline: Vec::new(),
            }),
            usage: Usage::default(),
        }
    }

    /// Name and reason of each button.
    fn buttons(client: &Client) -> Vec<(&'static str, Option<String>)> {
        let offers = offers(client).into_iter();
        offers.map(|offer| (offer.name, offer.why_not)).collect()
    }

    #[test]
    fn a_client_at_the_menu_can_be_taken_into_the_world_when_nobody_has_it() {
        let free = buttons(&client(Holder::Free, Stage::Menu, None));
        assert!(free.contains(&("Enter world", None)));
        assert!(free.iter().all(|(_, why)| why.is_none()), "{free:?}");

        let lease = Lease {
            agent: "ana".into(),
            doing: None,
            since_ms: 0,
            until_ms: 0,
            probe: None,
        };
        let held = buttons(&client(Holder::Agent(lease), Stage::Menu, None));
        assert!(held.contains(&("Enter world", Some("ana is using it".into()))));
        // A person always wins over an agent.
        assert!(held.contains(&("Take control", None)));

        let inside = buttons(&client(Holder::Free, Stage::InWorld, None));
        assert!(inside.iter().all(|(name, _)| *name != "Enter world"));
    }

    #[test]
    fn a_probe_keeps_its_client_open() {
        let probe = Probe {
            pid: 1,
            created: 1,
            label: "watch.py".into(),
        };
        let probed = buttons(&client(Holder::Free, Stage::InWorld, Some(probe)));
        for name in ["Close", "Relaunch"] {
            let (_, why) = probed.iter().find(|b| b.0 == name).expect("offered");
            assert!(why.as_ref().is_some_and(|why| why.contains("watch.py")));
        }
    }

    #[test]
    fn a_person_releases_a_client_before_it_is_relaunched() {
        let mine = buttons(&client(Holder::Human, Stage::Disconnected, None));
        assert_eq!(mine[0], ("Release", None));
        assert!(mine.iter().any(|b| b.0 == "Relaunch" && b.1.is_some()));
        let manual = buttons(&client(Holder::Manual, Stage::Disconnected, None));
        assert!(manual.contains(&("Relaunch", None)));
        assert!(
            manual
                .iter()
                .any(|b| b.0 == "Take control" && b.1.is_some())
        );
    }

    #[test]
    fn services_that_could_not_be_listed_are_unknown() {
        let mut s = init();
        s.sample = Some(Sample::default());
        assert!(s.report().is_none(), "not running, and not stopped");
    }

    #[test]
    fn a_change_of_services_is_told_in_one_line() {
        let changed = |service, result| Changed {
            service,
            pid: 1,
            result,
        };
        let (gateway, world) = (Service::Gateway, Service::World);
        assert_eq!(
            summary(&[changed(world, "stopped"), changed(world, "started")]),
            "Restarted: World server"
        );
        assert_eq!(
            summary(&[
                changed(gateway, "already running"),
                changed(world, "started")
            ]),
            "Started: World server"
        );
        assert_eq!(
            summary(&[changed(gateway, "already running")]),
            "Nothing had to change"
        );
    }
}
