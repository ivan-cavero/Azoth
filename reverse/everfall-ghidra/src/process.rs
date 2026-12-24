//! Start, watch and stop the Windows processes that Ghidra runs in.

use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::error::{Error, Result};

/// Waits for the process, or ends it and its children when `timeout` passes.
pub(crate) fn wait(child: &mut Child, timeout: Duration) -> Result<()> {
    let started = Instant::now();
    loop {
        let ended = child
            .try_wait()
            .map_err(|e| Error::new(format!("cannot watch Ghidra: {e}")))?;
        if ended.is_some() {
            return Ok(());
        }
        if started.elapsed() >= timeout {
            // Ghidra is a Java child of cmd.exe, so the whole tree has to go.
            let pid = child.id().to_string();
            let _ = quiet("taskkill", &["/T", "/F", "/PID", &pid]).status();
            let _ = child.wait();
            return Err(Error::new(format!(
                "Ghidra did not finish in {} s",
                timeout.as_secs()
            )));
        }
        sleep(Duration::from_millis(200));
    }
}

/// Whether `pid` is still the `cmd.exe` that holds a Ghidra. Windows reuses
/// numbers, so the program is checked too.
pub(crate) fn is_ghidra(pid: u32) -> Result<bool> {
    let filter = format!("PID eq {pid}");
    let output = quiet("tasklist", &["/NH", "/FO", "CSV", "/FI", &filter])
        .stdout(Stdio::piped())
        .output()
        .map_err(|e| Error::new(format!("cannot list processes: {e}")))?;
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(text.contains(&format!("\"cmd.exe\",\"{pid}\"")))
}

/// The PID in a file, when that process is alive.
pub(crate) fn recorded(file: &Path) -> Result<Option<u32>> {
    let Ok(text) = std::fs::read_to_string(file) else {
        return Ok(None);
    };
    let Ok(pid) = text.trim().parse() else {
        return Ok(None);
    };
    Ok(is_ghidra(pid)?.then_some(pid))
}

fn quiet(program: &str, args: &[&str]) -> Command {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

#[cfg(test)]
#[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
mod tests {
    use super::*;

    #[test]
    fn a_process_that_takes_too_long_is_ended() -> Result<()> {
        let mut child = quiet("cmd", &["/d", "/c", "ping -n 30 127.0.0.1"])
            .spawn()
            .map_err(|e| Error::new(e.to_string()))?;
        let pid = child.id();
        assert!(is_ghidra(pid)?);
        assert!(wait(&mut child, Duration::from_millis(300)).is_err());
        assert!(!is_ghidra(pid)?);
        Ok(())
    }
}
