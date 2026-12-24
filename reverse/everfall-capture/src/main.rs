//! Passive recorder of the official New World session.
//!
//! Sources: Game.log tail, Toolhelp process list, netstat connection table, DNS
//! cache, file copies on disk and pktmon at the NIC. It never opens the game
//! process for memory access, never injects, never attaches and never sends
//! input or packets to the game or its servers. Easy Anti-Cheat stays untouched.

mod classify;
mod defaults;
mod endpoints;
mod error;
mod json;
mod paths;
mod patterns;
mod pcap;
mod pktmon;
mod proc;
mod redact;
mod report;
mod timefmt;
mod watch;
mod win32;

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

use crate::error::{Error, Result};
use crate::json::write_json;
use crate::paths::{clean_absolute, default_paths, repo_root};
use crate::timefmt::{local_stamp, utc_now};
use crate::watch::{SessionKind, Watcher, ensure_dirs, log_line};

const HELP: &str = "\
everfall-capture <command> [options]

  start [--session-name NAME] [--skip-pktmon] [--hash-exe] [--seconds N]
        Start a passive capture under research/sessions/. Runs until ENTER/Q,
        Ctrl+C, 'everfall-capture stop', the game closing, or --seconds.
  stop [--session PATH]
        Write STOP to the last session (or PATH) and wait for capture to finish.
  status [--session PATH]
        Show STATUS.txt for the last session (or PATH).
  ingest <Game.log> [--session PATH]
        Parse an existing Game.log into a session folder and build REPORT.md.
  report <session>
        Rebuild REPORT.md and network/pcap_stats.json from a session folder.
  analyze <pcapng> [--out PATH]
        Analyze a pktmon pcapng (TLS SNI, DTLS, UDP flows) into analysis JSON.
  endpoints [<session>] [--out PATH]
        Merge channel config + session URLs/DNS/pcap SNI into endpoints_catalog.json.

Passive only: no process memory reads, no injection, no debugger, no input or
packets sent to the game or its servers. pktmon needs an Administrator shell;
without it the program says so and still records Game.log, netstat, DNS, files.";

#[derive(Debug, Default)]
struct StartOptions {
    session_name: Option<String>,
    skip_pktmon: bool,
    hash_exe: bool,
    seconds: Option<u64>,
}

#[derive(Debug)]
struct WatchingGuard(PathBuf);

impl Drop for WatchingGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
        win32::mark_finished();
    }
}

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    if words
        .iter()
        .any(|w| w == "--help" || w == "-h" || w == "help")
    {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    match run(&words) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(words: &[String]) -> Result<()> {
    let Some((command, rest)) = words.split_first() else {
        println!("{HELP}");
        return Ok(());
    };
    match command.as_str() {
        "start" => {
            let options = parse_start(rest)?;
            cmd_start(&options)
        }
        "stop" => {
            let session = parse_session_arg(rest)?;
            cmd_stop(session.as_deref())
        }
        "status" => {
            let session = parse_session_arg(rest)?;
            cmd_status(session.as_deref())
        }
        "ingest" => {
            let (log, session) = parse_ingest(rest)?;
            let repo = repo_root()?;
            watch::run_ingest(&repo, &log, session.as_deref())?;
            Ok(())
        }
        "report" => {
            let session = parse_required_session(rest, "report <session>")?;
            cmd_report(&session)
        }
        "analyze" => {
            let (pcap, out) = parse_analyze(rest)?;
            pcap::run_analyze(&pcap, out.as_deref())?;
            Ok(())
        }
        "endpoints" => {
            let (session, out) = parse_endpoints(rest)?;
            let repo = repo_root()?;
            endpoints::run_endpoints(&repo, session.as_deref(), out.as_deref())
        }
        other => Err(Error(format!("unknown command: {other}\n\n{HELP}"))),
    }
}

fn need_value(args: &[String], index: &mut usize, flag: &str) -> Result<String> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| Error(format!("{flag} needs a value")))
}

fn parse_start(args: &[String]) -> Result<StartOptions> {
    let mut options = StartOptions::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--session-name" => {
                options.session_name = Some(need_value(args, &mut i, "--session-name")?);
            }
            "--skip-pktmon" => options.skip_pktmon = true,
            "--hash-exe" => options.hash_exe = true,
            "--seconds" | "--wait-seconds" => {
                let raw = need_value(args, &mut i, "--seconds")?;
                let seconds = raw
                    .parse::<u64>()
                    .map_err(|_| Error(format!("invalid --seconds value: {raw}")))?;
                options.seconds = Some(seconds);
            }
            other => return Err(Error(format!("unknown start option: {other}"))),
        }
        i += 1;
    }
    Ok(options)
}

fn parse_session_arg(args: &[String]) -> Result<Option<PathBuf>> {
    let mut session = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--session" => {
                session = Some(PathBuf::from(need_value(args, &mut i, "--session")?));
            }
            other if !other.starts_with('-') && session.is_none() => {
                session = Some(PathBuf::from(other));
            }
            other => return Err(Error(format!("unknown option: {other}"))),
        }
        i += 1;
    }
    Ok(session)
}

fn parse_required_session(args: &[String], usage: &str) -> Result<PathBuf> {
    parse_session_arg(args)?.ok_or_else(|| Error(format!("missing session\nusage: {usage}")))
}

fn parse_ingest(args: &[String]) -> Result<(PathBuf, Option<PathBuf>)> {
    let mut log = None;
    let mut session = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--log" => log = Some(PathBuf::from(need_value(args, &mut i, "--log")?)),
            "--session" => {
                session = Some(PathBuf::from(need_value(args, &mut i, "--session")?));
            }
            other if !other.starts_with('-') && log.is_none() => {
                log = Some(PathBuf::from(other));
            }
            other => return Err(Error(format!("unknown ingest option: {other}"))),
        }
        i += 1;
    }
    let log = log.ok_or_else(|| {
        Error("missing Game.log path\nusage: ingest <Game.log> [--session PATH]".to_string())
    })?;
    Ok((log, session))
}

fn parse_analyze(args: &[String]) -> Result<(PathBuf, Option<PathBuf>)> {
    let mut pcap = None;
    let mut out = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => out = Some(PathBuf::from(need_value(args, &mut i, "--out")?)),
            other if !other.starts_with('-') && pcap.is_none() => {
                pcap = Some(PathBuf::from(other));
            }
            other => return Err(Error(format!("unknown analyze option: {other}"))),
        }
        i += 1;
    }
    let pcap = pcap.ok_or_else(|| {
        Error("missing pcapng path\nusage: analyze <pcapng> [--out PATH]".to_string())
    })?;
    Ok((pcap, out))
}

fn parse_endpoints(args: &[String]) -> Result<(Option<PathBuf>, Option<PathBuf>)> {
    let mut session = None;
    let mut out = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--session" => {
                session = Some(PathBuf::from(need_value(args, &mut i, "--session")?));
            }
            "--out" => out = Some(PathBuf::from(need_value(args, &mut i, "--out")?)),
            other if !other.starts_with('-') && session.is_none() => {
                session = Some(PathBuf::from(other));
            }
            other => return Err(Error(format!("unknown endpoints option: {other}"))),
        }
        i += 1;
    }
    Ok((session, out))
}

fn valid_session_name(name: &str) -> bool {
    let path = Path::new(name);
    let mut components = path.components();
    matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none()
}

#[expect(
    clippy::too_many_lines,
    reason = "start owns one session lifecycle from setup through report and cleanup"
)]
fn cmd_start(options: &StartOptions) -> Result<()> {
    let repo = repo_root()?;
    let research = repo.join("research");
    let name = options
        .session_name
        .clone()
        .unwrap_or_else(|| format!("live_{}", local_stamp()));
    if !valid_session_name(&name) {
        return Err(Error(format!("invalid session name: {name}")));
    }
    let session = clean_absolute(&research.join("sessions").join(&name));
    if session.exists() {
        return Err(Error(format!(
            "session already exists: {} (choose another --session-name)",
            session.display()
        )));
    }
    ensure_dirs(&session, SessionKind::Live)?;
    let _watching_guard = WatchingGuard(session.join("WATCHING"));

    let admin = proc::is_administrator();
    println!();
    println!("New World capture (passive: Game.log, netstat, DNS, files, pktmon on NIC).");
    println!("  session {}", session.display());
    println!("  repo    {}", research.display());
    println!("  admin   {admin}");

    let game_paths = default_paths(&repo);
    let exe_exists = game_paths.exe.exists();
    let mut meta_pairs = vec![
        ("created".to_string(), json::PyJson::from(utc_now())),
        (
            "repo".to_string(),
            json::PyJson::from(research.to_string_lossy().into_owned()),
        ),
        (
            "session".to_string(),
            json::PyJson::from(session.to_string_lossy().into_owned()),
        ),
        (
            "steam_app_id".to_string(),
            json::PyJson::from(defaults::STEAM_APP_ID),
        ),
        (
            "install".to_string(),
            json::PyJson::from(game_paths.install.to_string_lossy().into_owned()),
        ),
        (
            "exe".to_string(),
            json::PyJson::from(game_paths.exe.to_string_lossy().into_owned()),
        ),
        ("exe_exists".to_string(), json::PyJson::from(exe_exists)),
        (
            "exe_version".to_string(),
            proc::file_version(&game_paths.exe),
        ),
        (
            "launcher_version".to_string(),
            proc::file_version(&game_paths.launcher),
        ),
        ("mode".to_string(), json::PyJson::from("passive-safe")),
        (
            "notes".to_string(),
            json::PyJson::from(
                "No process memory reads. No injection. pktmon on NIC + Game.log + netstat + DNS.",
            ),
        ),
    ];
    if options.hash_exe && exe_exists {
        log_line(&session, "Hashing the executable on disk (SHA-256)...");
        if let Some(hash) = proc::sha256_file(&game_paths.exe)? {
            meta_pairs.push(("exe_sha256".to_string(), json::PyJson::from(hash)));
        }
    }
    write_json(
        &session.join("session.json"),
        &json::PyJson::Object(meta_pairs),
    )?;
    paths::write_last_session(&repo, &session)?;

    let admin_state = if admin {
        AdminState::Elevated
    } else {
        AdminState::Standard
    };
    let pktmon_mode = if options.skip_pktmon {
        PktmonMode::Skip
    } else {
        PktmonMode::Normal
    };
    let mut pktmon_capture = setup_pktmon(&session, admin_state, pktmon_mode);
    win32::install_console_handler();
    win32::clear_stop();
    if options.seconds.is_none() {
        std::thread::spawn(|| {
            let mut line = String::new();
            if std::io::stdin().read_line(&mut line).is_ok() && !line.is_empty() {
                win32::request_stop();
            }
        });
    }

    let mut watcher = Watcher::new(session.clone(), game_paths);
    let session_for_tick = session.clone();
    let mut on_tick = || {
        if let Some(capture) = pktmon_capture.as_mut()
            && let Some(message) = capture.check_low_disk(&session_for_tick)
        {
            log_line(&session_for_tick, &message);
        }
    };

    if let Some(seconds) = options.seconds {
        println!("Test wait {seconds} s...");
    } else {
        println!();
        println!("RECORDING. Do not press ENTER yet.");
        println!("  1. Open Steam -> New World");
        println!("  2. Log in, enter the world, play 5-15 minutes");
        println!("  3. Press ENTER or Q here when finished, or run everfall-capture stop");
    }

    let run_result = watcher.run_live(options.seconds, &mut on_tick);
    let mut fatal: Option<Error> = None;
    match &run_result {
        Ok(reason) => {
            let label = match reason {
                watch::StopReason::StopFile => "STOP file",
                watch::StopReason::Interrupt => "Ctrl+C / key",
                watch::StopReason::Timeout => "test wait ended",
                watch::StopReason::GameClosed => "game client closed",
            };
            println!("Stopping capture ({label})...");
        }
        Err(err) => {
            log_line(&session, &format!("watcher failed: {err}"));
            fatal = Some(Error(format!("watcher failed: {err}")));
        }
    }
    drop(on_tick);

    if let Some(mut capture) = pktmon_capture.take() {
        for message in capture.finish() {
            log_line(&session, &message);
        }
    }
    if let Err(err) = report::build_report(&session) {
        log_line(&session, &format!("report failed: {err}"));
    }
    let pcap_path = session.join("network").join("pktmon.pcapng");
    if pcap_path.exists() {
        if let Err(err) = pcap::run_analyze(
            &pcap_path,
            Some(&session.join("network").join("pktmon.analysis.json")),
        ) {
            log_line(&session, &format!("analyze failed: {err}"));
        }
    } else {
        println!("No pcap. Game.log is still useful if you played.");
    }
    if let Err(err) = endpoints::run_endpoints(
        &repo,
        Some(&session),
        Some(&session.join("extracted").join("endpoints_catalog.json")),
    ) {
        log_line(&session, &format!("endpoints failed: {err}"));
    }

    println!();
    println!("Done:");
    println!("  {}", session.join("REPORT.md").display());
    println!("  {}", session.join("metrics.json").display());
    println!("  {}", session.join("logs").join("events.jsonl").display());
    if pcap_path.exists() {
        println!("  {}", pcap_path.display());
    }
    if let Some(err) = fatal {
        return Err(err);
    }
    Ok(())
}

#[derive(Debug, Clone, Copy)]
enum AdminState {
    Elevated,
    Standard,
}

#[derive(Debug, Clone, Copy)]
enum PktmonMode {
    Normal,
    Skip,
}

fn setup_pktmon(
    session: &Path,
    admin: AdminState,
    mode: PktmonMode,
) -> Option<pktmon::PktmonCapture> {
    if matches!(mode, PktmonMode::Skip) {
        log_line(session, "pktmon skipped (--skip-pktmon)");
        return None;
    }
    if matches!(admin, AdminState::Standard) {
        log_line(
            session,
            "pktmon not started: administrator rights required - run from an elevated terminal for NIC capture. Continuing with Game.log, netstat, DNS and files.",
        );
        return None;
    }
    match win32::free_disk_space(session) {
        Some(free) if free < pktmon::MIN_FREE_BYTES => {
            let gib = pktmon::gib_string(free);
            let need = pktmon::gib_string(pktmon::MIN_FREE_BYTES);
            log_line(
                session,
                &format!(
                    "pktmon not started: free disk space low ({gib} GiB free, need {need} GiB). Continuing with Game.log, netstat, DNS and files."
                ),
            );
            None
        }
        _ => match pktmon::start_capture(session) {
            Ok(capture) => {
                log_line(
                    session,
                    "pktmon started: NIC capture TCP/443 + UDP + DNS, multi-file mode, 1024 MB per file",
                );
                Some(capture)
            }
            Err(message) => {
                log_line(
                    session,
                    &format!(
                        "pktmon start failed: {message}; continuing with Game.log, netstat, DNS and files"
                    ),
                );
                None
            }
        },
    }
}

fn resolve_session(arg: Option<&Path>) -> Result<PathBuf> {
    if let Some(path) = arg {
        return Ok(clean_absolute(path));
    }
    let repo = repo_root()?;
    paths::read_last_session(&repo)
        .map(|p| clean_absolute(&p))
        .ok_or_else(|| Error("no session given and no .last-session pointer".to_string()))
}

fn cmd_stop(session_arg: Option<&Path>) -> Result<()> {
    let session = resolve_session(session_arg)?;
    if !session.is_dir() {
        return Err(Error(format!("session not found: {}", session.display())));
    }
    json::write_text_py(&session.join("STOP"), "stop-external\n")?;
    println!("STOP -> {}", session.display());
    let watching = session.join("WATCHING");
    if !watching.exists() {
        return Ok(());
    }
    let pid = fs::read_to_string(&watching)
        .ok()
        .and_then(|t| t.trim().parse::<u32>().ok());
    let started = std::time::Instant::now();
    while watching.exists() {
        if pid.is_some_and(|p| !win32::pid_alive(p)) {
            println!(
                "capture process is gone; stopping leftover pktmon and removing stale WATCHING"
            );
            for message in pktmon::stop_system_only() {
                println!("{message}");
            }
            let _ = fs::remove_file(&watching);
            return Ok(());
        }
        if started.elapsed() >= std::time::Duration::from_secs(30) {
            println!("STOP written; capture is still finalising after 30 s");
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    println!("capture stopped and files finalized");
    Ok(())
}

fn cmd_status(session_arg: Option<&Path>) -> Result<()> {
    let session = resolve_session(session_arg)?;
    println!("session {}", session.display());
    let watching = session.join("WATCHING");
    if let Ok(pid_text) = fs::read_to_string(&watching)
        && let Ok(pid) = pid_text.trim().parse::<u32>()
        && win32::pid_alive(pid)
    {
        println!("capture running (pid {pid})");
    }
    let status_path = session.join("STATUS.txt");
    if status_path.exists() {
        let text = json::read_text_lossy(&status_path)?;
        print!("{text}");
        return Ok(());
    }
    let status_json = session.join("status.json");
    if status_json.exists() {
        let value = json::read_json(&status_json)?;
        let ingame = value
            .get("reached_ingame")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        let urls = value
            .get("urls")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        println!("reached_ingame {ingame}");
        println!("urls {urls}");
        return Ok(());
    }
    Err(Error(
        "no STATUS.txt or status.json in this session yet".to_string(),
    ))
}

fn cmd_report(session_arg: &Path) -> Result<()> {
    let session = clean_absolute(session_arg);
    if !session.is_dir() {
        return Err(Error(format!("session not found: {}", session.display())));
    }
    report::build_report(&session)?;
    println!("{}", session.join("REPORT.md").display());
    Ok(())
}
