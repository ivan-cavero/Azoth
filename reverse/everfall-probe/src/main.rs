//! Attach Frida probes to the private New World client.
//!
//! One program, one JavaScript file per probe, and one shared security and shutdown module.

mod actor_slots;
mod agent;
mod args;
#[path = "../../everfall-re/src/bytes.rs"]
#[expect(dead_code, reason = "shared with everfall-re, which uses the rest")]
mod bytes;
mod call_rate;
mod call_values;
#[path = "../../everfall-re/src/error.rs"]
mod error;
mod frida_ffi;
mod input_timeline;
#[path = "../../everfall-re/src/paths.rs"]
#[expect(dead_code, reason = "shared with everfall-re, which uses the rest")]
mod paths;
#[path = "../../everfall-re/src/pe.rs"]
#[expect(dead_code, reason = "shared with everfall-re, which uses the rest")]
mod pe;
mod probe;
mod render_shim;
mod unmarshal;
mod watch_write;

use std::process::ExitCode;

use crate::args::Args;
use crate::error::{Error, Result};

const HELP: &str = "\
everfall-probe <command> [options]

  call-rate [VA ...] [--pid PID] [--seconds 10] [--out FILE]
      Calls per second at each address
  actor-slots [--seconds 30] [--every 200] [--stop-file FILE] [--pid PID] [--out FILE]
      Read-only: remote-actor slots and the stop/GDE removal/record handlers
  unmarshal [--pid PID] [--timeout 600] [--out FILE]
      Shapes of the messages the client unmarshals
  remote-render-shim [--pid PID] [--wait 180] [--timeout 120] [--delay-ms 5000]
                     [--min-remotes 1] [--dry-run] [--out FILE] [--poll 1.0]
                     [--attach-delay 0.0]
      Make remote players visible; writes client memory unless --dry-run
  call-values VA[@ARG]... [--fields 1cd3:1,8>20] [--seconds 5] [--every MS] [--pid PID] [--out FILE]
      What the functions return and those fields hold, for each object
  input-timeline [--seconds 30] [--pid PID] [--out FILE]
      Each input frame with the player's real place, heading and animation
  watch-write (--target local|remote | --address HEX) [--offset 0x240]
              [--size 4] [--seconds 8] [--hits 8] [--pid PID] [--out FILE]
      Report writes to one word with hardware watchpoints and short stacks

The client address is --pid, then EVERFALL_CLIENT_PID, then the only NewWorld.exe
running. The probe refuses to attach unless Easy Anti-Cheat is stopped, the
executable is the private copy, and its SHA-256 is the build its VAs belong to.
Set the client manager variable EFM_AGENT and start probes through efm probe.";

fn main() -> ExitCode {
    let mut args = match Args::parse(std::env::args().skip(1), &["dry-run"]) {
        Ok(args) => args,
        Err(error) => return fail(&error),
    };
    let command = args.word();
    if matches!(command.as_deref(), None | Some("help")) {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    match run(command.as_deref().unwrap_or_default(), &mut args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => fail(&error),
    }
}

fn fail(error: &Error) -> ExitCode {
    eprintln!("everfall-probe: {error}");
    ExitCode::FAILURE
}

fn run(command: &str, args: &mut Args) -> Result<()> {
    match command {
        "actor-slots" => actor_slots::run(args),
        "call-rate" => call_rate::run(args),
        "call-values" => call_values::run(args),
        "input-timeline" => input_timeline::run(args),
        "unmarshal" => unmarshal::run(args),
        "remote-render-shim" => render_shim::run(args),
        "watch-write" => watch_write::run(args),
        other => Err(Error::new(format!("unknown command {other}\n\n{HELP}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_an_unknown_command() {
        let mut args = Args::parse(std::iter::empty::<String>(), &["dry-run"]).expect("parses");
        assert!(run("nope", &mut args).is_err());
    }
}
