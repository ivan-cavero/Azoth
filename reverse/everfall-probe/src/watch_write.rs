//! Watch writes to one word in client memory with Frida hardware watchpoints.

use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::args::{Args, parse_hex_va, parse_pid};
use crate::error::{Error, Result, write};
use crate::pe::Pe;
use crate::probe::{self, AttachOptions, PRIVATE_BUILD_SHA256, ShutdownMode};

const PROBE: &str = "frida-watch-write";
const RENDER_GATE_VA: u64 = 0x0001_46ba_39e0;
const DEFAULT_OFFSET: u64 = 0x240;
const DEFAULT_SECONDS: f64 = 8.0;
const DEFAULT_HITS: u64 = 8;
const POLL: Duration = Duration::from_millis(150);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Target {
    Local,
    Remote,
    Address(u64),
}

#[derive(Debug, Clone, PartialEq)]
struct Options {
    target: Target,
    offset: u64,
    size: u32,
    seconds: f64,
    hits: u64,
    pid: Option<u32>,
    out: Option<PathBuf>,
}

impl Options {
    fn parse(args: &mut Args) -> Result<Self> {
        let target_name = args.option("target")?;
        let address = args
            .option("address")?
            .map(|text| parse_hex_va(&text))
            .transpose()?;
        let target = match (target_name.as_deref(), address) {
            (Some("local"), None) => Target::Local,
            (Some("remote"), None) => Target::Remote,
            (Some("local" | "remote"), Some(_)) => {
                return Err(Error::new("give either --target or --address, not both"));
            }
            (Some(other), _) => {
                return Err(Error::new(format!(
                    "--target must be local or remote, not {other}"
                )));
            }
            (None, Some(address)) => Target::Address(address),
            (None, None) => return Err(Error::new("name --target local|remote or --address")),
        };
        let offset = match args.option("offset")? {
            Some(text) => parse_hex_va(&text)?,
            // An address given by hand is already the word to watch.
            None if matches!(target, Target::Address(_)) => 0,
            None => DEFAULT_OFFSET,
        };
        let size = u32::try_from(args.number("size", 4)?)
            .map_err(|_| Error::new("--size is too large"))?;
        if !matches!(size, 1 | 2 | 4 | 8) {
            return Err(Error::new("--size must be 1, 2, 4 or 8"));
        }
        let seconds = args.float("seconds", DEFAULT_SECONDS)?;
        let hits = args.number("hits", DEFAULT_HITS)?;
        if hits == 0 {
            return Err(Error::new("--hits must be at least 1"));
        }
        let pid = args
            .option("pid")?
            .map(|text| parse_pid(&text))
            .transpose()?;
        let out = args.option("out")?.map(PathBuf::from);
        args.finish()?;
        Ok(Self {
            target,
            offset,
            size,
            seconds,
            hits,
            pid,
            out,
        })
    }
}

fn resolve_target(client: &mut probe::Probe, options: &Options) -> Result<Value> {
    match &options.target {
        Target::Address(address) => Ok(json!({
            "found": true,
            "kind": "address",
            "address": format!("{address:#x}"),
        })),
        Target::Local | Target::Remote => {
            let name = if options.target == Target::Local {
                "local"
            } else {
                "remote"
            };
            let deadline =
                Instant::now() + Duration::from_secs(if name == "remote" { 20 } else { 10 });
            loop {
                let found = client.call("resolve", &json!([name]), Duration::from_secs(120))?;
                if found.get("found").and_then(Value::as_bool) == Some(true) {
                    return Ok(found);
                }
                if client.is_detached() {
                    return Err(Error::new("client detached while resolving target"));
                }
                if Instant::now() >= deadline {
                    return Err(Error::new(format!(
                        "{name} body was not found: {}",
                        serde_json::to_string(&found)?
                    )));
                }
                thread::sleep(Duration::from_millis(150));
            }
        }
    }
}

fn watched_address(resolved: &Value, offset: u64) -> Result<u64> {
    let address = resolved
        .get("address")
        .or_else(|| resolved.get("helper"))
        .and_then(Value::as_str)
        .ok_or_else(|| Error::new("resolved target has no address or helper"))?;
    let base = parse_hex_va(address)?;
    base.checked_add(offset)
        .ok_or_else(|| Error::new("watched address overflow"))
}

pub(crate) fn run(args: &mut Args) -> Result<()> {
    let options = Options::parse(args)?;
    let exe_path = probe::private_executable()?;
    let pe = Pe::open(&exe_path)?;
    let gate_head = crate::bytes::hex(pe.read_va(RENDER_GATE_VA, 8));
    let source = format!(
        "{}\n{}\n",
        include_str!("../js/prelude.js"),
        include_str!("../js/watch-write.js")
    );
    let out = match &options.out {
        Some(path) => path.clone(),
        None => probe::probe_capture(&format!("{PROBE}.json"))?,
    };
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
    let mut resolved = Value::Null;
    let mut report = Value::Null;
    let body = (|| -> Result<()> {
        let init = client.call(
            "init",
            &json!([{
                "path": exe_path.to_string_lossy().into_owned(),
                "render_gate_head": gate_head,
            }]),
            Duration::from_secs(10),
        )?;
        resolved = resolve_target(&mut client, &options)?;
        let address = watched_address(&resolved, options.offset)?;
        let armed = client.call(
            "arm",
            &json!([{
                "address": format!("{address:#x}"),
                "size": options.size,
                "hits": options.hits,
            }]),
            Duration::from_secs(10),
        )?;
        let started = Instant::now();
        let deadline = started + Duration::from_secs_f64(options.seconds.max(0.0));
        loop {
            let status = client.call("status", &json!([]), Duration::from_secs(10))?;
            if status.get("stopped").and_then(Value::as_bool) == Some(true) {
                break;
            }
            if client.is_detached() {
                break;
            }
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            thread::sleep(deadline.saturating_duration_since(now).min(POLL));
        }
        let final_report = client.call("disarm", &json!([]), Duration::from_secs(20))?;
        report = json!({
            "init": init,
            "armed": armed,
            "watch": final_report,
            "stopped_early": Instant::now() < deadline,
        });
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
        "size": options.size,
        "offset": format!("{:#x}", options.offset),
        "hits_requested": options.hits,
        "seconds": options.seconds,
        "target": resolved,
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
    fn parses_local_remote_and_address_fields() -> Result<()> {
        let local =
            parse("--target local --offset 0x240 --seconds 2.5 --hits 3 --size 4 --out w.json")?;
        assert_eq!(local.target, Target::Local);
        assert_eq!(local.offset, 0x240);
        assert_eq!(local.size, 4);
        assert_eq!(local.seconds, 2.5);
        assert_eq!(local.hits, 3);
        assert_eq!(local.out, Some(PathBuf::from("w.json")));
        let remote = parse("--target remote")?;
        assert_eq!(remote.target, Target::Remote);
        assert_eq!(remote.offset, DEFAULT_OFFSET);
        assert_eq!(remote.size, 4);
        assert_eq!(remote.hits, DEFAULT_HITS);
        assert_eq!(remote.seconds, DEFAULT_SECONDS);
        let direct = parse("--address 0x7ff612345678 --offset 0x240")?;
        assert_eq!(direct.target, Target::Address(0x0000_7ff6_1234_5678));
        assert_eq!(direct.offset, 0x240);
        assert_eq!(parse("--address 0x7ff612345678")?.offset, 0);
        Ok(())
    }

    #[test]
    fn refuses_bad_combinations_and_boundaries() -> Result<()> {
        assert!(parse("").is_err());
        assert!(parse("--target both").is_err());
        assert!(parse("--target local --address 0x10").is_err());
        assert!(parse("--target local --size 3").is_err());
        assert!(parse("--target local --hits 0").is_err());
        let resolved = json!({"found": true, "helper": "0x200000000240"});
        assert_eq!(watched_address(&resolved, 0x240)?, 0x2000_0000_0480);
        assert!(watched_address(&json!({"found": true}), 0).is_err());
        assert!(watched_address(&json!({"helper": "0xfffffffffffffff0"}), 0x20).is_err());
        Ok(())
    }
}
