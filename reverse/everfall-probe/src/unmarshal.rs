//! Log what the client's UNMARSHAL actually reads, per typed message.

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::agent;
use crate::args::{Args, parse_pid};
use crate::error::{Error, Result};
use crate::pe::Pe;
use crate::probe::{self, AttachOptions, PRIVATE_BUILD_SHA256, ShutdownMode};

const PROBE: &str = "frida-unmarshal";
const DEFAULT_TIMEOUT: u64 = 600;
const UNMARSHAL_VA: u64 = 0x1461_ADB90;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Options {
    pid: Option<u32>,
    timeout: u64,
    out: Option<PathBuf>,
}

impl Options {
    pub(crate) fn parse(args: &mut Args) -> Result<Self> {
        let pid = args
            .option("pid")?
            .map(|text| parse_pid(&text))
            .transpose()?;
        let timeout = args.number("timeout", DEFAULT_TIMEOUT)?;
        let out = args
            .option("out")?
            .filter(|text| !text.is_empty())
            .map(PathBuf::from);
        args.finish()?;
        Ok(Self { pid, timeout, out })
    }
}

fn json_field(record: &Value, name: &str) -> String {
    match record.get(name) {
        None | Some(Value::Null) => "None".to_owned(),
        Some(value) => value.to_string(),
    }
}

fn open_sink(path: &Path) -> Result<File> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| Error::new(format!("cannot create {}: {e}", parent.display())))?;
    }
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| Error::new(format!("cannot open {}: {e}", path.display())))
}

fn feed(
    record: &Value,
    sink: &mut Option<File>,
    counts: &mut HashMap<String, usize>,
) -> Result<()> {
    let key = format!(
        "({}, {})",
        json_field(record, "flags"),
        json_field(record, "p4_0x00")
    );
    *counts.entry(key).or_insert(0) += 1;
    if let Some(file) = sink {
        writeln!(file, "{}", serde_json::to_string(record)?)
            .map_err(|e| Error::new(format!("cannot write jsonl: {e}")))?;
        file.flush()
            .map_err(|e| Error::new(format!("cannot flush jsonl: {e}")))?;
    }
    println!(
        "[unmarshal] flags={} p4_0x00={} p4_0x08={}",
        json_field(record, "flags"),
        json_field(record, "p4_0x00"),
        json_field(record, "p4_0x08")
    );
    Ok(())
}

fn handle_event(
    event: &Value,
    sink: &mut Option<File>,
    counts: &mut HashMap<String, usize>,
) -> Result<()> {
    if let Some(error) = event.get("probe_script_error").and_then(Value::as_str) {
        eprintln!("[probe] script error: {error}");
        return Ok(());
    }
    match event.get("kind").and_then(Value::as_str) {
        Some("unmarshal_batch") => {
            if let Some(Value::Array(records)) = event.get("records") {
                for record in records {
                    feed(record, sink, counts)?;
                }
            }
        }
        Some("unmarshal") => feed(event, sink, counts)?,
        Some(kind @ ("ready" | "error")) => {
            println!("[probe] {kind}: {}", serde_json::to_string(event)?);
        }
        _ => {}
    }
    Ok(())
}

pub(crate) fn run(args: &mut Args) -> Result<()> {
    let options = Options::parse(args)?;
    let private_exe = probe::private_executable()?;
    let pe = Pe::open(&private_exe)?;
    let expected = serde_json::to_string(&crate::bytes::hex(pe.read_va(UNMARSHAL_VA, 8)))?;
    let source = format!(
        "{}\n{}\n",
        include_str!("../js/prelude.js"),
        include_str!("../js/unmarshal.js")
    )
    .replace("%EXPECTED%", &expected);
    let mut client = probe::attach(
        &source,
        &AttachOptions {
            build: PRIVATE_BUILD_SHA256,
            probe: PROBE,
            pid: options.pid,
            wait: Duration::ZERO,
            attach_delay: Duration::ZERO,
        },
    )?;
    println!(
        "[probe] attached to pid {}; hooking {UNMARSHAL_VA:#x} for {}s",
        client.pid(),
        options.timeout
    );
    let mut sink = options.out.as_deref().map(open_sink).transpose()?;
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut outcome = Ok(());
    let deadline = Instant::now() + Duration::from_secs(options.timeout);
    while Instant::now() < deadline {
        for event in agent::take_events() {
            if let Err(error) = handle_event(&event, &mut sink, &mut counts) {
                outcome = Err(error);
                break;
            }
        }
        if outcome.is_err() || client.is_detached() {
            break;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        thread::sleep(remaining.min(Duration::from_millis(250)));
    }
    for event in agent::take_events() {
        if outcome.is_ok()
            && let Err(error) = handle_event(&event, &mut sink, &mut counts)
        {
            outcome = Err(error);
        }
    }
    if outcome.is_ok() && !client.is_detached() {
        match client.call("drain", &json!([]), Duration::from_secs(10)) {
            Ok(Value::Array(records)) => {
                for record in &records {
                    if let Err(error) = feed(record, &mut sink, &mut counts) {
                        outcome = Err(error);
                        break;
                    }
                }
            }
            Ok(_) => {}
            Err(error) => outcome = Err(error),
        }
    }
    let strategy = match client.shutdown(ShutdownMode::Orderly) {
        Ok(strategy) => strategy,
        Err(error) => {
            if outcome.is_ok() {
                outcome = Err(error);
            }
            "none".to_owned()
        }
    };
    println!("[probe] shutdown: {strategy}");
    drop(sink);
    outcome?;
    let total: usize = counts.values().sum();
    println!(
        "[probe] done; {total} unmarshal calls in {} distinct shapes",
        counts.len()
    );
    Ok(())
}

#[cfg(test)]
#[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Options> {
        let mut args = Args::parse(
            line.split(' ').filter(|w| !w.is_empty()).map(str::to_owned),
            &[],
        )?;
        Options::parse(&mut args)
    }

    #[test]
    fn parses_timeout_out_and_pid() -> Result<()> {
        let options = parse("--pid 7 --timeout 30 --out records.jsonl")?;
        assert_eq!(options.pid, Some(7));
        assert_eq!(options.timeout, 30);
        assert_eq!(options.out, Some(PathBuf::from("records.jsonl")));
        let defaults = parse("")?;
        assert_eq!(defaults.timeout, DEFAULT_TIMEOUT);
        assert_eq!(defaults.out, None);
        assert!(parse("--timeout nope").is_err());
        Ok(())
    }

    #[test]
    fn reads_unmarshal_records() -> Result<()> {
        let record = json!({"kind": "unmarshal", "flags": 4, "p4_0x00": null, "p4_0x08": 9});
        assert_eq!(json_field(&record, "flags"), "4");
        assert_eq!(json_field(&record, "p4_0x00"), "None");
        assert_eq!(json_field(&record, "missing"), "None");
        let mut counts = HashMap::new();
        let mut sink = None;
        feed(&record, &mut sink, &mut counts)?;
        assert_eq!(counts.get("(4, None)"), Some(&1));
        Ok(())
    }
}
