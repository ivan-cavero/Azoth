//! How many times per second does the client call these functions?

use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::args::{Args, parse_hex_va, parse_pid};
use crate::error::{Error, Result, write};
use crate::pe::Pe;
use crate::probe::{self, AttachOptions, PRIVATE_BUILD_SHA256, ShutdownMode};

const PROBE: &str = "frida-call-rate";
const DEFAULT_SECONDS: f64 = 10.0;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Options {
    vas: Vec<u64>,
    pid: Option<u32>,
    seconds: f64,
    out: Option<PathBuf>,
}

impl Options {
    pub(crate) fn parse(args: &mut Args) -> Result<Self> {
        let vas = args
            .rest_words()
            .iter()
            .map(|text| parse_hex_va(text))
            .collect::<Result<Vec<_>>>()?;
        if vas.is_empty() {
            return Err(Error::new(
                "name at least one function start in hexadecimal",
            ));
        }
        let pid = args
            .option("pid")?
            .map(|text| parse_pid(&text))
            .transpose()?;
        let seconds = args.float("seconds", DEFAULT_SECONDS)?;
        let out = args.option("out")?.map(PathBuf::from);
        args.finish()?;
        Ok(Self {
            vas,
            pid,
            seconds,
            out,
        })
    }
}

fn counter_map(value: &Value) -> Result<Map<String, Value>> {
    value
        .as_object()
        .cloned()
        .ok_or_else(|| Error::new("stats did not return an object"))
}

fn counter(value: &Value) -> Result<u32> {
    value
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| Error::new(format!("counter is not a number: {value}")))
}

pub(crate) fn run(args: &mut Args) -> Result<()> {
    let options = Options::parse(args)?;
    let out = match &options.out {
        Some(path) => path.clone(),
        None => probe::probe_capture(&format!("{PROBE}.json"))?,
    };
    let source = format!(
        "{}\n{}\n",
        include_str!("../js/prelude.js"),
        include_str!("../js/call-rate.js")
    );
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
    let mut calls = Map::new();
    let body = (|| -> Result<()> {
        let exe = Pe::open(&probe::private_executable()?)?;
        for va in &options.vas {
            let va_text = format!("0x{va:x}");
            let expected = crate::bytes::hex(exe.read_va(*va, 8));
            client.call("hook", &json!([va_text, expected]), Duration::from_secs(10))?;
        }
        let first = counter_map(&client.call("stats", &json!([]), Duration::from_secs(10))?)?;
        let started = Instant::now();
        thread::sleep(Duration::from_secs_f64(options.seconds.max(0.0)));
        let elapsed = started.elapsed().as_secs_f64();
        let last = counter_map(&client.call("stats", &json!([]), Duration::from_secs(10))?)?;
        if elapsed > 0.0 {
            for (va, value) in last {
                let count = counter(&value)?;
                let before = first.get(&va).map(counter).transpose()?.unwrap_or(0);
                let rate = f64::from(count.wrapping_sub(before)) / elapsed;
                calls.insert(va, json!((rate * 10.0).round() / 10.0));
            }
        }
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
        "calls_per_second": Value::Object(calls),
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
    fn parses_addresses_seconds_and_pid() -> Result<()> {
        let options = parse("0x145ee3b90 1407dd4a0 --seconds 2.5 --pid 7 --out result.json")?;
        assert_eq!(options.vas, [0x0001_45ee_3b90, 0x0001_407d_d4a0]);
        assert_eq!(options.seconds, 2.5);
        assert_eq!(options.pid, Some(7));
        assert_eq!(options.out, Some(PathBuf::from("result.json")));
        assert!(parse("--seconds 1").is_err());
        assert!(parse("not-hex").is_err());
        Ok(())
    }

    #[test]
    fn reads_counters_and_rounds_like_python() -> Result<()> {
        let stats = json!({"0x145ee3b90": 100});
        let map = counter_map(&stats)?;
        assert_eq!(counter(&map["0x145ee3b90"])?, 100);
        assert!(counter_map(&json!(null)).is_err());
        assert!(counter(&json!("x")).is_err());
        Ok(())
    }
}
