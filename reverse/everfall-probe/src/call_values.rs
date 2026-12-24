//! What do these functions return, for each object they are called on?

use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::args::{Args, parse_hex_va, parse_pid};
use crate::error::{Error, Result, write};
use crate::pe::Pe;
use crate::probe::{self, AttachOptions, PRIVATE_BUILD_SHA256, ShutdownMode};

const PROBE: &str = "frida-call-values";
const DEFAULT_SECONDS: f64 = 5.0;

#[derive(Debug, Clone, PartialEq)]
struct Options {
    /// Each function with the number of the argument that holds the object.
    targets: Vec<(u64, u8)>,
    fields: Vec<Value>,
    pid: Option<u32>,
    seconds: f64,
    /// Also read the fields once in every interval, to see how they change.
    every: Option<Duration>,
    out: Option<PathBuf>,
}

/// `0x140cdbf90@1` groups by the second argument; without `@` it is the first.
fn parse_target(text: &str) -> Result<(u64, u8)> {
    let (va, argument) = text.split_once('@').unwrap_or((text, "0"));
    let argument = argument
        .parse()
        .ok()
        .filter(|number| *number < 4)
        .ok_or_else(|| Error::new(format!("{text}: the argument must be 0 to 3")))?;
    Ok((parse_hex_va(va)?, argument))
}

/// `1cd3:1` is one byte at object+0x1cd3; `8>20` follows the pointer at +8, then reads +0x20.
fn parse_field(text: &str) -> Result<Value> {
    let (path, size) = text.split_once(':').unwrap_or((text, "8"));
    if !matches!(size, "1" | "2" | "4" | "8") {
        return Err(Error::new(format!("{text}: the size must be 1, 2, 4 or 8")));
    }
    let path = path
        .split('>')
        .map(parse_hex_va)
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({"name": text, "path": path, "size": size.parse::<u32>().unwrap_or(8)}))
}

/// Milliseconds between two samples. Below 20 the reads would crowd the game's own thread.
fn parse_interval(text: &str) -> Result<Duration> {
    text.parse()
        .ok()
        .filter(|ms| *ms >= 20)
        .map(Duration::from_millis)
        .ok_or_else(|| Error::new(format!("--every {text}: give 20 or more milliseconds")))
}

impl Options {
    fn parse(args: &mut Args) -> Result<Self> {
        let targets = args
            .rest_words()
            .iter()
            .map(|text| parse_target(text))
            .collect::<Result<Vec<_>>>()?;
        if targets.is_empty() {
            return Err(Error::new(
                "name at least one function start in hexadecimal",
            ));
        }
        let fields = match args.option("fields")? {
            Some(text) => text.split(',').map(parse_field).collect::<Result<_>>()?,
            None => Vec::new(),
        };
        let pid = args
            .option("pid")?
            .map(|text| parse_pid(&text))
            .transpose()?;
        let seconds = args.float("seconds", DEFAULT_SECONDS)?;
        let every = match args.option("every")? {
            Some(text) => Some(parse_interval(&text)?),
            None => None,
        };
        let out = args.option("out")?.map(PathBuf::from);
        args.finish()?;
        Ok(Self {
            targets,
            fields,
            pid,
            seconds,
            every,
            out,
        })
    }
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
        include_str!("../js/call-values.js")
    );
    let exe = Pe::open(&probe::private_executable()?)?;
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
    let mut functions = Value::Null;
    let mut samples = Vec::new();
    let body = (|| -> Result<()> {
        for (va, argument) in &options.targets {
            let expected = crate::bytes::hex(exe.read_va(*va, 8));
            client.call(
                "hook",
                &json!([format!("0x{va:x}"), expected, argument]),
                Duration::from_secs(10),
            )?;
        }
        let window = Duration::from_secs_f64(options.seconds.max(0.0));
        match options.every {
            None => thread::sleep(window),
            Some(every) => {
                let started = Instant::now();
                while started.elapsed() < window {
                    thread::sleep(every);
                    let read =
                        client.call("sample", &json!([options.fields]), Duration::from_secs(10))?;
                    samples.push(json!({"unix_ms": read[0], "objects": read[1]}));
                }
            }
        }
        functions = client.call("report", &json!([options.fields]), Duration::from_secs(10))?;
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
        "functions": functions,
        "samples": samples,
        "client_lost": lost,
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

    #[test]
    fn a_field_is_a_path_of_offsets_and_a_size() -> Result<()> {
        assert_eq!(
            parse_field("1cd3:1")?,
            json!({"name": "1cd3:1", "path": [0x1cd3], "size": 1})
        );
        assert_eq!(
            parse_field("8>20")?,
            json!({"name": "8>20", "path": [8, 0x20], "size": 8})
        );
        assert_eq!(parse_interval("100")?, Duration::from_millis(100));
        assert!(parse_interval("5").is_err());
        assert!(parse_field("8:3").is_err());
        assert!(parse_field("x").is_err());
        assert_eq!(parse_target("0x140cdbf90@1")?, (0x1_40cd_bf90, 1));
        assert_eq!(parse_target("140cdbf90")?, (0x1_40cd_bf90, 0));
        assert!(parse_target("140cdbf90@4").is_err());
        Ok(())
    }
}
