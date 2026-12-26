//! Read-only: which remote-actor slots exist and which removal handlers run?

use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::args::{Args, parse_pid};
use crate::error::{Error, Result, write};
use crate::pe::Pe;
use crate::probe::{self, AttachOptions, PRIVATE_BUILD_SHA256, ShutdownMode};

const PROBE: &str = "frida-actor-slots";
const DEFAULT_SECONDS: f64 = 30.0;
const DEFAULT_EVERY_MS: u64 = 200;

/// Addresses for the 1.460 build; the live bytes are compared with the file before hooking.
const HOOKS: &[(&str, u64)] = &[
    ("state_bundle", 0x0001_4175_dbe0),
    ("stop", 0x0001_4173_4880),
    ("gde_removal", 0x0001_4178_fbc0),
    ("record_dispatch", 0x0001_4171_8de0),
    ("frame", 0x0001_4486_e6f0),
];

#[derive(Debug, Clone, PartialEq)]
struct Options {
    pid: Option<u32>,
    seconds: f64,
    every_ms: u64,
    stop_file: Option<PathBuf>,
    out: Option<PathBuf>,
}

fn parse_every(text: &str) -> Result<u64> {
    text.parse()
        .ok()
        .filter(|ms| *ms >= 20)
        .ok_or_else(|| Error::new(format!("--every {text}: give 20 or more milliseconds")))
}

impl Options {
    fn parse(args: &mut Args) -> Result<Self> {
        let pid = args
            .option("pid")?
            .map(|text| parse_pid(&text))
            .transpose()?;
        let seconds = args.float("seconds", DEFAULT_SECONDS)?;
        let every_ms = match args.option("every")? {
            Some(text) => parse_every(&text)?,
            None => DEFAULT_EVERY_MS,
        };
        let stop_file = args.option("stop-file")?.map(PathBuf::from);
        let out = args.option("out")?.map(PathBuf::from);
        args.finish()?;
        Ok(Self {
            pid,
            seconds,
            every_ms,
            stop_file,
            out,
        })
    }
}

fn hook_specs(exe: &Pe) -> Value {
    let mut specs = Vec::new();
    for (kind, va) in HOOKS {
        let expected = crate::bytes::hex(exe.read_va(*va, 8));
        specs.push(json!({ "kind": kind, "va": format!("0x{va:x}"), "expected": expected }));
    }
    Value::Array(specs)
}

fn open_samples(path: &PathBuf) -> Result<std::fs::File> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| Error::new(format!("cannot create {}: {e}", parent.display())))?;
    }
    OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(path)
        .map_err(|e| Error::new(format!("cannot open {}: {e}", path.display())))
}

pub(crate) fn run(args: &mut Args) -> Result<()> {
    let options = Options::parse(args)?;
    let out = match &options.out {
        Some(path) => path.clone(),
        None => probe::probe_capture(&format!("{PROBE}.json"))?,
    };
    let samples_path = out.with_extension("jsonl");
    let source = format!(
        "{}\n{}\n",
        include_str!("../js/prelude.js"),
        include_str!("../js/actor-slots.js")
    );
    let exe = Pe::open(&probe::private_executable()?)?;
    let specs = hook_specs(&exe);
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
    let mut report = Value::Null;
    let mut samples_written = 0_u64;
    let body = (|| -> Result<()> {
        client.call("init", &json!([specs]), Duration::from_secs(10))?;
        let mut file = open_samples(&samples_path)?;
        let started = Instant::now();
        let window = Duration::from_secs_f64(options.seconds.max(0.0));
        let every = Duration::from_millis(options.every_ms);
        loop {
            let elapsed = started.elapsed();
            if elapsed >= window {
                break;
            }
            if options.stop_file.as_ref().is_some_and(|path| path.exists()) {
                break;
            }
            thread::sleep(every.min(window.saturating_sub(elapsed)));
            let sample = client.call("sample", &json!([]), Duration::from_secs(10))?;
            writeln!(file, "{}", serde_json::to_string(&sample)?)
                .map_err(|e| Error::new(format!("cannot write samples: {e}")))?;
            file.flush()
                .map_err(|e| Error::new(format!("cannot flush samples: {e}")))?;
            samples_written += 1;
            if client.is_detached() {
                break;
            }
        }
        report = client.call("report", &json!([]), Duration::from_secs(10))?;
        Ok(())
    })();
    let lost = client.is_detached();
    let shutdown = if lost {
        "client gone".to_owned()
    } else {
        match client.shutdown(ShutdownMode::Orderly) {
            Ok(strategy) => strategy,
            Err(error) => {
                println!("[shutdown] {error}");
                "none".to_owned()
            }
        }
    };
    let result = json!({
        "probe": PROBE,
        "build": PRIVATE_BUILD_SHA256,
        "seconds": options.seconds,
        "every_ms": options.every_ms,
        "samples_path": samples_path.to_string_lossy().into_owned(),
        "samples": samples_written,
        "report": report,
        "client_lost": if lost { Value::String("detached".to_owned()) } else { Value::Null },
        "shutdown": shutdown,
    });
    write(
        &out,
        format!("{}\n", serde_json::to_string_pretty(&result)?).as_bytes(),
    )?;
    println!("{}", serde_json::to_string(&result)?);
    body
}

#[cfg(test)]
#[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Options> {
        let mut args = Args::parse(line.split(' ').map(str::to_owned), &[])?;
        Options::parse(&mut args)
    }

    #[test]
    fn parses_seconds_interval_and_pid() -> Result<()> {
        let options = parse("--seconds 2.5 --every 100 --pid 7 --out result.json")?;
        assert_eq!(options.seconds, 2.5);
        assert_eq!(options.every_ms, 100);
        assert_eq!(options.pid, Some(7));
        assert_eq!(options.out, Some(PathBuf::from("result.json")));
        let stopping = parse("--stop-file stop.flag")?;
        assert_eq!(stopping.stop_file, Some(PathBuf::from("stop.flag")));
        assert!(parse("--every 5").is_err());
        assert!(parse("--pid x").is_err());
        Ok(())
    }

    #[test]
    fn hooks_are_distinct_functions() {
        for (index, (_, va)) in HOOKS.iter().enumerate() {
            assert!(HOOKS[index + 1..].iter().all(|(_, other)| other != va));
        }
    }
}
