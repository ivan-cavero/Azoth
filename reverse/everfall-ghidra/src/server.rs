//! One Ghidra that stays open. Opening the project costs far more than
//! decompiling a function, so requests go to it through files in a folder.

use std::fs;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::error::{Error, Result, read, write};
use crate::ghidra::{Ghidra, cannot, tail};
use crate::process;
use crate::targets::Range;

const POLL: Duration = Duration::from_millis(100);
/// Asking Windows for a process starts another one, so it is asked less.
const ALIVE_POLL: Duration = Duration::from_secs(5);

fn queue(work: &Path) -> PathBuf {
    work.join("decomp-queue")
}

fn log(work: &Path) -> PathBuf {
    work.join("decomp-server.log")
}

/// The server's process, when it is alive.
pub(crate) fn pid(work: &Path) -> Result<Option<u32>> {
    process::recorded(&queue(work).join("server.pid"))
}

pub(crate) fn serve(ghidra: &Ghidra) -> Result<()> {
    let work = ghidra.work();
    if let Some(pid) = pid(work)? {
        println!("already open, process {pid}");
        return Ok(());
    }
    ghidra.need_project()?;
    ghidra.compile("DecompileTargets")?;
    let queue = queue(work);
    // Files of a server that was killed would answer for this one.
    if queue.is_dir() {
        fs::remove_dir_all(&queue).map_err(|e| cannot("empty", &queue, &e))?;
    }
    fs::create_dir_all(&queue).map_err(|e| cannot("create", &queue, &e))?;
    let mut child = ghidra
        .command("DecompileTargets", &log(work))?
        .env("DECOMP_SERVE", "1")
        .env("DECOMP_QUEUE", &queue)
        .spawn()
        .map_err(|e| Error::new(format!("cannot start Ghidra: {e}")))?;
    write(&queue.join("server.pid"), child.id().to_string().as_bytes())?;
    println!(
        "opening Ghidra, process {}, log {}",
        child.id(),
        log(work).display()
    );
    let ended = child
        .wait()
        .map_err(|e| Error::new(format!("cannot watch Ghidra: {e}")));
    let _ = fs::remove_file(queue.join("server.pid"));
    ended?;
    if queue.join("stop").exists() {
        println!("closed");
        Ok(())
    } else {
        Err(died(work))
    }
}

pub(crate) fn stop(work: &Path) -> Result<()> {
    if let Some(pid) = pid(work)? {
        write(&queue(work).join("stop"), b"stop\n")?;
        println!("asked process {pid} to close");
    } else {
        println!("no Ghidra is open");
    }
    Ok(())
}

fn died(work: &Path) -> Error {
    let text = read(&log(work)).unwrap_or_default();
    Error::new(format!(
        "the open Ghidra ended:\n{}",
        tail(&String::from_utf8_lossy(&text), 12)
    ))
}

/// Has the open Ghidra decompile `ranges` into `out`.
pub(crate) fn request(work: &Path, ranges: &[Range], out: &Path, timeout: Duration) -> Result<()> {
    let queue = queue(work);
    let started = Instant::now();
    let mut asked = Instant::now();
    let mut wait_until = |ready: &dyn Fn() -> bool, what: &str| -> Result<()> {
        while !ready() {
            if started.elapsed() >= timeout {
                return Err(Error::new(format!(
                    "{what} took more than {} s",
                    timeout.as_secs()
                )));
            }
            if asked.elapsed() >= ALIVE_POLL {
                if pid(work)?.is_none() {
                    return Err(died(work));
                }
                asked = Instant::now();
            }
            sleep(POLL);
        }
        Ok(())
    };
    let file = |name: &str| queue.join(name);
    wait_until(&|| file("ready").exists(), "opening Ghidra")?;
    wait_until(
        &|| !file("request.txt").exists() && !file("request.txt.busy").exists(),
        "the previous request",
    )?;

    let done = file("request.done");
    if done.exists() {
        fs::remove_file(&done).map_err(|e| cannot("delete", &done, &e))?;
    }
    write(out, b"")?;
    // Renamed when complete, so the server never reads half a request.
    let draft = file("request.txt.tmp");
    write(&draft, request_text(ranges, out).as_bytes())?;
    fs::rename(&draft, file("request.txt")).map_err(|e| cannot("rename", &draft, &e))?;

    let answer = || fs::read_to_string(&done).unwrap_or_default();
    wait_until(&|| !answer().trim().is_empty(), "the request")?;
    match answer().trim() {
        "ok" => Ok(()),
        problem => Err(Error::new(format!("Ghidra answered: {problem}"))),
    }
}

fn request_text(ranges: &[Range], out: &Path) -> String {
    let mut text = format!("out={}\n", out.display());
    for range in ranges {
        text.push_str(&range.to_string());
        text.push('\n');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_names_the_output_and_one_range_per_line() {
        let ranges = [Range { start: 16, end: 32 }, Range { start: 32, end: 48 }];
        let text = request_text(&ranges, Path::new("a.c"));
        assert_eq!(text, "out=a.c\n10-20\n20-30\n");
    }

    #[test]
    fn no_folder_means_no_server() {
        let absent = std::env::temp_dir().join("everfall-ghidra-no-such-folder");
        assert!(pid(&absent).is_ok_and(|found| found.is_none()));
    }
}
