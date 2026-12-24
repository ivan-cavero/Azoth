//! Temporary render-visibility shim for remote actors (private 1.460 copy only).

use std::env;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};

use crate::agent;
use crate::args::{Args, parse_pid};
use crate::error::{Error, Result};
use crate::probe::{self, AttachOptions, PRIVATE_BUILD_SHA256, ShutdownMode};

const PROBE: &str = "frida-remote-render-shim";
const CRITICAL_HEADS: &[(u64, &str)] = &[
    (0x0001_4167_c3a0, "48895c240848896c"),
    (0x0001_4167_c760, "48895c241048896c"),
    (0x0001_4486_e6f0, "40534883ec70488b"),
    (0x0001_46ba_39e0, "488bc44889580848"),
];

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Options {
    pid: Option<u32>,
    wait: u64,
    timeout: u64,
    delay_ms: u64,
    min_remotes: u64,
    dry_run: bool,
    out: Option<PathBuf>,
    poll: f64,
    attach_delay: f64,
}

impl Options {
    pub(crate) fn parse(args: &mut Args) -> Result<Self> {
        let pid = args
            .option("pid")?
            .map(|text| parse_pid(&text))
            .transpose()?;
        let wait = args.number("wait", 180)?;
        let timeout = args.number("timeout", 120)?;
        let delay_ms = args.number("delay-ms", 5000)?;
        let min_remotes = args.number("min-remotes", 1)?;
        let dry_run = args.flag("dry-run");
        let out = args.option("out")?.map(PathBuf::from);
        let poll = args.float("poll", 1.0)?;
        let attach_delay = args.float("attach-delay", 0.0)?;
        args.finish()?;
        Ok(Self {
            pid,
            wait,
            timeout,
            delay_ms,
            min_remotes,
            dry_run,
            out,
            poll,
            attach_delay,
        })
    }
}

fn build_source(private_exe: &Path, options: &Options) -> Result<String> {
    let path_json = serde_json::to_string(&private_exe.to_string_lossy().into_owned())?;
    let mut heads = Map::new();
    for (va, head) in CRITICAL_HEADS {
        heads.insert(va.to_string(), Value::String((*head).to_owned()));
    }
    let heads_json = serde_json::to_string(&Value::Object(heads))?;
    Ok(format!(
        "{}\n{}\n",
        include_str!("../js/prelude.js"),
        include_str!("../js/remote-render-shim.js")
    )
    .replace("%EXPECTED_PATH%", &path_json)
    .replace("%CRITICAL_HEADS%", &heads_json)
    .replace("%DRY_RUN%", if options.dry_run { "true" } else { "false" })
    .replace("%DELAY_MS%", &options.delay_ms.to_string())
    .replace("%MIN_REMOTES%", &options.min_remotes.to_string()))
}

#[derive(Debug, Default)]
struct Counters {
    events: u64,
    facets: u64,
    patches: u64,
    dry_runs: u64,
    skipped: u64,
    list_count: Option<Value>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

fn json_display(value: Option<&Value>) -> String {
    match value {
        None | Some(Value::Null) => "None".to_owned(),
        Some(Value::Bool(true)) => "True".to_owned(),
        Some(Value::Bool(false)) => "False".to_owned(),
        Some(Value::String(text)) => text.clone(),
        Some(value) => value.to_string(),
    }
}

fn open_append(path: &Path) -> Result<File> {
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

fn write_line(file: &mut File, value: &Value) -> Result<()> {
    writeln!(file, "{}", serde_json::to_string(value)?)
        .map_err(|e| Error::new(format!("cannot write jsonl: {e}")))?;
    file.flush()
        .map_err(|e| Error::new(format!("cannot flush jsonl: {e}")))
}

fn handle_event(event: &Value, file: &mut File, counters: &mut Counters) -> Result<()> {
    if let Some(error) = event.get("probe_script_error").and_then(Value::as_str) {
        let text: String = error.chars().take(700).collect();
        let record = json!({ "ev": "script-error", "t": now_ms(), "error": text });
        write_line(file, &record)?;
        println!("[shim] script error: {text}");
        return Ok(());
    }
    let Some(object) = event.as_object() else {
        return Ok(());
    };
    let mut payload = object.clone();
    payload
        .entry("recv_ms".to_owned())
        .or_insert_with(|| json!(now_ms()));
    counters.events += 1;
    let ev = payload
        .get("ev")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    write_line(file, &Value::Object(payload.clone()))?;
    match ev.as_str() {
        "facet_seen" => counters.facets += 1,
        "shim_patch" => counters.patches += 1,
        "shim_dry_run" => counters.dry_runs += 1,
        "shim_skip" => counters.skipped += 1,
        "render_list" => counters.list_count = payload.get("count").cloned(),
        _ => {}
    }
    if matches!(
        ev.as_str(),
        "ready"
            | "error"
            | "va-mismatch"
            | "hook-error"
            | "remote_handles"
            | "remote_ready"
            | "shim_patch"
            | "shim_dry_run"
            | "shim_skip"
            | "render_ctx"
            | "render_list"
            | "shim_error"
    ) {
        let text = serde_json::to_string(&payload)?;
        let shown: String = text.chars().take(900).collect();
        println!("[shim] {ev}: {shown}");
    } else if ev == "shim_status" {
        println!(
            "[shim] status remotes={} ready={} patched={} dry_run={} skipped={} list={}",
            json_display(payload.get("remoteFacets")),
            json_display(payload.get("ready")),
            json_display(payload.get("patched")),
            json_display(payload.get("dryRun")),
            json_display(payload.get("skipped")),
            json_display(payload.get("listCount")),
        );
    }
    Ok(())
}

fn resolve_out(options: &Options) -> Result<PathBuf> {
    if let Some(path) = &options.out {
        return Ok(path.clone());
    }
    if let Ok(text) = env::var("AZOTH_SHIM_OUT")
        && !text.is_empty()
    {
        return Ok(PathBuf::from(text));
    }
    probe::shim_log()
}

pub(crate) fn run(args: &mut Args) -> Result<()> {
    let options = Options::parse(args)?;
    let private_exe = probe::private_executable()?;
    let out_path = resolve_out(&options)?;
    let source = build_source(&private_exe, &options)?;
    let mut client = probe::attach(
        &source,
        &AttachOptions {
            build: PRIVATE_BUILD_SHA256,
            probe: PROBE,
            pid: options.pid,
            wait: Duration::from_secs(options.wait),
            attach_delay: Duration::from_secs_f64(options.attach_delay.max(0.0)),
        },
    )?;
    let mut file = open_append(&out_path)?;
    println!(
        "[shim] attached pid={} exe={} dry_run={} out={}",
        client.pid(),
        private_exe.display(),
        if options.dry_run { "True" } else { "False" },
        out_path.display()
    );
    let mut counters = Counters::default();
    let mut outcome = Ok(());
    let deadline = Instant::now() + Duration::from_secs(options.timeout);
    loop {
        for event in agent::take_events() {
            if let Err(error) = handle_event(&event, &mut file, &mut counters) {
                outcome = Err(error);
                break;
            }
        }
        if outcome.is_err() || client.is_detached() {
            break;
        }
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        let wait = deadline
            .saturating_duration_since(now)
            .min(Duration::from_secs_f64(options.poll.max(0.0)));
        if wait.is_zero() {
            thread::yield_now();
        } else {
            thread::sleep(wait);
        }
    }
    if outcome.is_ok() {
        for event in agent::take_events() {
            if let Err(error) = handle_event(&event, &mut file, &mut counters) {
                outcome = Err(error);
                break;
            }
        }
    }
    if !client.is_detached()
        && let Err(error) = client.shutdown(ShutdownMode::Kill)
    {
        println!("[shim] shutdown error: {error}");
    }
    drop(file);
    println!(
        "[shim] summary: events={} facets={} patches={} dry_runs={} skipped={} list_count={}",
        counters.events,
        counters.facets,
        counters.patches,
        counters.dry_runs,
        counters.skipped,
        json_display(counters.list_count.as_ref())
    );
    println!("[shim] detached");
    outcome
}

#[cfg(test)]
#[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
mod tests {
    use super::*;

    fn parse(line: &str) -> Result<Options> {
        let mut args = Args::parse(
            line.split(' ')
                .filter(|word| !word.is_empty())
                .map(str::to_owned),
            &["dry-run"],
        )?;
        Options::parse(&mut args)
    }

    #[test]
    fn parses_shim_options_and_defaults() -> Result<()> {
        let options = parse(
            "--wait 5 --timeout 9 --delay-ms 10 --min-remotes 2 --dry-run --out x.jsonl --poll 0.5 --attach-delay 1.5 --pid 4",
        )?;
        assert_eq!(options.pid, Some(4));
        assert_eq!(options.wait, 5);
        assert_eq!(options.timeout, 9);
        assert_eq!(options.delay_ms, 10);
        assert_eq!(options.min_remotes, 2);
        assert!(options.dry_run);
        assert_eq!(options.out, Some(PathBuf::from("x.jsonl")));
        assert_eq!(options.poll, 0.5);
        assert_eq!(options.attach_delay, 1.5);
        let defaults = parse("")?;
        assert_eq!(defaults.wait, 180);
        assert_eq!(defaults.timeout, 120);
        assert_eq!(defaults.delay_ms, 5000);
        assert_eq!(defaults.min_remotes, 1);
        assert!(!defaults.dry_run);
        assert!(parse("--wait nope").is_err());
        Ok(())
    }

    #[test]
    fn fills_every_template_placeholder() -> Result<()> {
        let options = parse("--dry-run --delay-ms 250 --min-remotes 3")?;
        let source = build_source(
            Path::new("D:/Games/New World Private/runtime/Bin64/NewWorld.exe"),
            &options,
        )?;
        for placeholder in [
            "%EXPECTED_PATH%",
            "%CRITICAL_HEADS%",
            "%DRY_RUN%",
            "%DELAY_MS%",
            "%MIN_REMOTES%",
        ] {
            assert!(!source.contains(placeholder), "{placeholder}");
        }
        assert!(source.contains("NewWorld.exe"));
        assert!(source.contains(&format!("\"{}\"", 0x0001_4167_c3a0_u64)));
        assert!(source.contains("const DRY_RUN = true;"));
        assert!(source.contains("const DELAY_MS = 250;"));
        assert!(source.contains("const MIN_REMOTES = 3;"));
        Ok(())
    }

    #[test]
    fn counts_events_and_formats_fields() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("everfall-shim-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(|e| Error::new(e.to_string()))?;
        let path = dir.join("shim.jsonl");
        let mut file = open_append(&path)?;
        let mut counters = Counters::default();
        handle_event(&json!({"ev": "facet_seen"}), &mut file, &mut counters)?;
        handle_event(&json!({"ev": "shim_patch"}), &mut file, &mut counters)?;
        handle_event(&json!({"ev": "shim_skip"}), &mut file, &mut counters)?;
        handle_event(
            &json!({"ev": "render_list", "count": 11}),
            &mut file,
            &mut counters,
        )?;
        assert_eq!(counters.events, 4);
        assert_eq!(counters.facets, 1);
        assert_eq!(counters.patches, 1);
        assert_eq!(counters.skipped, 1);
        assert_eq!(json_display(counters.list_count.as_ref()), "11");
        assert_eq!(json_display(None), "None");
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}
