//! Who holds each client, and the shared activity log the UI and the agents both read.
//!
//! A person always wins: entering a client blocks every agent until the person leaves.
//! Agents hold a client with a lease that expires, so a crashed agent never keeps it.
use crate::client::{Result, Slot, running_since, sessions};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{ErrorKind, Read, Seek, SeekFrom, Write},
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

/// How long a client stays reserved after the agent's last command.
const IDLE_SECONDS: u64 = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Owner {
    /// Agents may use it, one at a time.
    Ai,
    /// A person is inside, or kept it.
    Human,
    /// A person launched it for themselves; agents never get it.
    Manual,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Lease {
    pub agent: String,
    /// The command running right now, if any.
    pub doing: Option<String>,
    pub since_ms: u64,
    pub until_ms: u64,
    /// A program attached to the client, which keeps the lease for as long as it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub probe: Option<Probe>,
}

/// One exact process. The creation time is part of it because Windows reuses PIDs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Probe {
    pub pid: u32,
    pub created: u64,
    /// The script's file name.
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub(crate) enum Holder {
    Free,
    Agent(Lease),
    Human,
    Manual,
}

pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |t| t.as_millis() as u64)
}

fn owner_path(slot: Slot) -> PathBuf {
    sessions().join(format!("control-{}", slot.file()))
}
fn lease_path(slot: Slot) -> PathBuf {
    sessions().join(format!("lease-{}.json", slot.file()))
}

fn parse(text: &str) -> Owner {
    match text {
        "ai" => Owner::Ai,
        "manual" => Owner::Manual,
        // Unknown or half-written: keep the agents out.
        _ => Owner::Human,
    }
}

pub(crate) fn owner(slot: Slot) -> Owner {
    match fs::read_to_string(owner_path(slot)) {
        Ok(text) => parse(&text),
        Err(e) if e.kind() == ErrorKind::NotFound => Owner::Ai,
        Err(_) => Owner::Human,
    }
}

pub(crate) fn set(slot: Slot, owner: Owner) -> Result<()> {
    let (text, event) = match owner {
        Owner::Ai => ("ai", "Free for agents"),
        Owner::Human => ("human", "Human took control. Agents are blocked"),
        Owner::Manual => ("manual", "Human-only client. Agents are blocked"),
    };
    fs::write(owner_path(slot), text)?;
    log(slot, event)
}

/// The lease as it stands at `now`: alive until `until_ms`, or while its probe runs, so nothing
/// has to renew it and it holds even if `efm` died. A probe that ended is dropped.
fn live(mut lease: Lease, now: u64, created: impl Fn(u32) -> Option<u64>) -> Option<Lease> {
    lease.probe = lease.probe.filter(|p| created(p.pid) == Some(p.created));
    (lease.until_ms > now || lease.probe.is_some()).then_some(lease)
}

fn stored(slot: Slot) -> Option<Lease> {
    serde_json::from_slice(&fs::read(lease_path(slot)).ok()?).ok()
}

/// Replaces the file in one step: a half-written lease would read as a free client.
fn save(slot: Slot, lease: &Lease) -> Result<()> {
    let next = lease_path(slot).with_extension("next");
    fs::write(&next, serde_json::to_vec(lease)?)?;
    fs::rename(next, lease_path(slot))?;
    Ok(())
}

fn lease(slot: Slot) -> Option<Lease> {
    live(stored(slot)?, now_ms(), running_since)
}

/// The probe attached to the client now, also while a person holds it.
pub(crate) fn probe(slot: Slot) -> Option<Probe> {
    lease(slot)?.probe
}

fn busy(slot: Slot, other: &Lease, now: u64) -> String {
    let until = match &other.probe {
        Some(p) => format!("while their probe {} (PID {}) is attached", p.label, p.pid),
        None => format!(
            "for up to {} s more",
            other.until_ms.saturating_sub(now).div_ceil(1000)
        ),
    };
    format!(
        "busy: client {slot} is held by {} {until}. Use another client or wait",
        other.agent
    )
}

pub(crate) fn probe_running(slot: Slot, probe: &Probe) -> String {
    format!(
        "probe_running: {} (PID {}) is attached to client {slot}. Wait for it to end",
        probe.label, probe.pid
    )
}

/// Records `probe` on the caller's lease. Refused without the lease or with a probe running.
pub(crate) fn attach(slot: Slot, probe: Probe) -> Result<()> {
    let _lock = lock()?;
    require_ai(slot)?;
    let me = agent();
    let mut mine = lease(slot)
        .filter(|l| l.agent == me)
        .ok_or_else(|| format!("busy: the reservation of client {slot} was lost"))?;
    if let Some(running) = &mine.probe {
        return Err(probe_running(slot, running).into());
    }
    mine.probe = Some(probe);
    save(slot, &mine)
}

/// The probe ended: what is left is the usual reservation after a command.
pub(crate) fn detach(slot: Slot, probe: &Probe) -> Result<()> {
    let _lock = lock()?;
    match stored(slot) {
        Some(mut mine) if mine.probe.as_ref() == Some(probe) => {
            mine.probe = None;
            mine.doing = None;
            mine.until_ms = now_ms() + IDLE_SECONDS * 1000;
            save(slot, &mine)
        }
        // Somebody else's by now.
        _ => Ok(()),
    }
}

pub(crate) fn holder(slot: Slot) -> Holder {
    match owner(slot) {
        Owner::Human => Holder::Human,
        Owner::Manual => Holder::Manual,
        Owner::Ai => lease(slot).map_or(Holder::Free, Holder::Agent),
    }
}

/// The name an agent shows to others: `EFM_AGENT`, or a short form of its session.
pub(crate) fn agent() -> String {
    if let Ok(name) = std::env::var("EFM_AGENT")
        && !name.trim().is_empty()
    {
        return name.trim().chars().take(24).collect();
    }
    let session = std::env::var("OPENCODE_SESSION_ID").unwrap_or_default();
    let tail: String = session
        .chars()
        .skip(session.chars().count().saturating_sub(5))
        .collect();
    if tail.is_empty() {
        "agent".into()
    } else {
        format!("agent {tail}")
    }
}

pub(crate) fn require_ai(slot: Slot) -> Result<()> {
    match owner(slot) {
        Owner::Ai => Ok(()),
        Owner::Human => Err(format!(
            "human_control: a person is using client {slot}. Retry when `efm status` shows it free"
        )
        .into()),
        Owner::Manual => Err(format!(
            "human_control: client {slot} belongs to a person. Use another client"
        )
        .into()),
    }
}

/// Every agent command starts here: reserves the client for `seconds` or says who has it.
pub(crate) fn acquire(slot: Slot, doing: Option<&str>, seconds: u64) -> Result<()> {
    let _lock = lock()?;
    require_ai(slot)?;
    let (me, now) = (agent(), now_ms());
    let current = lease(slot);
    if let Some(other) = current.as_ref().filter(|l| l.agent != me) {
        return Err(busy(slot, other, now).into());
    }
    if current.is_none() {
        log(slot, &format!("{me} is using the client"))?;
    }
    let mine = Lease {
        since_ms: current.as_ref().map_or(now, |l| l.since_ms),
        until_ms: now + seconds.max(IDLE_SECONDS) * 1000,
        doing: doing.map(Into::into),
        agent: me,
        probe: current.and_then(|l| l.probe),
    };
    save(slot, &mine)
}

pub(crate) fn unlock(slot: Slot) -> Result<()> {
    let _lock = lock()?;
    match lease(slot) {
        Some(other) if other.agent != agent() => Err(busy(slot, &other, now_ms()).into()),
        Some(Lease {
            probe: Some(probe), ..
        }) => Err(probe_running(slot, &probe).into()),
        None => Ok(()),
        Some(mine) => {
            fs::remove_file(lease_path(slot))?;
            log(slot, &format!("{} left the client", mine.agent))
        }
    }
}

/// Serializes changes to shared state between the UI and every `efm` process.
pub(crate) fn lock() -> Result<fs::File> {
    fs::create_dir_all(sessions())?;
    let file = fs::File::create(sessions().join("control.lock"))?;
    file.lock()?;
    Ok(file)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[expect(
    clippy::struct_field_names,
    reason = "`event` is the key in events.jsonl"
)]
pub(crate) struct Event {
    pub at_ms: u64,
    pub client: Slot,
    pub event: String,
}

pub(crate) fn log(slot: Slot, event: &str) -> Result<()> {
    log_at(slot, now_ms(), event)
}

/// For things that were noticed after they happened.
pub(crate) fn log_at(slot: Slot, at_ms: u64, event: &str) -> Result<()> {
    let mut line = serde_json::to_vec(&Event {
        at_ms,
        client: slot,
        event: event.into(),
    })?;
    line.push(b'\n');
    fs::create_dir_all(sessions())?;
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(sessions().join("events.jsonl"))?
        .write_all(&line)?;
    Ok(())
}

/// The last `bytes` of a file as text. The first line may be cut.
pub(crate) fn tail(path: &std::path::Path, bytes: u64) -> std::io::Result<String> {
    let mut file = fs::File::open(path)?;
    let size = file.metadata()?.len();
    file.seek(SeekFrom::Start(size.saturating_sub(bytes)))?;
    let mut data = Vec::new();
    file.take(bytes).read_to_end(&mut data)?;
    Ok(String::from_utf8_lossy(&data).into_owned())
}

/// The events in the last `bytes` of the log, oldest first.
fn events(bytes: u64) -> Result<Vec<Event>> {
    let text = match tail(&sessions().join("events.jsonl"), bytes) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        text => text?,
    };
    let mut events: Vec<Event> = text
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    events.sort_by_key(|e| e.at_ms);
    Ok(events)
}

/// The newest events, oldest first. Reads only the end of the file.
pub(crate) fn recent(count: usize) -> Result<Vec<Event>> {
    let mut events = events(256 * 1024)?;
    events.drain(..events.len().saturating_sub(count));
    Ok(events)
}

/// Every event since the first launch, oldest first.
pub(crate) fn history() -> Result<Vec<Event>> {
    events(u64::MAX)
}

#[test]
fn unreadable_control_state_blocks_the_agents() {
    assert_eq!(parse("ai"), Owner::Ai);
    assert_eq!(parse("manual"), Owner::Manual);
    assert_eq!(parse(""), Owner::Human);
    assert_eq!(parse("a"), Owner::Human);
}

#[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
#[test]
fn a_lease_lives_by_time_or_by_its_exact_probe_process() -> Result<()> {
    // A file written before probes existed.
    let old: Lease =
        serde_json::from_str(r#"{"agent":"ana","doing":null,"since_ms":1,"until_ms":100}"#)?;
    assert_eq!(old.probe, None);
    assert!(live(old.clone(), 99, |_| None).is_some());
    assert!(live(old.clone(), 100, |_| Some(7)).is_none());

    let mut probing = old;
    probing.probe = Some(Probe {
        pid: 42,
        created: 7,
        label: "watch.py".into(),
    });
    let back: Lease = serde_json::from_slice(&serde_json::to_vec(&probing)?)?;
    assert_eq!(back, probing);
    let running = |pid| (pid == 42).then_some(7);
    assert_eq!(live(probing.clone(), 5000, running), Some(probing.clone()));
    // The process ended: only the time is left.
    assert!(live(probing.clone(), 5000, |_| None).is_none());
    assert_eq!(
        live(probing.clone(), 99, |_| None).and_then(|l| l.probe),
        None
    );
    // Another process got the same PID.
    assert!(live(probing, 5000, |_| Some(8)).is_none());
    Ok(())
}
