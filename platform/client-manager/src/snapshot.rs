//! Snapshot one managed run's Game.log, world log slice and gateway traffic into ignored evidence.
use crate::{
    client::{self, Result, Slot},
    control::now_ms,
    input,
    progress::{format_utc, parse_time},
    server,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
};

struct Gateway {
    log: PathBuf,
    size: u64,
    launch_ts: String,
    rows: u64,
    payloads: u64,
}

/// Timestamp of a `[YYYY-MM-DDTHH:MM:SS...Z]` world log line, or None when it has none.
fn timestamp_at(line: &[u8]) -> Option<u64> {
    let text = std::str::from_utf8(line).ok()?;
    let (stamp, _) = text.strip_prefix('[')?.split_once(']')?;
    parse_time(stamp)
}

fn keep_line(line: &[u8], start: u64, end: u64) -> bool {
    timestamp_at(line).is_some_and(|at| (start..=end).contains(&at))
}

/// Copies the lines of a world log from `start` to `end` inclusive. Lines without a timestamp
/// are skipped, and an incomplete last line (no trailing newline) is left out.
fn copy_lines(
    mut reader: impl BufRead,
    out: &mut impl Write,
    start: u64,
    end: u64,
) -> Result<usize> {
    let mut line = Vec::new();
    let mut kept = 0;
    while reader.read_until(b'\n', &mut line)? > 0 && line.ends_with(b"\n") {
        if keep_line(&line, start, end) {
            out.write_all(&line)?;
            kept += 1;
        }
        line.clear();
    }
    Ok(kept)
}

fn copy_world_log(
    world_log: &Path,
    dest: &Path,
    start: u64,
    end: u64,
) -> Result<(u64, usize, Option<String>)> {
    let mut out = fs::File::create(dest)?;
    let file = match fs::File::open(world_log) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok((0, 0, Some("world log not found".into())));
        }
        Err(e) => return Err(e.into()),
    };
    // The server may keep appending while this snapshot is made.
    let size = file.metadata()?.len();
    let kept = copy_lines(BufReader::new(file.take(size)), &mut out, start, end)?;
    let note = (kept == 0).then(|| "world log has no lines from this run".to_owned());
    Ok((size, kept, note))
}

fn plain(path: &Path) -> PathBuf {
    path.to_str()
        .and_then(|p| p.strip_prefix(r"\\?\"))
        .map_or_else(|| path.to_owned(), PathBuf::from)
}

fn gateway_paths() -> (PathBuf, PathBuf) {
    let log = std::env::var_os("AZOTH_TRAFFIC_JSONL").map_or_else(
        || client::repo().join(".azoth/gateway/traffic.jsonl"),
        PathBuf::from,
    );
    let payloads = std::env::var_os("AZOTH_TRAFFIC_PAYLOAD_DIR")
        .map_or_else(|| log.with_file_name("traffic-payloads"), PathBuf::from);
    (log, payloads)
}

fn compact_utc(ms: u64) -> String {
    format_utc(ms)
        .chars()
        .filter(|c| *c != '-' && *c != ':')
        .collect()
}

/// Copies gateway rows since the client's launch time, and only the raw-body sidecars
/// those rows name (a bare file name, never a path).
fn copy_gateway(out: &Path, launch_ts: &str) -> Result<Gateway> {
    let (gateway_log, gateway_payloads) = gateway_paths();
    let size = if gateway_log.is_file() {
        fs::metadata(&gateway_log)?.len()
    } else {
        0
    };
    let (mut rows, mut payloads) = (0u64, 0u64);
    if size > 0 {
        // The gateway may keep appending while this snapshot is made.
        let mut reader = BufReader::new(fs::File::open(&gateway_log)?.take(size));
        let mut line = Vec::new();
        let mut sidecars: BTreeSet<String> = BTreeSet::new();
        let mut gateway_out = fs::File::create(out.join("gateway_traffic.jsonl"))?;
        loop {
            line.clear();
            if reader.read_until(b'\n', &mut line)? == 0 {
                break;
            }
            let Ok(record) = serde_json::from_slice::<Value>(&line) else {
                continue;
            };
            let ts = match record.get("ts") {
                Some(Value::String(text)) => text.as_str(),
                _ => "",
            };
            if ts < launch_ts {
                continue;
            }
            gateway_out.write_all(&line)?;
            if !line.ends_with(b"\n") {
                gateway_out.write_all(b"\n")?;
            }
            rows += 1;
            if let Some(Value::Object(refs)) = record.get("raw_payloads") {
                for reference in refs.values() {
                    if let Value::Object(fields) = reference
                        && let Some(Value::String(name)) = fields.get("file")
                        && Path::new(name).file_name().and_then(|file| file.to_str())
                            == Some(name.as_str())
                    {
                        sidecars.insert(name.clone());
                    }
                }
            }
        }
        if !sidecars.is_empty() {
            let payload_out = out.join("gateway_payloads");
            fs::create_dir(&payload_out)?;
            for name in sidecars {
                let source = gateway_payloads.join(&name);
                if source.is_file() {
                    fs::copy(source, payload_out.join(&name))?;
                    payloads += 1;
                }
            }
        }
    }
    Ok(Gateway {
        log: gateway_log,
        size,
        launch_ts: launch_ts.to_owned(),
        rows,
        payloads,
    })
}

pub(crate) struct Snapshot {
    pub path: PathBuf,
    pub world_lines: usize,
    pub note: Option<String>,
}

pub(crate) fn snapshot(slot: Slot) -> Result<Snapshot> {
    let (pid, created_ms, _run) = client::running(slot)?;
    let game_log = client::game_log(slot);
    let exe = client::exe()?;
    if !game_log.is_file() {
        return Err(format!("required file not found: {}", game_log.display()).into());
    }
    let now = now_ms().max(created_ms);
    let launch_ts = format_utc(created_ms);
    let out = client::repo()
        .join("research/sessions")
        .join(format!("world_{}_pid{pid}", compact_utc(now)));
    fs::create_dir_all(out.parent().ok_or("No sessions folder")?)?;
    fs::create_dir(&out)?;

    fs::copy(&game_log, out.join("Game.log"))?;
    let world_log = server::path();
    let (world_size, world_lines, world_note) =
        copy_world_log(&world_log, &out.join("world.log"), created_ms, now)?;
    let gateway = copy_gateway(&out, &launch_ts)?;

    let metadata = json!({
        "captured_utc": format_utc(now),
        "run_started_utc": launch_ts,
        "pid": pid,
        "client_port": input::port(pid)?,
        "process_image": plain(&exe).display().to_string(),
        "process_sha256": client::sha256(&exe)?,
        "process_size": fs::metadata(&exe)?.len(),
        "game_log": game_log.display().to_string(),
        "world_log": world_log.display().to_string(),
        "world_log_snapshot_size": world_size,
        "world_log_lines": world_lines,
        "world_log_note": world_note,
        "gateway_log": gateway.log.display().to_string(),
        "gateway_snapshot_size": gateway.size,
        "gateway_launch_ts": gateway.launch_ts,
        "gateway_rows_copied": gateway.rows,
        "gateway_payload_files_copied": gateway.payloads,
        "raw_capture_note": "Private local evidence under an ignored folder; may contain private identities, tokens, HTTP bodies, and full plaintext payloads.",
    });
    let mut text = serde_json::to_string_pretty(&metadata)?;
    text.push('\n');
    fs::write(out.join("run.json"), text)?;
    Ok(Snapshot {
        path: out,
        world_lines,
        note: world_note,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(text: &str) -> u64 {
        parse_time(text).expect("timestamp")
    }

    #[test]
    #[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
    fn slice_keeps_only_complete_timestamped_lines_inside_the_run() -> Result<()> {
        let log = [
            "[2026-12-23T19:59:59.000Z] before run (peer 127.0.0.1:27000)",
            "[2026-12-23T20:00:01.000Z] started (peer 127.0.0.1:27000)",
            "line without a timestamp",
            "[2026-12-23T20:00:02.6298527Z] other peer (peer 127.0.0.1:27001)",
            "[2026-12-23T20:00:11.000Z] after now (peer 127.0.0.1:27000)",
            "[2026-12-23T20:00:05.000Z] truncated tail",
        ]
        .join("\n");
        let start = ms("2026-12-23T20:00:00");
        let end = ms("2026-12-23T20:00:10");
        let mut out = Vec::new();
        let count = copy_lines(log.as_bytes(), &mut out, start, end)?;
        let text = String::from_utf8(out)?;
        assert_eq!(count, 2);
        assert!(text.contains("started"));
        assert!(text.contains("other peer"));
        assert!(!text.contains("before run"));
        assert!(!text.contains("without a timestamp"));
        assert!(!text.contains("after now"));
        assert!(!text.contains("truncated tail"));
        Ok(())
    }

    #[test]
    #[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
    fn an_empty_run_log_is_reported_instead_of_failing() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("efm-world-slice-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let source = dir.join("world.log");
        let dest = dir.join("out.log");
        let start = ms("2026-12-23T20:00:00");
        let end = ms("2026-12-23T20:00:10");
        fs::write(&source, "[2026-12-23T19:00:00.000Z] old line\n")?;
        let (_, count, note) = copy_world_log(&source, &dest, start, end)?;
        assert_eq!(count, 0);
        assert_eq!(
            note.as_deref(),
            Some("world log has no lines from this run")
        );
        assert_eq!(fs::metadata(&dest)?.len(), 0);

        let (_, count, note) = copy_world_log(&dir.join("missing.log"), &dest, start, end)?;
        assert_eq!(count, 0);
        assert_eq!(note.as_deref(), Some("world log not found"));
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn compact_utc_is_the_folder_stamp() {
        assert_eq!(compact_utc(0), "19700101T000000Z");
        assert_eq!(compact_utc(1_797_973_094_719), "20261222T205814Z");
    }
}
