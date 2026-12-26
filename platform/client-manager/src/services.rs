//! The local services a client needs: gateway, world server and Caddy.
//!
//! A service is recognised by the path of its executable, so one started by hand counts too.
use crate::{
    client::{self, Result, SLOTS},
    control::{now_ms, tail},
    metrics::Usage,
    ports,
    progress::Line,
    trust,
};
use serde::Serialize;
use serde_json::{Value, to_value};
use std::{
    collections::BTreeSet,
    fs,
    net::ToSocketAddrs,
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use windows::{
    Wdk::System::Threading::{NtQueryInformationProcess, ProcessCommandLineInformation},
    Win32::{
        Foundation::{
            HANDLE, HANDLE_FLAG_INHERIT, HANDLE_FLAGS, HLOCAL, LocalFree, SetHandleInformation,
            UNICODE_STRING, WAIT_OBJECT_0,
        },
        System::Threading::{
            CREATE_NO_WINDOW, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
            PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject,
        },
        UI::Shell::CommandLineToArgvW,
    },
    core::HSTRING,
};

/// `checks all` reads the port here and compares it with what Caddy forwards to.
const GATEWAY_ARGS: [&str; 2] = ["--port", "8080"];
const GATEWAY_PORT: u16 = match u16::from_str_radix(GATEWAY_ARGS[1], 10) {
    Ok(port) => port,
    Err(_) => panic!("the gateway's port is a number"),
};
const WORLD_PORT: u16 = 9000;
const CADDY_PORT: u16 = 443;
const START_LIMIT: Duration = Duration::from_secs(10);
/// One actor per client, or the server cannot show one player to another. These two entered the
/// world together (run-20261220-two-actors-b). With `ffeeddcc...1100` the client stayed black.
const PEER_ACTORS: &str = "00112233445566778899aabbccddeeff,0a1b2c3d4e5f60718293a4b5c6d7e8f9";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Service {
    Gateway,
    World,
    Caddy,
}
/// The order they start in. They stop in reverse.
pub(crate) const ALL: [Service; 3] = [Service::Gateway, Service::World, Service::Caddy];

/// What to do with the services.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Change {
    /// Starts what is missing.
    Start,
    Stop,
    Restart,
}

/// What a change did to one process.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Changed {
    pub service: Service,
    pub pid: u32,
    /// `started`, `stopped` or `already running`.
    pub result: &'static str,
}

/// One service as it is now.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Status {
    pub service: Service,
    pub running: bool,
    pub pids: Vec<u32>,
    /// It holds its port, so clients reach it.
    pub answers: bool,
    /// Another program that holds its port. The service cannot start while it runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub taken_by: Option<String>,
    pub up_seconds: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct Report {
    pub services: Vec<Status>,
    /// The clients that need the services now.
    pub users: Vec<String>,
}

/// The game's host names, which have to point to this computer.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "service", rename = "names")]
pub(crate) struct Names {
    pub local: usize,
    pub elsewhere: Vec<String>,
}

impl Service {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Gateway => "gateway",
            Self::World => "world",
            Self::Caddy => "caddy",
        }
    }

    /// Its name for a person.
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Gateway => "Gateway",
            Self::World => "World server",
            Self::Caddy => "Caddy",
        }
    }

    pub(crate) fn exe(self) -> PathBuf {
        client::repo().join(match self {
            Self::Gateway => "server/target/release/everfall-gateway.exe",
            Self::World => "server/target/debug/everfall-worldd.exe",
            Self::Caddy => "deploy/bin/caddy.exe",
        })
    }

    pub(crate) fn port(self) -> u16 {
        match self {
            Self::Gateway => GATEWAY_PORT,
            Self::World => WORLD_PORT,
            Self::Caddy => CADDY_PORT,
        }
    }

    fn log(self) -> PathBuf {
        client::repo().join(format!(".azoth/logs/{}.log", self.name()))
    }

    /// The processes that hold its port. The world server speaks only UDP.
    fn port_holders(self) -> Vec<u32> {
        let held = match self {
            Self::World => ports::udp(),
            Self::Gateway | Self::Caddy => ports::tcp(),
        };
        let held = held.unwrap_or_default().into_iter();
        held.filter(|(port, _)| *port == self.port())
            .map(|(_, pid)| pid)
            .collect()
    }

    fn status(self, processes: &[(u32, String)]) -> Status {
        let pids = self.pids(processes);
        let holders = self.port_holders();
        let answers = pids.iter().any(|pid| holders.contains(pid));
        let since = pids.first().and_then(|pid| client::running_since(*pid));
        Status {
            service: self,
            running: !pids.is_empty(),
            answers,
            taken_by: holders.first().filter(|_| !answers).map(|pid| {
                let program = processes.iter().find(|(other, _)| other == pid);
                let name = program.map_or("A program", |(_, name)| name.as_str());
                format!("{name} (PID {pid})")
            }),
            up_seconds: since.map(|since| now_ms().saturating_sub(client::unix_ms(since)) / 1000),
            pids,
            usage: None,
        }
    }

    fn pids(self, processes: &[(u32, String)]) -> Vec<u32> {
        let Ok(exe) = self.exe().canonicalize() else {
            return Vec::new();
        };
        let name = exe.file_name().unwrap_or_default().to_string_lossy();
        processes
            .iter()
            .filter(|(_, running)| running.eq_ignore_ascii_case(&name))
            .map(|(pid, _)| *pid)
            .filter(|pid| client::image_of(*pid).is_some_and(|path| path == exe))
            .collect()
    }

    fn command(self, world_args: &[&str]) -> Command {
        let repo = client::repo();
        let mut command = Command::new(self.exe());
        command.current_dir(&repo);
        match self {
            Self::Gateway => {
                command.args(GATEWAY_ARGS);
            }
            Self::World => {
                command.arg(WORLD_PORT.to_string()).args(world_args);
                // The map and `efm status` read each player's position from these lines.
                if std::env::var_os("EVERFALL_INPUT_VERBOSE").is_none() {
                    command.env("EVERFALL_INPUT_VERBOSE", "1");
                }
                if world_args.is_empty() && std::env::var_os("EVERFALL_PEER_ACTORS").is_none() {
                    command.env("EVERFALL_PEER_ACTORS", PEER_ACTORS);
                }
            }
            Self::Caddy => {
                command
                    .args(["run", "--config", "Caddyfile.json"])
                    .current_dir(repo.join("deploy"))
                    .env("XDG_DATA_HOME", repo.join(".azoth/caddy/data"))
                    .env("XDG_CONFIG_HOME", repo.join(".azoth/caddy/config"));
            }
        }
        command
    }

    /// Starts it with a new log, keeping the one before, and waits until it is ready.
    fn start(self, world_args: &[&str]) -> Result<u32> {
        let path = self.log();
        fs::create_dir_all(path.parent().ok_or("No logs folder")?)?;
        if path.exists() {
            fs::rename(&path, path.with_extension("previous.log"))?;
        }
        let log = fs::File::create(&path)?;
        let mut command = self.command(world_args);
        if self == Self::World {
            match crate::world_control::Inbound::create() {
                Ok(inbound) => {
                    command.env(crate::world_control::ENABLE_ENV, "1");
                    command.stdin(inbound.stdio());
                }
                Err(error) => {
                    eprintln!("world control unavailable, using silence fallback: {error}");
                    command.stdin(Stdio::null());
                }
            }
        } else {
            command.stdin(Stdio::null());
        }
        let mut child = command
            .stdout(log.try_clone()?)
            .stderr(log)
            .creation_flags(CREATE_NO_WINDOW.0)
            .spawn()
            .map_err(|e| format!("{}: {e}", self.exe().display()))?;
        if self == Self::World {
            fs::create_dir_all(client::sessions())?;
            fs::write(
                client::sessions().join("world-log"),
                path.to_string_lossy().as_bytes(),
            )?;
        }
        let started = Instant::now();
        let failed = |what: String| {
            let said = tail(&path, 4096).unwrap_or_default();
            let said = said.lines().rfind(|line| !line.trim().is_empty());
            let said = said.map_or_else(|| "It wrote nothing".into(), without_secrets);
            format!(
                "{} {what}: {said}. Its log is {}",
                self.name(),
                path.display()
            )
        };
        loop {
            thread::sleep(Duration::from_millis(250));
            if let Some(status) = child.try_wait()? {
                return Err(failed(format!("ended at once ({status})")).into());
            }
            if self.port_holders().contains(&child.id()) {
                return Ok(child.id());
            }
            if started.elapsed() > START_LIMIT {
                return Err(failed("does not answer".into()).into());
            }
        }
    }
}

/// The services named by these words, or `None` when one is something else.
pub(crate) fn named(words: &[&str]) -> Option<Vec<Service>> {
    words
        .iter()
        .map(|word| ALL.into_iter().find(|service| service.name() == *word))
        .collect()
}

/// Every host name Caddy serves, from its configuration.
fn host_names(config: &Value, names: &mut BTreeSet<String>) {
    match config {
        Value::Object(fields) => {
            for (key, value) in fields {
                match value {
                    Value::Array(hosts) if key == "host" => {
                        names.extend(hosts.iter().filter_map(Value::as_str).map(str::to_owned));
                    }
                    _ => host_names(value, names),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| host_names(item, names)),
        _ => {}
    }
}

fn is_local(name: &str) -> bool {
    (name, 443).to_socket_addrs().is_ok_and(|mut found| {
        let mut any = false;
        found.all(|address| {
            any = true;
            address.ip().is_loopback()
        }) && any
    })
}

pub(crate) fn names() -> Result<Names> {
    let config = fs::read(client::repo().join("deploy/Caddyfile.json"))?;
    let mut names = BTreeSet::new();
    host_names(&serde_json::from_slice(&config)?, &mut names);
    let (local, elsewhere): (Vec<_>, Vec<_>) = names.into_iter().partition(|name| is_local(name));
    Ok(Names {
        local: local.len(),
        elsewhere,
    })
}

/// The clients of this manager, and private clients somebody started by hand.
fn users(processes: &[(u32, String)]) -> Vec<String> {
    let clients: Vec<_> = SLOTS
        .into_iter()
        .filter_map(|slot| Some((client::pid(slot).ok()?, format!("Client {slot}"))))
        .collect();
    let exe = client::exe().ok();
    let others = processes
        .iter()
        .filter(|(pid, name)| {
            name.eq_ignore_ascii_case("NewWorld.exe")
                && !clients.iter().any(|(client, _)| client == pid)
                && exe.is_some()
                && client::image_of(*pid) == exe
        })
        .map(|(pid, _)| format!("A private client started by hand (PID {pid})"));
    let own = clients.iter().map(|(_, name)| name.clone());
    own.chain(others).collect()
}

pub(crate) fn report() -> Result<Report> {
    let processes = client::processes()?;
    Ok(Report {
        services: ALL.map(|service| service.status(&processes)).into(),
        users: users(&processes),
    })
}

/// One line per service, one for the game's host names and one for Caddy's certificate.
pub(crate) fn status() -> Result<Vec<Value>> {
    let mut lines = Vec::new();
    for service in report()?.services {
        lines.push(to_value(service)?);
    }
    lines.push(to_value(names()?)?);
    lines.push(to_value(trust::status())?);
    Ok(lines)
}

/// Why the services cannot stop now.
pub(crate) fn refusal(users: &[String]) -> Option<String> {
    match users {
        [] => None,
        [one] => Some(format!("{one} is using the services: close it first")),
        [others @ .., last] => Some(format!(
            "{} and {last} are using the services: close them first",
            others.join(", ")
        )),
    }
}

/// Why this change would end somebody's work or fail halfway.
fn blocked(change: Change, chosen: &[Service], report: &Report) -> Option<String> {
    let in_use = || refusal(&report.users).filter(|_| change != Change::Start);
    let taken = || {
        let missing = report.services.iter().filter(|status| {
            change != Change::Stop && !status.running && chosen.contains(&status.service)
        });
        missing.into_iter().find_map(|status| {
            let (who, service) = (status.taken_by.as_ref()?, status.service);
            let (name, port) = (service.title(), service.port());
            Some(format!(
                "{who} has port {port}, which {name} needs: end it first"
            ))
        })
    };
    in_use().or_else(taken)
}

/// Why a person cannot ask for this change now.
pub(crate) fn why_not(change: Change, chosen: &[Service], report: &Report) -> Option<String> {
    let mut states = report
        .services
        .iter()
        .filter(|status| chosen.contains(&status.service));
    let nothing = match change {
        Change::Start => states
            .all(|status| status.running)
            .then_some("Already running"),
        Change::Stop | Change::Restart => {
            (!states.any(|status| status.running)).then_some("Not running")
        }
    };
    let nothing = nothing.map(str::to_owned);
    nothing.or_else(|| blocked(change, chosen, report))
}

/// What has to stop and then what has to start, each in its order.
fn steps(change: Change, chosen: &[Service]) -> (Vec<Service>, Vec<Service>) {
    let forward: Vec<_> = ALL.into_iter().filter(|s| chosen.contains(s)).collect();
    let backward = || forward.iter().rev().copied().collect();
    match change {
        Change::Start => (Vec::new(), forward),
        Change::Stop => (backward(), Vec::new()),
        Change::Restart => (backward(), forward),
    }
}

/// Starts, stops or restarts services, one after another. `world_args` are the actor GUID and
/// objective ids of the world server; without them, each of two clients gets its own actor.
/// A restart keeps the ones it runs with.
pub(crate) fn change(
    change: Change,
    chosen: &[Service],
    world_args: &[&str],
) -> Result<Vec<Changed>> {
    // Nobody launches a client, and nobody else changes the services, until this is done.
    let _lock = client::exclusive()?;
    let now = report()?;
    if let Some(why) = blocked(change, chosen, &now) {
        return Err(why.into());
    }
    let pids = |service| {
        let status = now.services.iter().find(|s| s.service == service);
        status.map_or(&[][..], |s| &s.pids)
    };
    let world = pids(Service::World).first();
    if change == Change::Start && !world_args.is_empty() && world.is_some() {
        return Err("The world server is already running: stop it to change its arguments".into());
    }
    let (stops, starts) = steps(change, chosen);
    let kept = match world {
        Some(pid) if change == Change::Restart && starts.contains(&Service::World) => {
            // The first one is the port.
            arguments(*pid)?.split_off(1)
        }
        _ => world_args.iter().map(|&arg| arg.to_owned()).collect(),
    };
    let world_args: Vec<_> = kept.iter().map(String::as_str).collect();
    let mut done = Vec::new();
    for service in stops {
        for &pid in pids(service) {
            end(service, pid)?;
            done.push(Changed {
                service,
                pid,
                result: "stopped",
            });
        }
    }
    keep_own_output()?;
    for service in starts {
        let running = pids(service).first().filter(|_| change == Change::Start);
        let (pid, result) = match running {
            Some(pid) => (*pid, "already running"),
            None => (service.start(&world_args)?, "started"),
        };
        done.push(Changed {
            service,
            pid,
            result,
        });
    }
    Ok(done)
}

/// Without this the services would inherit our output, and whoever reads it would wait for them.
fn keep_own_output() -> Result<()> {
    let own = [
        std::io::stdin().as_raw_handle(),
        std::io::stdout().as_raw_handle(),
        std::io::stderr().as_raw_handle(),
    ];
    for handle in own.into_iter().filter(|handle| !handle.is_null()) {
        // SAFETY: a standard handle of this process; only its inherit flag changes.
        unsafe { SetHandleInformation(HANDLE(handle), HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS(0))? }
    }
    Ok(())
}

fn end(service: Service, pid: u32) -> Result<()> {
    let access = PROCESS_TERMINATE | PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION;
    // SAFETY: the handle is owned by the guard below.
    let handle = unsafe { OpenProcess(access, false, pid)? };
    // SAFETY: opened above and closed only by this guard.
    let _owner = unsafe { OwnedHandle::from_raw_handle(handle.0) };
    // The open handle keeps the PID from being reused, so this answer stays true.
    if client::image_of(pid) != service.exe().canonicalize().ok() {
        return Err(format!("{} (PID {pid}) has just ended", service.name()).into());
    }
    // SAFETY: the open handle names the service checked above.
    unsafe { TerminateProcess(handle, 0)? }
    // SAFETY: waits on the same open handle.
    if unsafe { WaitForSingleObject(handle, 10_000) } != WAIT_OBJECT_0 {
        return Err(format!("{} (PID {pid}) is still running", service.name()).into());
    }
    Ok(())
}

/// What a running program was started with, without its own name.
fn arguments(pid: u32) -> Result<Vec<String>> {
    // SAFETY: the handle is owned by the guard below.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)? };
    // SAFETY: opened above and closed only by this guard.
    let _owner = unsafe { OwnedHandle::from_raw_handle(handle.0) };
    // A command line has at most 32767 characters. Words keep the record at its start aligned.
    let mut words = vec![0_u64; 9000];
    // SAFETY: the buffer is writable for the length it is given with.
    unsafe {
        NtQueryInformationProcess(
            handle,
            ProcessCommandLineInformation,
            words.as_mut_ptr().cast(),
            size_of_val(&words[..]) as u32,
            std::ptr::null_mut(),
        )
        .ok()?;
    }
    // SAFETY: Windows wrote this record at the start of the aligned buffer.
    let line = unsafe { &*words.as_ptr().cast::<UNICODE_STRING>() };
    // SAFETY: the record points at `Length` bytes inside the same buffer.
    let line = unsafe { std::slice::from_raw_parts(line.Buffer.0, usize::from(line.Length) / 2) };
    let mut count = 0;
    // SAFETY: the string is terminated and `count` is writable.
    let list = unsafe { CommandLineToArgvW(&HSTRING::from_wide(line), &raw mut count) };
    if list.is_null() {
        return Err(windows::core::Error::from_thread().into());
    }
    // SAFETY: Windows returned `count` strings that live until the list is freed.
    let words = unsafe { std::slice::from_raw_parts(list, count as usize) };
    let words = words
        .iter()
        // SAFETY: each one is terminated and still alive.
        .map(|word| unsafe { word.to_string() })
        .skip(1)
        .collect::<std::result::Result<_, _>>();
    // SAFETY: the list came from the call above and is not used again.
    unsafe { LocalFree(Some(HLOCAL(list.cast()))) };
    Ok(words?)
}

/// The text without what could sign somebody in: queries and long codes.
fn without_secrets(text: &str) -> String {
    let is_code = |c: char| c.is_ascii_alphanumeric() || "_+=:-".contains(c);
    let mut clean = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let word = rest.find(|c| is_code(c) != is_code(first));
        let (word, after) = rest.split_at(word.unwrap_or(rest.len()));
        let secret =
            word.len() >= 32 || (word.len() >= 20 && word.contains(|c| char::is_ascii_digit(&c)));
        if is_code(first) && secret {
            clean.push('…');
        } else {
            clean.push_str(word);
        }
        rest = after;
        if word.ends_with('?') {
            clean.push('…');
            rest = &rest[rest.find([' ', '"']).unwrap_or(rest.len())..];
        }
    }
    clean
}

/// `[gw] GET /ping "GET /ping HTTP/1.1" 200 -`, or what the gateway did for the request.
fn gateway_line(line: &str) -> Option<Line> {
    let text = line.strip_prefix("[gw] ").unwrap_or(line).trim();
    if text.is_empty() {
        return None;
    }
    let answered = text
        .split_once(" \"")
        .and_then(|(request, rest)| Some((request, rest.rsplit_once("\" ")?.1)));
    let (text, level) = match answered {
        Some((request, code)) => {
            let code = code.trim_end_matches(" -");
            let level = if code.starts_with('5') {
                "Error"
            } else {
                "Info"
            };
            (format!("{request} {code}"), level)
        }
        None => (text.to_owned(), "Info"),
    };
    Some(Line {
        // The gateway does not write the time.
        at_ms: None,
        level: level.into(),
        text: without_secrets(&text),
    })
}

/// Caddy writes one JSON object per line. Only these fields are shown: headers stay out.
fn caddy_line(line: &str) -> Option<Line> {
    let record: Value = serde_json::from_str(line).ok()?;
    let word = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let request = &record["request"];
    let text = if request.is_object() {
        let took = record["duration"].as_f64().unwrap_or_default() * 1000.;
        format!(
            "{} {}{} {} in {took:.0} ms",
            word(&request["method"]),
            word(&request["host"]),
            word(&request["uri"]),
            record["status"],
        )
    } else {
        let error = word(&record["error"]);
        let gap = if error.is_empty() { "" } else { ": " };
        format!("{}{gap}{error}", word(&record["msg"]))
    };
    let level = match record["level"].as_str() {
        Some("error" | "fatal" | "panic") => "Error",
        Some("warn") => "Warning",
        _ => "Info",
    };
    Some(Line {
        at_ms: record["ts"]
            .as_f64()
            .map(|seconds| (seconds * 1000.) as u64),
        level: level.into(),
        text: without_secrets(&text),
    })
}

/// The newest lines the gateway or Caddy wrote. The world server's log has its own reader.
pub(crate) fn log_lines(service: Service, count: usize) -> Result<Vec<Line>> {
    let read = match service {
        Service::Caddy => caddy_line,
        Service::Gateway | Service::World => gateway_line,
    };
    let text = tail(&service.log(), 256 * 1024)?;
    let mut lines = folded(text.lines().filter_map(read));
    lines.drain(..lines.len().saturating_sub(count));
    Ok(lines)
}

/// The same answer to the same question, over and over, says nothing new.
fn folded(lines: impl Iterator<Item = Line>) -> Vec<Line> {
    let mut lines: Vec<_> = lines.collect();
    lines.dedup_by(|next, kept| next.text == kept.text);
    lines
}

#[test]
fn host_names_are_found_at_any_depth_and_once() {
    let config = serde_json::json!({"apps": {"routes": [
        {"match": [{"host": ["b.test", "a.test"]}]},
        {"handle": [{"routes": [{"match": [{"host": ["a.test"]}]}], "Host": ["no.test"]}]},
    ]}});
    let mut names = BTreeSet::new();
    host_names(&config, &mut names);
    assert_eq!(names.into_iter().collect::<Vec<_>>(), ["a.test", "b.test"]);
}

#[test]
fn each_client_gets_an_actor_unless_one_is_named() {
    let actors = |args: &[&str]| {
        Service::World
            .command(args)
            .get_envs()
            .find(|(name, _)| *name == "EVERFALL_PEER_ACTORS")
            .and_then(|(_, value)| value.map(|value| value.to_string_lossy().into_owned()))
    };
    if std::env::var_os("EVERFALL_PEER_ACTORS").is_none() {
        assert_eq!(actors(&[]).as_deref(), Some(PEER_ACTORS));
    }
    assert_eq!(actors(&["1a954abc4b3185bfbe37c3d8592618e0"]), None);
}

#[test]
fn a_running_program_is_found_by_its_path() {
    let own = std::process::id();
    let found = client::processes().is_ok_and(|all| all.iter().any(|(pid, _)| *pid == own));
    assert!(found);
    let exe = std::env::current_exe().and_then(|path| path.canonicalize());
    assert_eq!(client::image_of(own), exe.ok());
}

#[test]
fn a_restart_stops_in_reverse_and_starts_in_order() {
    use Service::{Caddy, Gateway, World};
    let all = [Caddy, World, Gateway];
    assert_eq!(steps(Change::Start, &all), (vec![], ALL.to_vec()));
    assert_eq!(steps(Change::Stop, &all), (all.to_vec(), vec![]));
    assert_eq!(steps(Change::Restart, &all), (all.to_vec(), ALL.to_vec()));
    assert_eq!(steps(Change::Restart, &[World]), (vec![World], vec![World]));
}

#[test]
fn services_do_not_stop_under_a_client() {
    let users = |names: &[&str]| names.iter().map(|&n| n.to_owned()).collect::<Vec<_>>();
    assert_eq!(refusal(&[]), None);
    assert_eq!(
        refusal(&users(&["Client A"])).as_deref(),
        Some("Client A is using the services: close it first")
    );
    assert_eq!(
        refusal(&users(&["Client A", "Client B", "Client D"])).as_deref(),
        Some("Client A, Client B and Client D are using the services: close them first")
    );
}

#[test]
fn a_change_that_cannot_be_made_says_why() {
    let service = |service, running| Status {
        service,
        running,
        pids: Vec::new(),
        answers: running,
        taken_by: None,
        up_seconds: None,
        usage: None,
    };
    let mut report = Report {
        services: vec![
            service(Service::Gateway, true),
            service(Service::World, false),
            service(Service::Caddy, true),
        ],
        users: Vec::new(),
    };
    let why = |change, chosen: &[Service], report: &Report| why_not(change, chosen, report);
    assert_eq!(why(Change::Start, &ALL, &report), None);
    assert_eq!(why(Change::Restart, &ALL, &report), None);
    let gateway = [Service::Gateway];
    assert_eq!(
        why(Change::Start, &gateway, &report).as_deref(),
        Some("Already running")
    );
    assert_eq!(
        why(Change::Stop, &[Service::World], &report).as_deref(),
        Some("Not running")
    );
    report.users = vec!["Client B".into()];
    assert_eq!(
        why(Change::Restart, &gateway, &report),
        refusal(&report.users)
    );
    // Starting what is missing never hurts a client.
    assert_eq!(why(Change::Start, &ALL, &report), None);

    // A restart also starts what was not running, so a taken port stops it before it begins.
    report.users.clear();
    report.services[1].taken_by = Some("other.exe (PID 7)".into());
    let taken = "other.exe (PID 7) has port 9000, which World server needs: end it first";
    for change in [Change::Start, Change::Restart] {
        assert_eq!(why(change, &ALL, &report).as_deref(), Some(taken));
    }
    assert_eq!(why(Change::Stop, &ALL, &report), None);
    assert_eq!(why(Change::Restart, &gateway, &report), None);
}

#[test]
fn only_the_service_itself_is_ended() {
    // Another program, such as this test, may have got the PID meanwhile.
    let own = std::process::id();
    assert!(end(Service::World, own).is_err_and(|e| e.to_string().contains("just ended")));
}

#[test]
fn services_are_named_and_an_actor_is_not_one() {
    assert_eq!(named(&["world"]), Some(vec![Service::World]));
    assert_eq!(named(&["1a954abc4b3185bfbe37c3d8592618e0"]), None);
    assert_eq!(named(&["world", "database"]), None);
}

#[test]
fn a_restart_can_read_what_a_program_was_started_with() {
    let found = arguments(std::process::id()).expect("own command line");
    assert_eq!(found, std::env::args().skip(1).collect::<Vec<_>>());
}

#[test]
fn a_line_written_again_and_again_is_shown_once() {
    let log = [
        "[gw] GET /ping 200",
        "[gw] GET /ping 200",
        "[gw] GET /x 404",
        "[gw] GET /ping 200",
    ];
    let shown = folded(log.into_iter().filter_map(gateway_line));
    let shown: Vec<_> = shown.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(shown, ["GET /ping 200", "GET /x 404", "GET /ping 200"]);
}

#[test]
fn logs_are_shown_without_secrets() {
    let shown = |line| gateway_line(line).expect("a line").text;
    assert_eq!(
        shown(r#"[gw] GET /ping "GET /ping HTTP/1.1" 200 -"#),
        "GET /ping 200"
    );
    assert_eq!(
        shown("[gw] GET /prod/login/jwt/omni?token=abc&x=1 -> login mock"),
        "GET /prod/login/jwt/omni?… -> login mock"
    );
    assert_eq!(
        shown("[gw] GET /sets/us-east-1:0a3b7422-70d3-439f-838b-90f1e1971e2a/versionless 6B"),
        "GET /sets/…/versionless 6B"
    );
    // The three parts of a signed token.
    let token =
        "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N";
    assert_eq!(shown(&format!("[gw] bearer {token}")), "bearer ….….…");

    let record = serde_json::json!({
        "level": "error", "ts": 1.5, "msg": "handled request", "duration": 0.0123, "status": 502,
        "request": {
            "method": "GET", "host": "a.test", "uri": "/x?key=1",
            "headers": {"X-Nw-Auth": ["do-not-show"]},
        },
    });
    let line = caddy_line(&record.to_string()).expect("a line");
    assert_eq!(line.text, "GET a.test/x?… 502 in 12 ms");
    assert_eq!((line.at_ms, line.level.as_str()), (Some(1500), "Error"));
}
