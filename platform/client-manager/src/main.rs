//! `efm`: runs up to four private New World clients for agents and people.
mod bar;
mod capture;
mod client;
mod control;
mod image;
mod input;
mod install;
mod logo;
mod metrics;
mod probe;
mod profile;
mod progress;
mod raw;
mod segments;
mod server;
mod services;
mod snapshot;
mod trust;
mod view;
use client::{SLOTS, Slot};
use control::{Event, Holder, Owner};
use metrics::{Query, Sample, Usage};
use rune::{AppSpec, Pixels};
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::Duration,
};

/// Seconds of history behind every graph.
const HISTORY: usize = 90;
type Logs = [Vec<progress::Line>; SLOTS.len()];

enum Update {
    Sample(
        Box<Result<Sample, String>>,
        Vec<Event>,
        Box<Logs>,
        Vec<server::Line>,
    ),
    FirstPicture,
    /// A finished action: which client it was for and what to tell the user.
    Done(Option<Slot>, Result<String, String>),
}

#[derive(Clone, Debug, PartialEq)]
enum Action {
    Start(Slot, Owner),
    Enter(Slot),
    Restart(Slot),
    TakeOver(Slot),
    Release(Slot),
    Capture(Slot),
    Close(Slot),
    Verify,
    Open(PathBuf),
}
impl Action {
    fn slot(&self) -> Option<Slot> {
        match self {
            Self::Start(slot, _)
            | Self::Enter(slot)
            | Self::Restart(slot)
            | Self::TakeOver(slot)
            | Self::Release(slot)
            | Self::Capture(slot)
            | Self::Close(slot) => Some(*slot),
            Self::Verify | Self::Open(_) => None,
        }
    }
}

/// Whose logs the side panel shows.
#[derive(Clone, Copy, PartialEq)]
enum Scope {
    All,
    Client,
    Server,
}

/// What the side panel shows about the selected client.
#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Activity,
    GameLog,
}

/// One past or current run of a client, as shown in the sessions dialog.
struct Run {
    slot: Slot,
    created_ms: u64,
    path: PathBuf,
    shots: Vec<PathBuf>,
    events: Vec<Event>,
}
struct Sessions {
    runs: Vec<Run>,
    selected: usize,
    shot: Option<Pixels>,
}

struct State {
    wake: rune::Waker,
    updates: Receiver<Update>,
    sender: Sender<Update>,
    sample: Sample,
    system: VecDeque<Usage>,
    /// Per client: FPS, CPU %, GPU % and RAM in GB.
    tracks: [VecDeque<[f32; 4]>; SLOTS.len()],
    events: Vec<Event>,
    logs: Logs,
    /// Live pictures, replaced in place by one thread per client.
    frames: [Pixels; SLOTS.len()],
    /// When each picture last changed, in Unix milliseconds; 0 without one.
    shown: Arc<[AtomicU64; SLOTS.len()]>,
    logo: Option<Pixels>,
    server: Vec<server::Line>,
    selected: Slot,
    scope: Scope,
    /// With all clients in view: also their game logs and the server's, merged by time.
    everything: bool,
    tab: Tab,
    sessions: Option<Sessions>,
    /// Milliseconds between preview frames. Shared with the preview threads.
    interval: Arc<AtomicU64>,
    busy: Vec<Option<Slot>>,
    message: Result<String, String>,
    /// Fixed data for tests: live updates are ignored and actions only report themselves.
    demo: bool,
}

fn index(slot: Slot) -> usize {
    SLOTS.iter().position(|s| *s == slot).unwrap_or(0)
}

/// Runs an agent command while holding the client, then leaves it reserved for a short while.
fn as_agent<T>(
    slot: Slot,
    doing: &str,
    seconds: u64,
    run: impl FnOnce() -> client::Result<T>,
) -> client::Result<T> {
    control::acquire(slot, Some(doing), seconds)?;
    let me = control::agent();
    control::log(slot, &format!("{me}: {doing}"))?;
    let result = run();
    if let Err(e) = &result {
        // The rest of the message tells the agent what to do next.
        let why = e.to_string();
        let why = why.split(". Look at").next().unwrap_or_default();
        control::log(slot, &format!("{me}: {doing} (stopped) {why}"))?;
    }
    // A person may have taken over meanwhile; then there is nothing to keep.
    let _ = control::acquire(slot, None, 0);
    result
}

fn restart(slot: Slot) -> client::Result<String> {
    as_agent(slot, "Relaunch and enter the world", 600, || {
        client::restart(slot)?;
        input::enter_world(slot)
    })
}

fn perform(action: Action) -> client::Result<String> {
    match action {
        Action::Start(slot, owner) => client::start(slot, owner),
        Action::Enter(slot) => {
            let result = as_agent(slot, "Enter the world", 600, || input::enter_world(slot));
            let _ = control::unlock(slot);
            result
        }
        Action::Restart(slot) if control::holder(slot) == Holder::Manual => client::restart(slot),
        Action::Restart(slot) => {
            let result = restart(slot);
            let _ = control::unlock(slot);
            result
        }
        Action::TakeOver(slot) => {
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
        Action::Verify => client::doctor(),
        Action::Open(path) => {
            std::fs::create_dir_all(&path)?;
            std::process::Command::new("explorer.exe")
                .arg(plain(path.canonicalize()?))
                .spawn()?;
            Ok("Opened the folder".into())
        }
    }
}

/// Explorer does not open `\\?\` paths.
fn plain(path: PathBuf) -> PathBuf {
    path.to_str()
        .and_then(|p| p.strip_prefix(r"\\?\"))
        .map(PathBuf::from)
        .unwrap_or(path)
}

fn dispatch(s: &mut State, action: Action) {
    let slot = action.slot();
    // A person can always walk in, also while an agent command is running.
    if s.busy.contains(&slot) && !matches!(action, Action::TakeOver(_)) {
        return;
    }
    if s.demo {
        s.message = Ok(format!("Demo: {action:?}"));
        return;
    }
    s.busy.push(slot);
    s.message = Ok(match &action {
        Action::TakeOver(_) => {
            "You are inside. Use the bar at the top or Ctrl+F12 to come back".into()
        }
        Action::Start(slot, _) => format!("Checking the build and launching client {slot}"),
        Action::Enter(slot) => format!("Taking client {slot} into the world"),
        Action::Restart(slot) => format!("Relaunching client {slot}"),
        _ => "Working".into(),
    });
    let (tx, wake) = (s.sender.clone(), Arc::clone(&s.wake));
    thread::spawn(move || {
        let _ = tx.send(Update::Done(
            slot,
            perform(action).map_err(|e| e.to_string()),
        ));
        wake();
    });
}

fn select(s: &mut State, slot: Slot) {
    s.selected = slot;
    s.scope = Scope::Client;
}

fn open_sessions(s: &mut State) {
    let mut runs = if s.demo {
        Vec::new()
    } else {
        client::runs().unwrap_or_default()
    };
    runs.sort_by_key(|(_, created, _)| std::cmp::Reverse(*created));
    let runs = runs
        .iter()
        .enumerate()
        .map(|(at, (slot, created, path))| {
            // This run ends where the next one of the same client begins.
            let end = runs[..at]
                .iter()
                .rev()
                .find(|r| r.0 == *slot)
                .map_or(u64::MAX, |r| r.1);
            let mut shots: Vec<_> = std::fs::read_dir(path)
                .into_iter()
                .flatten()
                .flatten()
                .map(|f| f.path())
                .filter(|p| p.extension().is_some_and(|e| e == "png" || e == "bmp"))
                .collect();
            shots.sort();
            let inside = |e: &&Event| {
                e.client == *slot && (created.saturating_sub(2000)..end).contains(&e.at_ms)
            };
            Run {
                slot: *slot,
                created_ms: *created,
                path: path.clone(),
                shots,
                events: s.events.iter().filter(inside).cloned().collect(),
            }
        })
        .collect();
    s.sessions = Some(Sessions {
        runs,
        selected: 0,
        shot: None,
    });
    select_run(s, 0);
}

fn select_run(s: &mut State, at: usize) {
    if let Some(sessions) = &mut s.sessions {
        sessions.selected = at;
        let last = sessions.runs.get(at).and_then(|r| r.shots.last());
        sessions.shot = last.and_then(|p| capture::load(p).ok()).map(pixels);
    }
}

fn pixels(f: capture::Frame) -> Pixels {
    Pixels::from_rgba(f.width, f.height, f.bytes)
}

const TITLE: &str = "Everfall Client Manager";

/// Whether this program's own window is minimized. Another manager has the same title.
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
fn setup(s: &mut State, wake: rune::Waker) {
    s.wake = Arc::clone(&wake);
    let (tx, notify) = (s.sender.clone(), Arc::clone(&wake));
    thread::spawn(move || {
        let mut world = server::Follower::default();
        let send = |sample, world: &server::Follower| {
            // Read after sampling, which logs stage changes.
            let events = control::recent(400).unwrap_or_default();
            let logs = SLOTS.map(|slot| progress::game_lines(slot, 60).unwrap_or_default());
            let server = world.lines.iter().cloned().collect();
            let update = Update::Sample(Box::new(sample), events, Box::new(logs), server);
            let sent = tx.send(update).is_ok();
            notify();
            sent
        };
        // Clients and their logs first: the counters and the server log are slower to open.
        send(Query::clients_only().sample(), &world);
        let mut query = Query::open();
        loop {
            // Without a server there is nothing to add; the panel says so.
            let _ = world.read();
            // CPU and disk rates need two readings, so the wait comes first.
            thread::sleep(Duration::from_secs(1));
            let sample = query
                .as_mut()
                .map_err(|e| e.clone())
                .and_then(Query::sample);
            if !send(sample, &world) {
                break;
            }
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
                    if shown[at].swap(control::now_ms(), Relaxed) == 0 {
                        let _ = tx.send(Update::FirstPicture);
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
fn init() -> State {
    let (sender, updates) = mpsc::channel();
    State {
        wake: Arc::new(|| {}),
        updates,
        sender,
        sample: Sample::default(),
        system: VecDeque::new(),
        tracks: Default::default(),
        events: control::recent(400).unwrap_or_default(),
        logs: Default::default(),
        frames: Default::default(),
        shown: Arc::default(),
        logo: logo::load()
            .ok()
            .map(|(size, rgba)| Pixels::from_rgba(size, size, rgba)),
        server: Vec::new(),
        selected: SLOTS[0],
        scope: Scope::All,
        everything: true,
        tab: Tab::Activity,
        sessions: None,
        interval: Arc::new(AtomicU64::new(50)),
        busy: Vec::new(),
        message: Ok("Ready".into()),
        demo: false,
    }
}

fn push<T>(track: &mut VecDeque<T>, value: T) {
    if track.len() == HISTORY {
        track.pop_front();
    }
    track.push_back(value);
}

fn accept_sample(s: &mut State, sample: Sample) {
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
    s.sample = sample;
}

fn poll(s: &mut State, _: f64, _: &mut rune::Tx) -> bool {
    let mut dirty = false;
    while let Ok(update) = s.updates.try_recv() {
        if s.demo {
            continue;
        }
        dirty = true;
        match update {
            Update::Sample(sample, events, logs, server) => {
                s.server = server;
                s.events = events;
                s.logs = *logs;
                match *sample {
                    Ok(sample) => accept_sample(s, sample),
                    Err(e) => s.message = Err(e),
                }
            }
            Update::FirstPicture => {}
            Update::Done(slot, message) => {
                if let Some(at) = s.busy.iter().position(|b| *b == slot) {
                    s.busy.swap_remove(at);
                }
                s.message = message;
            }
        }
    }
    dirty
}

/// The real clients, for headless pictures of the app.
fn snapshot(s: &mut State) {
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
    s.logs = SLOTS.map(|slot| progress::game_lines(slot, 60).unwrap_or_default());
    s.events = control::recent(400).unwrap_or_default();
    let mut world = server::Follower::default();
    let _ = world.read();
    s.server = world.lines.into();
    for slot in SLOTS {
        if let Ok(f) = capture::preview(slot) {
            s.frames[index(slot)] = pixels(f);
            s.shown[index(slot)].store(control::now_ms(), Relaxed);
        }
    }
}

/// Fixed clients in every kind of state, for tests that press the buttons.
#[expect(
    clippy::cast_precision_loss,
    reason = "counts and times shown to a person; far below 2^23"
)]
fn demo(s: &mut State) {
    use progress::{Line, Progress, Stage};
    s.demo = true;
    let lease = control::Lease {
        agent: "scout".into(),
        doing: Some("Walk forward for 1.5 s".into()),
        since_ms: 0,
        until_ms: u64::MAX,
        probe: None,
    };
    let holders = [Holder::Agent(lease), Holder::Human, Holder::Free];
    let stages = [Stage::InWorld, Stage::InWorld, Stage::Disconnected];
    for tick in 0..HISTORY {
        let wave = (tick as f64 / 7.).sin();
        let usage = |k: f64| Usage {
            cpu_percent: Some(8. * k + 2. * wave),
            ram_mib: Some(6300. * k),
            gpu_percent: Some(18. * k + 5. * wave),
            vram_mib: Some(1000. * k),
            read_mib_s: Some(0.4),
            write_mib_s: Some(1.2),
        };
        let clients = (0..3)
            .map(|i| metrics::Client {
                slot: SLOTS[i],
                pid: 1000 + i as u32,
                holder: holders[i].clone(),
                probe: (i == 0).then(|| control::Probe {
                    pid: 2000,
                    created: 0,
                    label: "watch.py".into(),
                }),
                fps: Some(20. + wave),
                progress: Some(Progress {
                    stage: stages[i],
                    attention: None,
                    stage_seconds: 700,
                    up_seconds: 754,
                    seconds_to_world: (stages[i] == Stage::InWorld).then_some(48.2),
                    moving: (stages[i] == Stage::InWorld).then_some(i == 0),
                    position: Some([9341.9, 2789.2]),
                }),
                usage: usage(1.),
            })
            .collect();
        accept_sample(
            s,
            Sample {
                manager: Usage::default(),
                system: usage(3.),
                manager_and_clients: usage(3.),
                clients,
            },
        );
    }
    for (i, shade) in [60, 90, 40].into_iter().enumerate() {
        s.frames[i] = Pixels::from_rgba(16, 9, [shade, shade, shade / 2, 255].repeat(16 * 9));
        s.shown[i].store(control::now_ms(), Relaxed);
    }
    s.events = [
        "Launched, PID 1000",
        "In the world, 48 s after launch",
        "Human took control. Agents are blocked",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, event)| Event {
        at_ms: 1_797_973_000_000 + i as u64 * 60_000,
        client: SLOTS[0],
        event: event.into(),
    })
    .collect();
    s.logs[0] = vec![Line {
        at_ms: 1_797_973_000_000,
        level: "Info".into(),
        text: "[GameConnection] spawn point found".into(),
    }];
    s.server = vec![server::Line {
        at_ms: 1_797_973_000_000,
        client: Some(SLOTS[0]),
        text: "Started walking at 9342, 2789".into(),
    }];
    s.message = Ok("Ready".into());
}

const USAGE: &str = "Usage: efm COMMAND
  status [CLIENT] | events [COUNT] | logs CLIENT [COUNT] | server [COUNT] | metrics | doctor | controllers [SECONDS]
  start CLIENT... | enter CLIENT | close CLIENT | capture CLIENT | fit CLIENT | focus CLIENT | changes CLIENT
  key CLIENT NAME|0xSCAN MS | text CLIENT STRING | button CLIENT left|right|middle MS
  look CLIENT DX DY | wheel CLIENT STEPS
  click|rclick|move CLIENT X Y     pixels of the `capture` picture
  restart CLIENT                   closes it, launches it again and enters the world
  segments CLIENT PLAN [OUT] [CORPUS]   drive a labelled input plan and write segments.json
  snapshot CLIENT                  snapshot Game.log, world log slice and gateway traffic
  services status|stop | services start [ACTOR [OBJECTIVE...]]   gateway, world server and Caddy
  services trust                     make Windows trust the certificate Caddy uses now
  install check|patch              check the private game copy, or write its one change on disk
  shrink FILE [OUT] [MAXPX] | diff BEFORE AFTER   offline picture tools
  probe CLIENT -- PROGRAM ARGS...  runs a measuring program with EVERFALL_CLIENT_PID set; the client
                                   stays reserved until it ends, and `efm` returns its exit code
  lock CLIENT SECONDS | unlock CLIENT   (commands reserve the client for 2 minutes by themselves)
  takeover CLIENT [SECONDS] | release CLIENT | home   (for people, not for agents)
Set EFM_AGENT to the name other agents and people should see.
Errors start with `busy:` (another agent has it) or `human_control:` (a person has it) or
`needs_you:` (`enter` met something unexpected: look at its picture, answer it, run `enter` again) or
`disconnected:` (run `restart`) or
`probe_running:` (a probe is attached: no unlock, close or restart until it ends).";

fn status(slot: Slot) -> client::Result<serde_json::Value> {
    let mut status = match client::pid(slot) {
        Ok(pid) => serde_json::json!({
            "client": slot, "running": true, "pid": pid, "holder": control::holder(slot),
            "progress": progress::read(slot)?,
        }),
        Err(_) => serde_json::json!({"client": slot, "running": false}),
    };
    // A probe can outlive its game, and it keeps the client reserved.
    if let Some(probe) = control::probe(slot) {
        status["probe"] = serde_json::json!(probe);
    }
    Ok(status)
}

fn shrink(
    source: &str,
    out: Option<&std::path::Path>,
    max_px: u32,
) -> client::Result<serde_json::Value> {
    let result = image::shrink(std::path::Path::new(source), out, max_px)?;
    Ok(serde_json::json!({
        "result": result.path.display().to_string(),
        "shrunk": result.shrunk,
        "width": result.width,
        "height": result.height,
    }))
}

fn run_segments(
    slot: Slot,
    plan: &str,
    out: Option<&str>,
    corpus: Option<&str>,
) -> client::Result<()> {
    let segments = segments::plan(plan).ok_or_else(|| {
        format!(
            "Unknown plan {plan}; expected one of {}",
            segments::names().join(", ")
        )
    })?;
    let seconds = segments::total_seconds(segments) + 30;
    let (path, count) = as_agent(slot, "Record input segments", seconds, || {
        segments::run(slot, plan, out, corpus)
    })?;
    println!(
        "{}",
        serde_json::json!({
            "result": path.display().to_string(),
            "plan": plan,
            "segments": count,
        })
    );
    Ok(())
}

fn server_lines(count: usize) -> client::Result<Vec<server::Line>> {
    let mut world = server::Follower::default();
    world.read()?;
    let skip = world.lines.len().saturating_sub(count);
    Ok(world.lines.into_iter().skip(skip).collect())
}

#[expect(
    clippy::too_many_lines,
    reason = "one match arm per command; splitting hides the CLI table"
)]
fn cli(args: &[String]) -> client::Result<()> {
    use serde_json::{json, to_value};
    let print = |value: serde_json::Value| println!("{value}");
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["status"] => {
            for slot in SLOTS {
                print(status(slot)?);
            }
        }
        ["events"] => control::recent(20)?
            .iter()
            .try_for_each(|e| to_value(e).map(print))?,
        ["events", count] => control::recent(count.parse()?)?
            .iter()
            .try_for_each(|e| to_value(e).map(print))?,
        ["server"] => server_lines(40)?
            .iter()
            .try_for_each(|l| to_value(l).map(print))?,
        ["server", count] => server_lines(count.parse()?)?
            .iter()
            .try_for_each(|l| to_value(l).map(print))?,
        ["metrics"] => {
            let mut query = Query::open()?;
            query.sample()?;
            thread::sleep(Duration::from_secs(1));
            print(to_value(query.sample()?)?);
        }
        ["doctor"] => print(json!({"result": client::doctor()?})),
        ["services", "status"] => services::status()?.into_iter().for_each(print),
        ["services", "start", ref world @ ..] => {
            services::start(world)?.into_iter().for_each(print);
        }
        ["services", "trust"] => print(trust::apply()?),
        ["services", "stop"] => services::stop()?.into_iter().for_each(print),
        ["install", "check"] => {
            let findings = install::check()?;
            findings.iter().try_for_each(|f| to_value(f).map(print))?;
            if findings.iter().any(|f| !f.ok) {
                return Err("The private game copy or this computer is not ready".into());
            }
        }
        ["install", "patch"] => print(json!({"result": install::patch()?})),
        ["controllers"] => input::controllers(0)?,
        ["controllers", seconds] => input::controllers(seconds.parse()?)?,
        ["home"] => client::home()?,
        ["diff", before, after] => {
            print(to_value(image::diff(
                std::path::Path::new(before),
                std::path::Path::new(after),
            )?)?);
        }
        ["shrink", source] => print(shrink(source, None, image::DEFAULT_MAX_PX)?),
        ["shrink", source, out] => print(shrink(
            source,
            Some(std::path::Path::new(out)),
            image::DEFAULT_MAX_PX,
        )?),
        ["shrink", source, out, max] => {
            let max: u32 = max.parse()?;
            if max == 0 {
                return Err("MAXPX must be at least 1".into());
            }
            print(shrink(source, Some(std::path::Path::new(out)), max)?);
        }
        ["snapshot", slot] => {
            let slot: Slot = slot.parse()?;
            let snap = snapshot::snapshot(slot)?;
            let mut value = json!({
                "result": snap.path.display().to_string(),
                "world_log_lines": snap.world_lines,
            });
            if let Some(note) = snap.note {
                value["note"] = json!(note);
            }
            print(value);
        }
        ["start", ref slots @ ..] if !slots.is_empty() => {
            for slot in slots {
                let slot = slot.parse()?;
                let result = client::start(slot, Owner::Ai)?;
                control::acquire(slot, None, 0)?;
                print(json!({"result": result}));
            }
        }
        ["probe", slot, "--", program, ref rest @ ..] => {
            let code = probe::run(slot.parse()?, program, rest)?;
            if code != 0 {
                std::process::exit(code);
            }
        }
        [command, slot, ref rest @ ..] => {
            let slot: Slot = slot.parse()?;
            match (command, rest) {
                ("status", []) => print(status(slot)?),
                ("logs", []) => progress::game_lines(slot, 40)?
                    .iter()
                    .try_for_each(|l| to_value(l).map(print))?,
                ("logs", [count]) => {
                    progress::game_lines(slot, count.parse()?)?
                        .iter()
                        .try_for_each(|l| to_value(l).map(print))?;
                }
                ("lock", [seconds]) => {
                    control::acquire(slot, None, seconds.parse::<u64>()?.min(3600))?;
                    print(json!({"holder": control::holder(slot)}));
                }
                ("unlock", []) => {
                    control::unlock(slot)?;
                    print(json!({"holder": control::holder(slot)}));
                }
                ("enter", []) => {
                    print(
                        json!({"result": as_agent(slot, "Enter the world", 600, || input::enter_world(slot))?}),
                    );
                }
                ("close", []) => {
                    print(
                        json!({"result": as_agent(slot, "Close the client", 0, || client::close(slot))?}),
                    );
                    control::unlock(slot)?;
                }
                ("capture", []) => print(json!({"result": capture::capture(slot)?})),
                ("restart", []) => print(json!({"result": restart(slot)?})),
                ("fit", []) => as_agent(slot, "Resize the window", 0, || input::fit(slot))?,
                ("focus", []) => print(input::focus(slot)?),
                ("changes", []) => print(to_value(profile::compare(slot)?)?),
                ("takeover", []) => client::take_over(slot, None)?,
                ("takeover", [seconds]) => {
                    client::take_over(slot, Some(Duration::from_secs(seconds.parse()?)))?;
                }
                ("release", []) => control::set(slot, Owner::Ai)?,
                ("segments", [plan]) => run_segments(slot, plan, None, None)?,
                ("segments", [plan, out]) => run_segments(slot, plan, Some(out), None)?,
                ("segments", [plan, out, corpus]) => {
                    run_segments(slot, plan, Some(out), Some(corpus))?;
                }
                ("key" | "text" | "button" | "look" | "wheel" | "click" | "rclick" | "move", _) => {
                    let doing = input::describe(command, &args[2..]);
                    as_agent(slot, &doing, 0, || input::post(command, slot, &args[2..]))?;
                    print(json!({"posted": args}));
                }
                _ => return Err(USAGE.into()),
            }
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    // Without this, `--help` opens the window and blocks the agent that asked.
    if matches!(
        args.first().map(String::as_str),
        Some("--help" | "-h" | "help")
    ) {
        println!("{USAGE}");
    } else if args.first().is_none_or(|a| a.starts_with("--")) {
        rune::App::new(AppSpec {
            scenes: &[("monitor", snapshot), ("demo", demo)],
            fonts: &[
                include_bytes!("../assets/fonts/Inter-VF.ttf"),
                include_bytes!("../assets/fonts/Newsreader-VF.ttf"),
            ],
            families: ("Inter", "ui-monospace"),
            min_size: Some((1120., 720.)),
            setup: Some(setup),
            poll: Some(poll),
            ..AppSpec::new(TITLE, (1640., 960.), init, view::root)
        })
        .titlebar(rune::Titlebar::new(view::TITLE_HEIGHT))
        .run();
    } else if let Err(e) = cli(&args) {
        eprintln!("{}", serde_json::json!({"error": e.to_string()}));
        std::process::exit(1)
    }
}
