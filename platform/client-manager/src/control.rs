//! Who holds each client, and the shared activity log the UI and the agents both read.
//!
//! A person always wins: entering a client blocks every agent until the person leaves.
//! Agents hold a client with a lease that expires, so a crashed agent never keeps it.
use crate::client::{Result, Slot, sessions};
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
pub enum Owner {
    /// Agents may use it, one at a time.
    Ai,
    /// A person is inside, or kept it.
    Human,
    /// A person launched it for themselves; agents never get it.
    Manual,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lease {
    pub agent: String,
    /// The command running right now, if any.
    pub doing: Option<String>,
    pub since_ms: u64,
    pub until_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Holder {
    Free,
    Agent(Lease),
    Human,
    Manual,
}

pub fn now_ms() -> u64 {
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

pub fn owner(slot: Slot) -> Owner {
    match fs::read_to_string(owner_path(slot)) {
        Ok(text) => parse(&text),
        Err(e) if e.kind() == ErrorKind::NotFound => Owner::Ai,
        Err(_) => Owner::Human,
    }
}

pub fn set(slot: Slot, owner: Owner) -> Result<()> {
    let (text, event) = match owner {
        Owner::Ai => ("ai", "Free for agents"),
        Owner::Human => ("human", "Human took control. Agents are blocked"),
        Owner::Manual => ("manual", "Human-only client. Agents are blocked"),
    };
    fs::write(owner_path(slot), text)?;
    log(slot, event)
}

fn lease(slot: Slot) -> Option<Lease> {
    let lease: Lease = serde_json::from_slice(&fs::read(lease_path(slot)).ok()?).ok()?;
    (lease.until_ms > now_ms()).then_some(lease)
}

pub fn holder(slot: Slot) -> Holder {
    match owner(slot) {
        Owner::Human => Holder::Human,
        Owner::Manual => Holder::Manual,
        Owner::Ai => lease(slot).map_or(Holder::Free, Holder::Agent),
    }
}

/// The name an agent shows to others: `EFM_AGENT`, or a short form of its session.
pub fn agent() -> String {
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

pub fn require_ai(slot: Slot) -> Result<()> {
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
pub fn acquire(slot: Slot, doing: Option<&str>, seconds: u64) -> Result<()> {
    let _lock = lock()?;
    require_ai(slot)?;
    let (me, now) = (agent(), now_ms());
    let current = lease(slot);
    if let Some(other) = current.as_ref().filter(|l| l.agent != me) {
        let left = (other.until_ms - now).div_ceil(1000);
        return Err(format!(
            "busy: client {slot} is held by {} for up to {left} s more. Use another client or wait",
            other.agent
        )
        .into());
    }
    if current.is_none() {
        log(slot, &format!("{me} is using the client"))?;
    }
    let mine = Lease {
        since_ms: current.map_or(now, |l| l.since_ms),
        until_ms: now + seconds.max(IDLE_SECONDS) * 1000,
        doing: doing.map(Into::into),
        agent: me,
    };
    fs::write(lease_path(slot), serde_json::to_vec(&mine)?)?;
    Ok(())
}

pub fn unlock(slot: Slot) -> Result<()> {
    let _lock = lock()?;
    match lease(slot) {
        Some(other) if other.agent != agent() => {
            Err(format!("busy: client {slot} is held by {}", other.agent).into())
        }
        None => Ok(()),
        Some(mine) => {
            fs::remove_file(lease_path(slot))?;
            log(slot, &format!("{} left the client", mine.agent))
        }
    }
}

/// Serializes changes to shared state between the UI and every `efm` process.
pub fn lock() -> Result<fs::File> {
    fs::create_dir_all(sessions())?;
    let file = fs::File::create(sessions().join("control.lock"))?;
    file.lock()?;
    Ok(file)
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Event {
    pub at_ms: u64,
    pub client: Slot,
    pub event: String,
}

pub fn log(slot: Slot, event: &str) -> Result<()> {
    log_at(slot, now_ms(), event)
}

/// For things that were noticed after they happened.
pub fn log_at(slot: Slot, at_ms: u64, event: &str) -> Result<()> {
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
pub fn tail(path: &std::path::Path, bytes: u64) -> std::io::Result<String> {
    let mut file = fs::File::open(path)?;
    let size = file.metadata()?.len();
    file.seek(SeekFrom::Start(size.saturating_sub(bytes)))?;
    let mut data = Vec::new();
    file.take(bytes).read_to_end(&mut data)?;
    Ok(String::from_utf8_lossy(&data).into_owned())
}

/// The newest events, oldest first. Reads only the end of the file.
pub fn recent(count: usize) -> Result<Vec<Event>> {
    let text = match tail(&sessions().join("events.jsonl"), 256 * 1024) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        text => text?,
    };
    let mut events: Vec<Event> = text
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    events.sort_by_key(|e| e.at_ms);
    events.drain(..events.len().saturating_sub(count));
    Ok(events)
}

#[test]
fn unreadable_control_state_blocks_the_agents() {
    assert_eq!(parse("ai"), Owner::Ai);
    assert_eq!(parse("manual"), Owner::Manual);
    assert_eq!(parse(""), Owner::Human);
    assert_eq!(parse("a"), Owner::Human);
}
