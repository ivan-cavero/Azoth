//! Live watcher state, ingest event processing, status/status files and source isolation.
//!
//! Every source tick is guarded independently: one failing source is logged in
//! `capture-runner.log` and counted in `tick_errors`, while the others keep running.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::classify::{Event, classify_log_line, highlight, split_timestamp};
use crate::error::{Error, Result};
use crate::json::{
    PyJson, append_jsonl, append_line, object, read_text_lossy, split_lines_py, write_json,
    write_text_py,
};
use crate::paths::Paths;
use crate::patterns::naive_url_host;
use crate::proc::{self, ProcessRow};
use crate::redact::redact;
use crate::timefmt::{local_stamp, utc_now};

/// Session folders initialized by start (with static/) or ingest (without).
#[derive(Debug, Clone, Copy)]
pub(crate) enum SessionKind {
    Live,
    Ingest,
}

/// Which snapshot of the files source is running.
#[derive(Debug, Clone, Copy)]
pub(crate) enum FileSnap {
    Normal,
    Final,
}

/// Which metrics write is running.
#[derive(Debug, Clone, Copy)]
pub(crate) enum MetricsStage {
    Live,
    Final,
}

/// Why the watcher loop ended.
#[derive(Debug, Clone, Copy)]
pub(crate) enum StopReason {
    StopFile,
    Interrupt,
    Timeout,
    GameClosed,
}

/// Create the session subfolders.
///
/// # Errors
/// Returns an I/O error when a folder cannot be created.
pub(crate) fn ensure_dirs(session: &Path, kind: SessionKind) -> Result<()> {
    let mut names = vec!["logs", "network", "process", "files", "extracted"];
    if matches!(kind, SessionKind::Live) {
        names.push("static");
    }
    for name in names {
        fs::create_dir_all(session.join(name))?;
    }
    Ok(())
}

/// Print and append one timestamped line to logs/capture-runner.log.
pub(crate) fn log_line(session: &Path, message: &str) {
    let line = format!("{} {message}", utc_now());
    println!("{line}");
    let _ = std::io::stdout().flush();
    let _ = append_line(&session.join("logs").join("capture-runner.log"), &line);
}

/// Ordered counts preserving first-seen order (Python dict/Counter order).
#[derive(Debug, Default, Clone)]
pub(crate) struct OrderedCounts {
    entries: Vec<(String, u64)>,
}

impl OrderedCounts {
    /// Add one occurrence, keeping insertion order.
    pub(crate) fn add(&mut self, key: &str) {
        if let Some((_, count)) = self.entries.iter_mut().find(|(k, _)| k == key) {
            *count += 1;
        } else {
            self.entries.push((key.to_string(), 1));
        }
    }

    fn to_json(&self) -> PyJson {
        let pairs = self
            .entries
            .iter()
            .map(|(k, v)| (k.clone(), PyJson::from(*v)))
            .collect();
        PyJson::Object(pairs)
    }

    /// Entries in insertion order.
    #[must_use]
    pub(crate) fn entries(&self) -> &[(String, u64)] {
        &self.entries
    }
}

/// One history row of extracted/identities.json.
#[derive(Debug, Clone)]
struct HistoryEntry {
    ts: String,
    player: Option<String>,
    character: Option<String>,
    rep: Option<String>,
}

impl HistoryEntry {
    fn to_json(&self) -> PyJson {
        object! {
            "ts" => self.ts.as_str(),
            "player" => self.player.clone(),
            "character" => self.character.clone(),
            "rep" => self.rep.clone(),
        }
    }
}

#[derive(Debug, Clone, Default)]
struct Identities {
    history: Vec<HistoryEntry>,
    fields: Vec<(String, PyJson)>,
}

impl Identities {
    fn new() -> Self {
        Self {
            history: Vec::new(),
            fields: Vec::new(),
        }
    }

    fn set(&mut self, key: &str, value: PyJson) {
        if let Some((_, existing)) = self.fields.iter_mut().find(|(k, _)| k == key) {
            *existing = value;
        } else {
            self.fields.push((key.to_string(), value));
        }
    }

    fn string_value(&self, key: &str) -> Option<String> {
        self.fields.iter().find_map(|(k, v)| match (k == key, v) {
            (true, PyJson::Str(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        })
    }

    fn display(&self, key: &str, default: &str) -> String {
        self.fields
            .iter()
            .find_map(|(k, v)| {
                if k != key {
                    return None;
                }
                Some(py_json_display(v))
            })
            .unwrap_or_else(|| default.to_string())
    }

    fn to_json(&self) -> PyJson {
        let mut pairs = Vec::with_capacity(self.fields.len() + 1);
        pairs.push((
            "history".to_string(),
            PyJson::Array(self.history.iter().map(HistoryEntry::to_json).collect()),
        ));
        for (key, value) in &self.fields {
            pairs.push((key.clone(), value.clone()));
        }
        PyJson::Object(pairs)
    }
}

fn py_json_display(value: &PyJson) -> String {
    match value {
        PyJson::Null => "None".to_string(),
        PyJson::Bool(true) => "True".to_string(),
        PyJson::Bool(false) => "False".to_string(),
        PyJson::Int(v) => v.to_string(),
        PyJson::UInt(v) => v.to_string(),
        PyJson::Float(v) => {
            let mut s = format!("{v}");
            if !s.contains(['.', 'e', 'E', 'n', 'N']) {
                s.push_str(".0");
            }
            s
        }
        PyJson::Str(s) => s.clone(),
        PyJson::Array(_) | PyJson::Object(_) => String::new(),
    }
}

#[derive(Debug, Clone)]
struct StateEvent {
    ts: String,
    from: String,
    to: String,
}

impl StateEvent {
    fn to_json(&self) -> PyJson {
        object! {
            "ts" => self.ts.as_str(),
            "from" => self.from.as_str(),
            "to" => self.to.as_str(),
        }
    }
}

#[derive(Debug, Clone)]
struct SeenProcess {
    name: String,
    role: &'static str,
    pid: u32,
    ppid: u32,
    threads: u32,
    image: Option<String>,
    ts: String,
    event: &'static str,
}

impl SeenProcess {
    fn from_row(row: &ProcessRow, image: Option<String>, ts: String) -> Self {
        Self {
            name: row.name.clone(),
            role: row.role,
            pid: row.pid,
            ppid: row.ppid,
            threads: row.threads,
            image,
            ts,
            event: "start",
        }
    }

    fn to_json(&self) -> PyJson {
        object! {
            "name" => self.name.as_str(),
            "role" => self.role,
            "pid" => self.pid,
            "ppid" => self.ppid,
            "threads" => self.threads,
            "image" => self.image.clone(),
            "ts" => self.ts.as_str(),
            "event" => self.event,
        }
    }
}

#[derive(Debug)]
struct LogTail {
    file: File,
    offset: u64,
    pending: Vec<u8>,
}

/// Watcher state shared by live capture and log ingest.
#[derive(Debug)]
pub(crate) struct Watcher {
    pub session: PathBuf,
    pub paths: Paths,
    stop_file: PathBuf,
    seen: Vec<SeenProcess>,
    seen_index: HashMap<u32, usize>,
    conn_keys: Vec<String>,
    conn_set: HashSet<String>,
    log: Option<LogTail>,
    ever_client: bool,
    reached_ingame: bool,
    identities: Identities,
    states: Vec<StateEvent>,
    urls: BTreeSet<String>,
    hosts: BTreeSet<String>,
    rep_endpoints: BTreeSet<String>,
    kinds: OrderedCounts,
    last_dns: Option<Instant>,
    last_status: Option<Instant>,
    last_file_snap: Option<Instant>,
    t0: Instant,
    started_utc: String,
    log_lines: u64,
    events: u64,
    process_starts: u64,
    conn_opens: u64,
    tick_errors: u64,
    dns_snapshots: u64,
}

impl Watcher {
    /// Empty watcher for a session folder.
    #[must_use]
    pub(crate) fn new(session: PathBuf, paths: Paths) -> Self {
        Self {
            stop_file: session.join("STOP"),
            session,
            paths,
            seen: Vec::new(),
            seen_index: HashMap::new(),
            conn_keys: Vec::new(),
            conn_set: HashSet::new(),
            log: None,
            ever_client: false,
            reached_ingame: false,
            identities: Identities::new(),
            states: Vec::new(),
            urls: BTreeSet::new(),
            hosts: BTreeSet::new(),
            rep_endpoints: BTreeSet::new(),
            kinds: OrderedCounts::default(),
            last_dns: None,
            last_status: None,
            last_file_snap: None,
            t0: Instant::now(),
            started_utc: utc_now(),
            log_lines: 0,
            events: 0,
            process_starts: 0,
            conn_opens: 0,
            tick_errors: 0,
            dns_snapshots: 0,
        }
    }

    fn has_live_client(&self) -> bool {
        self.seen
            .iter()
            .any(|p| p.role == "client" && p.event != "stop")
    }

    fn tick_processes(&mut self) -> Result<()> {
        let rows = proc::list_processes();
        let current: HashSet<u32> = rows.iter().map(|p| p.pid).collect();
        for row in &rows {
            // Windows reuses PIDs, so one that stopped may come back as a new process.
            let known = self.seen_index.get(&row.pid);
            if known.is_some_and(|&index| self.seen[index].event != "stop") {
                continue;
            }
            let image = proc::query_image_path(row.pid);
            let rec = SeenProcess::from_row(row, image, utc_now());
            let json = rec.to_json();
            let suffix = rec
                .image
                .as_ref()
                .map_or_else(String::new, |i| format!(" {i}"));
            append_jsonl(&self.session.join("process").join("processes.jsonl"), &json)?;
            self.process_starts += 1;
            log_line(
                &self.session,
                &format!("proc+ {} pid={} {}{}", rec.role, rec.pid, rec.name, suffix),
            );
            self.seen_index.insert(row.pid, self.seen.len());
            self.seen.push(rec);
        }
        for idx in 0..self.seen.len() {
            let pid = self.seen[idx].pid;
            if self.seen[idx].event == "stop" || current.contains(&pid) {
                continue;
            }
            self.seen[idx].ts = utc_now();
            self.seen[idx].event = "stop";
            let role = self.seen[idx].role;
            let json = self.seen[idx].to_json();
            append_jsonl(&self.session.join("process").join("processes.jsonl"), &json)?;
            log_line(&self.session, &format!("proc- {role} pid={pid}"));
        }
        Ok(())
    }

    fn open_log(&mut self, path: &Path) -> Result<()> {
        let file = File::open(path)?;
        self.log = Some(LogTail {
            file,
            offset: 0,
            pending: Vec::new(),
        });
        Ok(())
    }

    fn tick_log(&mut self) -> Result<()> {
        let path = self.paths.game_log.clone();
        if !path.exists() {
            return Ok(());
        }
        let size = fs::metadata(&path)?.len();
        if self.log.is_none() {
            self.open_log(&path)?;
            if !self.has_live_client() {
                if let Some(tail) = self.log.as_mut() {
                    let end = tail.file.seek(SeekFrom::End(0))?;
                    tail.offset = end;
                    tail.pending.clear();
                }
                return Ok(());
            }
        }
        if size < self.log.as_ref().map_or(0, |t| t.offset) {
            log_line(&self.session, "Game.log truncated - new client session");
            self.open_log(&path)?;
        }
        let mut lines = Vec::new();
        if let Some(tail) = self.log.as_mut() {
            tail.file.seek(SeekFrom::Start(tail.offset))?;
            let mut buf = Vec::new();
            let read = tail.file.read_to_end(&mut buf)?;
            tail.offset += read as u64;
            tail.pending.extend_from_slice(&buf);
            while let Some(pos) = tail.pending.iter().position(|b| *b == b'\n') {
                let mut line: Vec<u8> = tail.pending.drain(..=pos).collect();
                line.pop();
                if line.last() == Some(&b'\r') {
                    line.pop();
                }
                lines.push(String::from_utf8_lossy(&line).into_owned());
            }
        }
        for line in lines {
            self.on_log_line(&line)?;
        }
        Ok(())
    }

    fn flush_pending_log(&mut self) {
        let Some(tail) = self.log.as_mut() else {
            return;
        };
        if tail.pending.is_empty() {
            return;
        }
        let mut line = std::mem::take(&mut tail.pending);
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        let text = String::from_utf8_lossy(&line).into_owned();
        if let Err(err) = self.on_log_line(&text) {
            self.tick_errors += 1;
            log_line(&self.session, &format!("source log failed: {err}"));
        }
    }

    /// Process one Game.log line, exactly like `nw_capture.py` `_on_log_line`.
    ///
    /// # Errors
    /// Returns write errors from the session files.
    pub(crate) fn on_log_line(&mut self, line: &str) -> Result<()> {
        self.log_lines += 1;
        let session = self.session.clone();
        append_line(&session.join("logs").join("Game.log.raw"), line)?;
        append_line(
            &session.join("logs").join("Game.log.redacted"),
            &redact(line),
        )?;
        let (ts, rest) = split_timestamp(line);
        let Some(ev) = classify_log_line(rest) else {
            return Ok(());
        };
        let utc = utc_now();
        let json = ev.to_json(&ts, &utc);
        self.kinds.add(ev.kind);
        self.events += 1;
        append_jsonl(&session.join("logs").join("events.jsonl"), &json)?;
        self.apply_event(&ev, &ts)?;
        if let Some(tag) = highlight(ev.kind) {
            let mut brief = redact(rest);
            if brief.chars().count() > 180 {
                brief = brief.chars().take(177).collect::<String>() + "...";
            }
            log_line(&session, &format!("{tag:<8} {brief}"));
        }
        if matches!(
            ev.kind,
            "player" | "persona" | "character" | "world_id" | "world_name" | "rep"
        ) {
            write_json(
                &session.join("extracted").join("identities.json"),
                &self.identities.to_json(),
            )?;
        }
        Ok(())
    }

    fn apply_event(&mut self, ev: &Event, ts: &str) -> Result<()> {
        let session = self.session.clone();
        for url in ev.urls() {
            let host = naive_url_host(&url);
            if !host.is_empty() {
                self.hosts.insert(host);
            }
            self.urls.insert(url);
        }
        if ev.kind == "channel_uri"
            && let Some(url) = ev.non_empty_str("url")
        {
            self.urls.insert(url.to_string());
        }
        if ev.kind == "state" {
            let from = ev.non_empty_str("from").unwrap_or("").to_string();
            let to = ev.non_empty_str("to").unwrap_or("").to_string();
            let state = StateEvent {
                ts: ts.to_string(),
                from,
                to,
            };
            let json = state.to_json();
            self.states.push(state);
            append_jsonl(
                &session.join("extracted").join("state_machine.jsonl"),
                &json,
            )?;
        }
        if matches!(
            ev.kind,
            "player" | "persona" | "character" | "world_id" | "world_name"
        ) {
            let value = ev.non_empty_str("name").or_else(|| ev.non_empty_str("id"));
            self.identities
                .set(ev.kind, value.map_or(PyJson::Null, PyJson::from));
            self.record_identity_entry(ts);
        }
        if ev.kind == "rep"
            && let Some(endpoint) = ev.non_empty_str("endpoint")
        {
            self.rep_endpoints.insert(endpoint.to_string());
            self.identities.set("rep", PyJson::from(endpoint));
            self.record_identity_entry(ts);
        }
        if ev.kind == "ingame" || (ev.kind == "state" && ev.non_empty_str("to") == Some("InGame")) {
            self.reached_ingame = true;
        }
        Ok(())
    }

    fn record_identity_entry(&mut self, ts: &str) {
        let entry = HistoryEntry {
            ts: ts.to_string(),
            player: self.identities.string_value("player"),
            character: self.identities.string_value("character"),
            rep: self.identities.string_value("rep"),
        };
        if let Some(last) = self.identities.history.last_mut()
            && last.player == entry.player
            && last.character == entry.character
        {
            if entry.rep.is_some() {
                last.rep = entry.rep;
            }
            last.ts = entry.ts;
            return;
        }
        if entry.player.is_some() || entry.character.is_some() {
            self.identities.history.push(entry);
        }
    }

    fn tick_connections(&mut self) -> Result<()> {
        let live: HashSet<u32> = self
            .seen
            .iter()
            .filter(|p| {
                p.event != "stop" && matches!(p.role, "client" | "launcher" | "eac-eos" | "eac")
            })
            .map(|p| p.pid)
            .collect();
        let rows = proc::netstat_rows(&live);
        let mut now_keys = Vec::new();
        let mut now_set = HashSet::new();
        for row in &rows {
            let key = format!(
                "{}|{}|{}|{}|{}",
                row.pid, row.proto, row.local, row.remote, row.state
            );
            if !now_set.insert(key.clone()) {
                continue;
            }
            now_keys.push(key.clone());
            if !self.conn_set.contains(&key) {
                let rec = object! {
                    "proto" => row.proto.as_str(),
                    "local" => row.local.as_str(),
                    "remote" => row.remote.as_str(),
                    "state" => row.state.as_str(),
                    "pid" => row.pid,
                    "ts" => utc_now(),
                    "event" => "open",
                };
                append_jsonl(
                    &self.session.join("network").join("connections.jsonl"),
                    &rec,
                )?;
                self.conn_opens += 1;
                let remote = row.remote.as_str();
                if !remote.is_empty() && !matches!(remote, "*:*" | "0.0.0.0:0" | "[::]:0") {
                    log_line(
                        &self.session,
                        &format!(
                            "net {} {} -> {} pid={} {}",
                            row.proto, row.local, row.remote, row.pid, row.state
                        ),
                    );
                }
            }
        }
        let session = self.session.clone();
        let old_keys: Vec<String> = self
            .conn_keys
            .iter()
            .filter(|k| !now_set.contains(*k))
            .cloned()
            .collect();
        for old in old_keys {
            let parts: Vec<&str> = old.split('|').collect();
            let rec = object! {
                "ts" => utc_now(),
                "event" => "close",
                "pid" => parts.first().copied().unwrap_or(""),
                "proto" => parts.get(1).copied().unwrap_or(""),
                "local" => parts.get(2).copied().unwrap_or(""),
                "remote" => parts.get(3).copied().unwrap_or(""),
            };
            append_jsonl(&session.join("network").join("connections.jsonl"), &rec)?;
        }
        self.conn_keys = now_keys;
        self.conn_set = now_set;
        Ok(())
    }

    fn tick_dns(&mut self) -> Result<()> {
        let rows = proc::dns_cache_snapshot();
        if rows.is_empty() {
            return Ok(());
        }
        self.dns_snapshots += 1;
        let entries: Vec<PyJson> = rows.iter().map(proc::DnsEntry::to_json).collect();
        let rec = object! {
            "ts" => utc_now(),
            "entries" => PyJson::Array(entries),
        };
        append_jsonl(&self.session.join("network").join("dns.jsonl"), &rec)?;
        for row in rows {
            self.hosts.insert(row.name);
        }
        Ok(())
    }

    fn tick_files(&mut self, snap: FileSnap) -> Result<()> {
        let dest = self.session.join("files");
        let mut mapping: Vec<(&str, PathBuf)> = vec![
            (
                "user_preload_settings.cfg",
                self.paths.ags_roaming.join("user_preload_settings.cfg"),
            ),
            (
                "analytics_uuid.txt",
                self.paths.ags_roaming.join("analytics_uuid.txt"),
            ),
            ("bootstrap.cfg", self.paths.install.join("bootstrap.cfg")),
            ("engine.json", self.paths.install.join("engine.json")),
            (
                "EasyAntiCheat_Settings.json",
                self.paths
                    .install
                    .join("EasyAntiCheat")
                    .join("Settings.json"),
            ),
            (
                "steam_runprocess_log.txt",
                self.paths.steam_logs.join("runprocess_log.txt"),
            ),
        ];
        let eac_root = &self.paths.eac_roaming;
        if eac_root.exists() {
            mapping.push(("eac_service.log", eac_root.join("service.log")));
            if let Some(path) = find_file_recursive(eac_root, "anticheatlauncher.log") {
                mapping.push(("eac_anticheatlauncher.log", path));
            }
        }
        let suffix = if matches!(snap, FileSnap::Final) {
            ".final"
        } else {
            ""
        };
        let mut first_error: Option<Error> = None;
        for (name, src) in mapping {
            if !src.is_file() {
                continue;
            }
            let target = dest.join(format!("{name}{suffix}"));
            if let Some(parent) = target.parent()
                && let Err(err) = fs::create_dir_all(parent)
            {
                first_error.get_or_insert(Error(err.to_string()));
                continue;
            }
            if let Err(err) = fs::copy(&src, &target) {
                first_error.get_or_insert(Error(format!("copy {} failed: {err}", src.display())));
                continue;
            }
            if let Ok(mtime) = fs::metadata(&src).and_then(|m| m.modified()) {
                let _ = OpenOptions::new().write(true).open(&target).and_then(|f| {
                    let times = fs::FileTimes::new().set_modified(mtime);
                    f.set_times(times)
                });
            }
        }
        let channel = dest.join("channel_config.json");
        if !channel.exists() && proc::fetch_channel_config(&channel) {
            log_line(&self.session, "fetched channel_config.json");
        }
        if let Some(err) = first_error {
            return Err(err);
        }
        Ok(())
    }

    fn write_status(&self) -> Result<()> {
        let now = utc_now();
        let live: Vec<&SeenProcess> = self.seen.iter().filter(|p| p.event != "stop").collect();
        let start = self.states.len().saturating_sub(20);
        let status = object! {
            "utc" => now.as_str(),
            "reached_ingame" => self.reached_ingame,
            "processes" => PyJson::Array(live.iter().map(|p| p.to_json()).collect()),
            "identities" => self.identities.to_json(),
            "rep_endpoints" => string_array(&self.rep_endpoints),
            "states" => PyJson::Array(self.states[start..].iter().map(StateEvent::to_json).collect()),
            "event_counts" => self.kinds.to_json(),
            "urls" => self.urls.len(),
        };
        write_json(&self.session.join("status.json"), &status)?;
        self.write_metrics(MetricsStage::Live)?;

        let last = self.states.last();
        let current = last.map_or("-".to_string(), |s| s.to.clone());
        let transition = last.map_or_else(
            || "-".to_string(),
            |s| format!("{} -> {} @ {}", s.from, s.to, s.ts),
        );
        let live_s = if live.is_empty() {
            "(none)".to_string()
        } else {
            live.iter()
                .map(|p| format!("{}:{}", p.role, p.pid))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let rep = if self.rep_endpoints.is_empty() {
            "(none yet)".to_string()
        } else {
            self.rep_endpoints
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        };
        let player = self.identities.display("player", "");
        let world_name = self.identities.display("world_name", "");
        let world_id = self.identities.display("world_id", "");
        let ingame = if self.reached_ingame { "True" } else { "False" };
        let lines = [
            format!("utc             {now}"),
            format!("ingame          {ingame}"),
            format!("current_state   {current}"),
            format!("last_transition {transition}"),
            format!("processes       {live_s}"),
            format!("rep             {rep}"),
            format!("player          {player}"),
            format!("world           {world_name} {world_id}"),
            format!(
                "events          {}  log_lines={}",
                self.events, self.log_lines
            ),
        ];
        write_text_py(
            &self.session.join("STATUS.txt"),
            &format!("{}\n", lines.join("\n")),
        )?;
        let urls: Vec<String> = self.urls.iter().cloned().collect();
        write_text_py(
            &self.session.join("extracted").join("urls.txt"),
            &format!("{}\n", urls.join("\n")),
        )?;
        let hosts: Vec<String> = self.hosts.iter().cloned().collect();
        write_text_py(
            &self.session.join("extracted").join("hosts.txt"),
            &format!("{}\n", hosts.join("\n")),
        )?;
        write_json(
            &self.session.join("extracted").join("rep_endpoints.json"),
            &object! {
                "endpoints" => string_array(&self.rep_endpoints),
            },
        )?;
        Ok(())
    }

    fn write_metrics(&self, stage: MetricsStage) -> Result<()> {
        let elapsed = (self.t0.elapsed().as_secs_f64() * 100.0).round() / 100.0;
        write_json(
            &self.session.join("metrics.json"),
            &object! {
                "started_utc" => self.started_utc.as_str(),
                "log_lines" => self.log_lines,
                "events" => self.events,
                "process_starts" => self.process_starts,
                "conn_opens" => self.conn_opens,
                "tick_errors" => self.tick_errors,
                "dns_snapshots" => self.dns_snapshots,
                "updated_utc" => utc_now(),
                "elapsed_sec" => elapsed,
                "final" => matches!(stage, MetricsStage::Final),
                "reached_ingame" => self.reached_ingame,
                "event_counts" => self.kinds.to_json(),
                "unique_urls" => self.urls.len(),
                "unique_hosts" => self.hosts.len(),
                "rep_endpoints" => string_array(&self.rep_endpoints),
            },
        )
    }

    fn guarded(&mut self, name: &str, source: fn(&mut Self) -> Result<()>) {
        let outcome = catch_unwind(AssertUnwindSafe(|| source(self)));
        match outcome {
            Ok(Ok(())) => {}
            Ok(Err(err)) => {
                self.tick_errors += 1;
                log_line(&self.session, &format!("source {name} failed: {err}"));
            }
            Err(payload) => {
                self.tick_errors += 1;
                let message = if let Some(s) = payload.downcast_ref::<&str>() {
                    (*s).to_string()
                } else if let Some(s) = payload.downcast_ref::<String>() {
                    s.clone()
                } else {
                    "panic".to_string()
                };
                log_line(&self.session, &format!("source {name} panicked: {message}"));
            }
        }
    }

    /// Run the live watcher until STOP, Ctrl+C, timeout, or game client close.
    ///
    /// # Errors
    /// Returns session setup errors.
    pub(crate) fn run_live(
        &mut self,
        seconds: Option<u64>,
        on_tick: &mut dyn FnMut(),
    ) -> Result<StopReason> {
        ensure_dirs(&self.session, SessionKind::Live)?;
        log_line(&self.session, "watcher start - waiting for launcher/client");
        log_line(&self.session, "passive mode: no VM_READ, no inject");
        write_text_py(
            &self.session.join("WATCHING"),
            &std::process::id().to_string(),
        )?;
        let started = Instant::now();
        let reason = loop {
            if self.stop_file.exists() {
                break StopReason::StopFile;
            }
            if crate::win32::stop_requested() {
                break StopReason::Interrupt;
            }
            if seconds.is_some_and(|s| started.elapsed() >= Duration::from_secs(s)) {
                break StopReason::Timeout;
            }
            let now = Instant::now();
            self.guarded("processes", Self::tick_processes);
            if self.has_live_client() {
                self.ever_client = true;
            }
            self.guarded("log", Self::tick_log);
            self.guarded("connections", Self::tick_connections);
            if self
                .last_dns
                .is_none_or(|t| now.duration_since(t) >= Duration::from_secs(15))
            {
                self.guarded("dns", Self::tick_dns);
                self.last_dns = Some(now);
            }
            if self
                .last_file_snap
                .is_none_or(|t| now.duration_since(t) >= Duration::from_secs(30))
            {
                self.guarded("files", Self::tick_files_normal);
                self.last_file_snap = Some(now);
            }
            if self
                .last_status
                .is_none_or(|t| now.duration_since(t) >= Duration::from_secs(2))
            {
                let name = "status";
                let outcome = catch_unwind(AssertUnwindSafe(|| self.write_status()));
                match outcome {
                    Ok(Ok(())) => {}
                    Ok(Err(err)) => {
                        self.tick_errors += 1;
                        log_line(&self.session, &format!("source {name} failed: {err}"));
                    }
                    Err(_) => {
                        self.tick_errors += 1;
                        log_line(&self.session, &format!("source {name} panicked"));
                    }
                }
                self.last_status = Some(now);
            }
            on_tick();
            if self.ever_client && !self.has_live_client() {
                log_line(&self.session, "client closed - stopping capture");
                break StopReason::GameClosed;
            }
            std::thread::sleep(Duration::from_millis(350));
        };
        self.flush_pending_log();
        self.guarded("files.final", Self::tick_files_final);
        self.guarded("status.final", Self::write_status_final);
        if let Err(err) = self.write_metrics(MetricsStage::Final) {
            log_line(
                &self.session,
                &format!("source metrics.final failed: {err}"),
            );
        }
        log_line(&self.session, "watcher stop");
        Ok(reason)
    }

    fn tick_files_normal(&mut self) -> Result<()> {
        self.tick_files(FileSnap::Normal)
    }

    fn tick_files_final(&mut self) -> Result<()> {
        self.tick_files(FileSnap::Final)
    }

    fn write_status_final(&mut self) -> Result<()> {
        self.write_status()
    }
}

fn string_array(items: &BTreeSet<String>) -> PyJson {
    PyJson::Array(items.iter().map(|s| PyJson::from(s.as_str())).collect())
}

fn find_file_recursive(dir: &Path, name: &str) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    let mut directories = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let file_name = entry.file_name();
        if file_name.to_string_lossy().eq_ignore_ascii_case(name) && path.is_file() {
            return Some(path);
        }
        if path.is_dir() {
            directories.push(path);
        }
    }
    for sub in directories {
        if let Some(found) = find_file_recursive(&sub, name) {
            return Some(found);
        }
    }
    None
}

/// Default session folder name for ingest, matching the Python kit.
#[must_use]
pub(crate) fn default_ingest_name() -> String {
    format!("{}_ingest", local_stamp())
}

/// Read a Game.log into a new session and build REPORT.md.
///
/// # Errors
/// Returns path, read or write errors.
pub(crate) fn run_ingest(
    repo: &Path,
    log_path: &Path,
    session_arg: Option<&Path>,
) -> Result<PathBuf> {
    let log_path = crate::paths::clean_absolute(log_path);
    let session = match session_arg {
        Some(path) => crate::paths::clean_absolute(path),
        None => crate::paths::clean_absolute(
            &repo
                .join("research")
                .join("sessions")
                .join(default_ingest_name()),
        ),
    };
    ensure_dirs(&session, SessionKind::Ingest)?;
    let meta = object! {
        "created" => utc_now(),
        "mode" => "ingest-log",
        "source_log" => log_path.to_string_lossy().into_owned(),
    };
    write_json(&session.join("session.json"), &meta)?;
    let paths = crate::paths::default_paths(repo);
    let mut watcher = Watcher::new(session.clone(), paths);
    let text = read_text_lossy(&log_path)?;
    for line in split_lines_py(&text) {
        watcher.on_log_line(&line)?;
    }
    watcher.write_status()?;
    watcher.write_metrics(MetricsStage::Final)?;
    let source = session.join("logs").join("Game.log.source");
    fs::copy(&log_path, source)?;
    crate::report::build_report(&session)?;
    println!("{}", session.display());
    Ok(session)
}
