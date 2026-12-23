//! `efm probe`: runs a measuring program against one client and keeps the client reserved for
//! as long as it runs. The program is never killed once it has run: ending a Frida host abruptly
//! unloads its agent and can crash the game.
use crate::{
    client::{self, Result, Slot},
    control::{self, Probe},
};
use std::{
    os::windows::{
        io::{FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    path::Path,
    process::{Child, Command},
};
use windows::Win32::System::{
    Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
    },
    Threading::{CREATE_SUSPENDED, OpenThread, ResumeThread, THREAD_SUSPEND_RESUME},
};

/// The script's file name, or the program's when no argument looks like a script.
fn label(program: &str, args: &[&str]) -> String {
    let script = args.iter().find(|arg| {
        Path::new(arg).extension().is_some_and(|extension| {
            ["py", "js", "ts", "ps1", "cmd", "bat"]
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
    });
    let named = script.copied().unwrap_or(program);
    let name = Path::new(named).file_name().and_then(|n| n.to_str());
    name.unwrap_or(named).chars().take(40).collect()
}

/// Returns the program's exit code.
pub(crate) fn run(slot: Slot, program: &str, args: &[&str]) -> Result<i32> {
    client::no_anti_cheat()?;
    let target = client::pid(slot)?;
    let label = label(program, args);
    control::acquire(slot, Some(&format!("Probe {label}")), 0)?;
    if let Some(running) = control::probe(slot) {
        return Err(control::probe_running(slot, &running).into());
    }
    let me = control::agent();
    let line = std::iter::once(program)
        .chain(args.iter().copied())
        .collect::<Vec<_>>()
        .join(" ");
    let mut command = Command::new(program);
    command
        .args(args)
        .env("EVERFALL_CLIENT_PID", target.to_string());
    let started = spawn_recorded(&mut command, label, |probe| {
        control::attach(slot, probe.clone())?;
        control::log(
            slot,
            &format!("{me}: probe started on client PID {target}: {line}"),
        )
    });
    let (mut child, probe) = match started {
        Ok(started) => started,
        Err(e) => {
            // Nothing ran; what is left is the usual reservation.
            let _ = control::acquire(slot, None, 0);
            return Err(e);
        }
    };
    // An error here leaves the probe recorded, and the lease holds while its process lives.
    let code = child.wait()?.code().unwrap_or(1);
    let alive = if client::pid(slot).ok() == Some(target) {
        "still running"
    } else {
        "gone"
    };
    let ended =
        format!("{me}: probe ended with exit code {code}, client PID {target} {alive}: {line}");
    // The exit code is the answer the caller waits for: bookkeeping failures only warn.
    for result in [control::detach(slot, &probe), control::log(slot, &ended)] {
        if let Err(e) = result {
            eprintln!("Probe ended, but it was not recorded: {e}");
        }
    }
    Ok(code)
}

/// Starts the program suspended and lets it run only once `record` has succeeded, so it never
/// runs unrecorded. When recording fails it is ended before its first instruction.
fn spawn_recorded(
    command: &mut Command,
    label: String,
    record: impl FnOnce(&Probe) -> Result<()>,
) -> Result<(Child, Probe)> {
    let program = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .creation_flags(CREATE_SUSPENDED.0)
        .spawn()
        .map_err(|e| format!("Cannot start {program}: {e}"))?;
    let pid = child.id();
    let ready = (|| -> Result<Probe> {
        let created = client::running_since(pid).ok_or("The probe process vanished")?;
        let probe = Probe {
            pid,
            created,
            label,
        };
        record(&probe)?;
        resume(pid)?;
        Ok(probe)
    })();
    match ready {
        Ok(probe) => Ok((child, probe)),
        Err(e) => {
            // It never ran, so nothing of it is inside the game.
            let _ = child.kill();
            let _ = child.wait();
            Err(e)
        }
    }
}

/// Resumes the only thread of a process created suspended. `std` does not hand it out.
#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "each handle is wrapped in its owner where it is opened"
)]
fn resume(pid: u32) -> Result<()> {
    // SAFETY: the snapshot is new and owned by the guard.
    let (snapshot, _owner) = unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0)?;
        (snapshot, OwnedHandle::from_raw_handle(snapshot.0))
    };
    let mut entry = THREADENTRY32 {
        dwSize: size_of::<THREADENTRY32>() as u32,
        ..Default::default()
    };
    // SAFETY: the snapshot is open and the entry size is initialized.
    let mut found = unsafe { Thread32First(snapshot, &raw mut entry) };
    let mut resumed = false;
    while found.is_ok() {
        if entry.th32OwnerProcessID == pid {
            // SAFETY: the thread handle is owned by the guard.
            let (thread, _thread) = unsafe {
                let thread = OpenThread(THREAD_SUSPEND_RESUME, false, entry.th32ThreadID)?;
                (thread, OwnedHandle::from_raw_handle(thread.0))
            };
            // SAFETY: the handle has the resume right.
            if unsafe { ResumeThread(thread) } == u32::MAX {
                return Err(windows::core::Error::from_thread().into());
            }
            resumed = true;
        }
        // SAFETY: as for the first entry.
        found = unsafe { Thread32Next(snapshot, &raw mut entry) };
    }
    if resumed {
        Ok(())
    } else {
        Err("The probe process has no thread to resume".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A child that writes `file` as soon as it runs.
    fn writer(file: &Path) -> Command {
        let mut command = Command::new("cmd.exe");
        command.args(["/d", "/c", "type nul >"]).arg(file);
        command
    }

    #[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
    #[test]
    fn the_program_runs_only_after_it_is_recorded() -> Result<()> {
        let file = std::env::temp_dir().join(format!("efm-probe-{}", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let wait = std::time::Duration::from_millis(300);

        let refused = spawn_recorded(&mut writer(&file), "refused".into(), |_| {
            Err("the lease cannot be written".into())
        });
        assert!(refused.is_err());
        std::thread::sleep(wait);
        assert!(!file.exists(), "a refused program never ran");

        let (mut child, probe) = spawn_recorded(&mut writer(&file), "ok".into(), |probe| {
            std::thread::sleep(wait);
            assert!(!file.exists(), "not running while being recorded");
            assert_eq!(client::running_since(probe.pid), Some(probe.created));
            Ok(())
        })?;
        assert!(child.wait()?.success());
        assert!(file.exists());
        assert_eq!(client::running_since(probe.pid), None);
        std::fs::remove_file(file)?;
        Ok(())
    }

    #[test]
    fn the_label_is_the_script() {
        let args = ["-u", r"D:\probes\watch.py", "--seconds", "5"];
        assert_eq!(label("python", &args), "watch.py");
        assert_eq!(label(r"C:\tools\frida.exe", &["-p", "1"]), "frida.exe");
    }
}
