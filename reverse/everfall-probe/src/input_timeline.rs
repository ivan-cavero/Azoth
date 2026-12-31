//! What does the player really do in each input frame the client sends?

use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::args::{Args, parse_pid};
use crate::error::{Result, write};
use crate::pe::Pe;
use crate::probe::{self, AttachOptions, PRIVATE_BUILD_SHA256, ShutdownMode};

const PROBE: &str = "frida-input-timeline";
const DEFAULT_SECONDS: f64 = 30.0;
/// Fills one input frame (`0x635`) from the player's actor. It runs 20 times per second.
const FILL_INPUT_FRAME: u64 = 0x1_42a2_4660;
/// Updates a script instance, whose layers hold the animation.
const UPDATE_SCRIPT: u64 = 0x1_4608_b2b0;
/// Reads an actor's own place. It runs for every player in sight.
const READ_PLACE: u64 = 0x1_40c9_d600;

pub(crate) fn run(args: &mut Args) -> Result<()> {
    let pid = args
        .option("pid")?
        .map(|text| parse_pid(&text))
        .transpose()?;
    let seconds = args.float("seconds", DEFAULT_SECONDS)?;
    let stop_file = args.option("stop-file")?.map(PathBuf::from);
    let out = match args.option("out")? {
        Some(path) => PathBuf::from(path),
        None => probe::probe_capture(&format!("{PROBE}.json"))?,
    };
    args.finish()?;
    let source = format!(
        "{}\n{}\n",
        include_str!("../js/prelude.js"),
        include_str!("../js/input-timeline.js")
    );
    let exe = Pe::open(&probe::private_executable()?)?;
    let mut client = probe::attach(
        &source,
        &AttachOptions {
            build: PRIVATE_BUILD_SHA256,
            probe: PROBE,
            pid,
            wait: Duration::ZERO,
            attach_delay: Duration::ZERO,
        },
    )?;
    let mut frames = Vec::new();
    let body = (|| -> Result<()> {
        let start = |va: u64| (format!("0x{va:x}"), crate::bytes::hex(exe.read_va(va, 8)));
        let (fill, fill_bytes) = start(FILL_INPUT_FRAME);
        let (script, script_bytes) = start(UPDATE_SCRIPT);
        let (place, place_bytes) = start(READ_PLACE);
        client.call(
            "hook",
            &json!([fill, fill_bytes, script, script_bytes, place, place_bytes]),
            Duration::from_secs(10),
        )?;
        let window = Duration::from_secs_f64(seconds.max(0.0));
        let started = Instant::now();
        let mut next_take = started + Duration::from_secs(1);
        let mut drain = |frames: &mut Vec<Value>| -> Result<()> {
            let mut taken = client.call("take", &json!([]), Duration::from_secs(10))?;
            if let Some(rows) = taken.as_array_mut() {
                frames.append(rows);
            }
            Ok(())
        };
        while started.elapsed() < window {
            if stop_file.as_ref().is_some_and(|path| path.exists()) {
                break;
            }
            let left = window.saturating_sub(started.elapsed());
            thread::sleep(left.min(Duration::from_millis(100)));
            if Instant::now() >= next_take {
                drain(&mut frames)?;
                next_take += Duration::from_secs(1);
            }
        }
        drain(&mut frames)?;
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
    let count = frames.len();
    let result = json!({
        "probe": PROBE,
        "build": PRIVATE_BUILD_SHA256,
        "frames": Value::Array(frames),
        "client_lost": lost,
        "shutdown": shutdown,
    });
    write(&out, format!("{result}\n").as_bytes())?;
    println!("{count} frames in {}", out.display());
    body
}
