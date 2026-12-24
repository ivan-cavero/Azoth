//! Builds research/progress/server-history.jsonl from the local world server logs.
//!
//! The intranet never reads .azoth/: this command sums the world tick summaries and
//! world-state peer counts into one public row per UTC day, and the site reads only
//! that repository file.

use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Where the site reads the daily aggregates.
const OUTPUT: &str = "research/progress/server-history.jsonl";
/// Where the local world logs live.
const LOGS: &str = ".azoth/logs";

#[derive(Debug, Default)]
struct Day {
    peak_players: u64,
    frozen_peak: u64,
    peer_samples: u64,
    tick_samples: u64,
    avg_sum: u128,
    max_us: u64,
    overruns_max: u64,
    ticks_max: u64,
    first_at: String,
    last_at: String,
    files: BTreeSet<PathBuf>,
}

impl Day {
    fn see(&mut self, at: &str) {
        if self.first_at.is_empty() || at < self.first_at.as_str() {
            at.clone_into(&mut self.first_at);
        }
        if at > self.last_at.as_str() {
            at.clone_into(&mut self.last_at);
        }
    }
}

fn number(line: &str, key: &str) -> Option<u64> {
    let start = line.find(key)? + key.len();
    let digits: String = line[start..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

fn timestamp(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('[')?;
    let end = rest.find(']')?;
    rest.get(..end)
}

fn date_of(at: &str) -> Option<&str> {
    let date = at.get(..10)?;
    let bytes = date.as_bytes();
    let shaped = bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit());
    shaped.then_some(date)
}

fn scan(path: &Path, days: &mut BTreeMap<String, Day>) -> Result<(), String> {
    let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut reader = BufReader::new(file);
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        let read = reader
            .read_until(b'\n', &mut bytes)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if read == 0 {
            break;
        }
        let line = String::from_utf8_lossy(&bytes);
        if !line.starts_with('[') {
            continue;
        }
        let Some(at) = timestamp(&line) else {
            continue;
        };
        let Some(date) = date_of(at) else {
            continue;
        };
        if line.contains("] world-state: peers=") {
            let Some(peers) = number(&line, "peers=") else {
                continue;
            };
            let day = days.entry(date.to_owned()).or_default();
            day.peer_samples += 1;
            day.peak_players = day.peak_players.max(peers);
            day.frozen_peak = day
                .frozen_peak
                .max(number(&line, "frozen=").unwrap_or_default());
            day.see(at);
            day.files.insert(path.to_path_buf());
        } else if line.contains("] world tick summary: ticks=") {
            let Some(ticks) = number(&line, "ticks=") else {
                continue;
            };
            let Some(avg_us) = number(&line, "avg_us=") else {
                continue;
            };
            let day = days.entry(date.to_owned()).or_default();
            day.tick_samples += 1;
            day.ticks_max = day.ticks_max.max(ticks);
            day.avg_sum += u128::from(avg_us);
            day.max_us = day.max_us.max(number(&line, "max_us=").unwrap_or_default());
            day.overruns_max = day
                .overruns_max
                .max(number(&line, " overruns=").unwrap_or_default());
            day.see(at);
            day.files.insert(path.to_path_buf());
        }
    }
    Ok(())
}

fn world_logs(folder: &Path, found: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("{}: {error}", folder.display())),
    };
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", folder.display()))?;
        let path = entry.path();
        if path.is_dir() {
            world_logs(&path, found)?;
        } else if path.is_file()
            && path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|name| {
                    let lower = name.to_ascii_lowercase();
                    lower.starts_with("world")
                        && Path::new(&lower)
                            .extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("log"))
                })
        {
            found.push(path);
        }
    }
    Ok(())
}

fn repository() -> Result<PathBuf, String> {
    let start = std::env::current_dir().map_err(|e| e.to_string())?;
    [Some(start), std::env::current_exe().ok()]
        .into_iter()
        .flatten()
        .find_map(|start| {
            start
                .ancestors()
                .find(|folder| folder.join("research/KNOWLEDGE.md").is_file())
                .map(Path::to_path_buf)
        })
        .ok_or_else(|| "start it inside the Everfall repository".to_owned())
}

fn run() -> Result<(), String> {
    let root = repository()?;
    let mut files = Vec::new();
    world_logs(&root.join(LOGS), &mut files)?;
    files.sort();
    let mut days: BTreeMap<String, Day> = BTreeMap::new();
    for path in &files {
        scan(path, &mut days)?;
    }
    let mut text = String::new();
    for (date, day) in &days {
        let tick_avg_us = (day.tick_samples > 0).then(|| {
            u64::try_from(
                (day.avg_sum + u128::from(day.tick_samples) / 2) / u128::from(day.tick_samples),
            )
            .unwrap_or(u64::MAX)
        });
        let row = json!({
            "date": date,
            "peak_players": (day.peer_samples > 0).then_some(day.peak_players),
            "frozen_peak": (day.peer_samples > 0).then_some(day.frozen_peak),
            "peer_samples": day.peer_samples,
            "tick_samples": day.tick_samples,
            "tick_avg_us": tick_avg_us,
            "tick_max_us": (day.tick_samples > 0).then_some(day.max_us),
            "overruns_max": (day.tick_samples > 0).then_some(day.overruns_max),
            "ticks_max": (day.tick_samples > 0).then_some(day.ticks_max),
            "log_files": day.files.len(),
            "first_at": day.first_at,
            "last_at": day.last_at,
        });
        text.push_str(&serde_json::to_string(&row).map_err(|e| e.to_string())?);
        text.push('\n');
    }
    let output = root.join(OUTPUT);
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    fs::write(&output, text).map_err(|e| format!("{}: {e}", output.display()))?;
    println!(
        "wrote {} days from {} world logs to {OUTPUT}",
        days.len(),
        files.len()
    );
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
