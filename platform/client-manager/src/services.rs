//! The local services a client needs: gateway, world server and Caddy.
//!
//! A service is recognised by the path of its executable, so one started by hand counts too.
use crate::{
    client::{self, Result, SLOTS},
    trust,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    net::{Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs},
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{HANDLE, HANDLE_FLAG_INHERIT, HANDLE_FLAGS, SetHandleInformation, WAIT_OBJECT_0},
    System::Threading::{
        CREATE_NO_WINDOW, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
        PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject,
    },
};

const WORLD_PORT: &str = "9000";
const START_LIMIT: Duration = Duration::from_secs(10);
/// One actor per client, or the server cannot show one player to another. These two entered the
/// world together (run-20261220-two-actors-b). With `ffeeddcc...1100` the client stayed black.
const PEER_ACTORS: &str = "00112233445566778899aabbccddeeff,0a1b2c3d4e5f60718293a4b5c6d7e8f9";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Service {
    Gateway,
    World,
    Caddy,
}
/// The order they start in. They stop in reverse.
pub(crate) const ALL: [Service; 3] = [Service::Gateway, Service::World, Service::Caddy];

impl Service {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Gateway => "gateway",
            Self::World => "world",
            Self::Caddy => "caddy",
        }
    }

    pub(crate) fn exe(self) -> PathBuf {
        client::repo().join(match self {
            Self::Gateway => "server/target/release/everfall-gateway.exe",
            Self::World => "server/target/debug/everfall-worldd.exe",
            Self::Caddy => "deploy/bin/caddy.exe",
        })
    }

    /// The TCP port that answers once it is ready. The world server speaks only UDP.
    fn tcp_port(self) -> Option<u16> {
        match self {
            Self::Gateway => Some(8080),
            Self::World => None,
            Self::Caddy => Some(443),
        }
    }

    fn pids(self) -> Result<Vec<u32>> {
        let Ok(exe) = self.exe().canonicalize() else {
            return Ok(Vec::new());
        };
        let name = exe.file_name().unwrap_or_default().to_string_lossy();
        Ok(client::processes()?
            .into_iter()
            .filter(|(_, running)| running.eq_ignore_ascii_case(&name))
            .map(|(pid, _)| pid)
            .filter(|pid| client::image_of(*pid).is_some_and(|path| path == exe))
            .collect())
    }

    fn command(self, world_args: &[&str]) -> Command {
        let repo = client::repo();
        let mut command = Command::new(self.exe());
        command.current_dir(&repo);
        match self {
            Self::Gateway => {
                command.args(["--port", "8080"]);
            }
            Self::World => {
                command.arg(WORLD_PORT).args(world_args);
                // `efm status` reads each client's position from these lines.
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
        let logs = client::repo().join(".azoth/logs");
        fs::create_dir_all(&logs)?;
        let path = logs.join(format!("{}.log", self.name()));
        if path.exists() {
            fs::rename(&path, logs.join(format!("{}.previous.log", self.name())))?;
        }
        let log = fs::File::create(&path)?;
        let mut child = self
            .command(world_args)
            .stdin(Stdio::null())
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
        loop {
            thread::sleep(Duration::from_millis(250));
            if let Some(status) = child.try_wait()? {
                let name = self.name();
                return Err(format!("{name} ended at once ({status}): {}", path.display()).into());
            }
            let ready = match self.tcp_port() {
                Some(port) => answers(port),
                None => fs::read_to_string(&path)?.contains("listening on"),
            };
            if ready {
                return Ok(child.id());
            }
            if started.elapsed() > START_LIMIT {
                let name = self.name();
                return Err(format!("{name} does not answer: {}", path.display()).into());
            }
        }
    }
}

fn answers(port: u16) -> bool {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    TcpStream::connect_timeout(&address, Duration::from_millis(300)).is_ok()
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

/// One line per service, one for the game's host names and one for Caddy's certificate.
pub(crate) fn status() -> Result<Vec<Value>> {
    let mut lines = Vec::new();
    for service in ALL {
        let pids = service.pids()?;
        let mut line = json!({
            "service": service.name(), "running": !pids.is_empty(), "pids": pids,
        });
        if let Some(port) = service.tcp_port() {
            line["answers"] = json!(answers(port));
        }
        lines.push(line);
    }
    let config = fs::read(client::repo().join("deploy/Caddyfile.json"))?;
    let mut names = BTreeSet::new();
    host_names(&serde_json::from_slice(&config)?, &mut names);
    let elsewhere: Vec<_> = names.iter().filter(|name| !is_local(name)).collect();
    lines.push(json!({
        "service": "names", "local": names.len() - elsewhere.len(), "elsewhere": elsewhere,
    }));
    lines.push(trust::status());
    Ok(lines)
}

/// Starts what is missing. `world_args` are the actor GUID and objective ids of the world server.
/// Without them, each of two clients gets its own actor.
pub(crate) fn start(world_args: &[&str]) -> Result<Vec<Value>> {
    if !world_args.is_empty() && !Service::World.pids()?.is_empty() {
        return Err("The world server is already running: stop it to change its arguments".into());
    }
    keep_own_output()?;
    let mut lines = Vec::new();
    for service in ALL {
        let name = service.name();
        lines.push(match service.pids()?.first() {
            Some(pid) => json!({"service": name, "pid": pid, "result": "already running"}),
            None => {
                json!({"service": name, "pid": service.start(world_args)?, "result": "started"})
            }
        });
    }
    Ok(lines)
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

pub(crate) fn stop() -> Result<Vec<Value>> {
    if let Some(slot) = SLOTS.into_iter().find(|slot| client::pid(*slot).is_ok()) {
        return Err(format!("Client {slot} is using the services: close it first").into());
    }
    let mut lines = Vec::new();
    for service in ALL.into_iter().rev() {
        for pid in service.pids()? {
            end(service, pid)?;
            lines.push(json!({"service": service.name(), "pid": pid, "result": "stopped"}));
        }
    }
    Ok(lines)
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

#[test]
fn host_names_are_found_at_any_depth_and_once() {
    let config = json!({"apps": {"routes": [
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
