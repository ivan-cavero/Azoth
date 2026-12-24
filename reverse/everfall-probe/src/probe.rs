//! The safety checks, Frida attach, ordered shutdown and output paths shared by probes.

use std::env;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use frida::{Device, DeviceManager, Script, ScriptOption, Session};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::agent;
use crate::error::{Error, Result};
use crate::paths;

/// The private 1.460 copy every ported probe's addresses belong to.
pub(crate) const PRIVATE_BUILD_SHA256: &str =
    "97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c";
const CLIENT_NAME: &str = "NewWorld.exe";
const EAC_SERVICE: &str = "EasyAntiCheat_EOS";
const SETTLE: Duration = Duration::from_millis(1500);
const TEARDOWN_LIMIT: Duration = Duration::from_secs(90);

/// How a probe ends: the orderly removal first, or closing the client deliberately.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShutdownMode {
    Orderly,
    Kill,
}

/// How to attach: which build and probe, the requested PID, and optional waiting.
#[derive(Debug, Clone)]
pub(crate) struct AttachOptions<'a> {
    pub(crate) build: &'a str,
    pub(crate) probe: &'a str,
    pub(crate) pid: Option<u32>,
    pub(crate) wait: Duration,
    pub(crate) attach_delay: Duration,
}

/// The executable the launcher runs, from the private client's runtime folder.
pub(crate) fn private_executable() -> Result<PathBuf> {
    let type_index = paths::type_index()?;
    type_index
        .parent()
        .map(|runtime| runtime.join("Bin64").join(CLIENT_NAME))
        .ok_or_else(|| {
            Error::new(format!(
                "cannot find the runtime folder beside {}",
                type_index.display()
            ))
        })
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file =
        File::open(path).map_err(|e| Error::new(format!("cannot read {}: {e}", path.display())))?;
    let mut hasher = Sha256::new();
    let mut block = vec![0_u8; 1 << 20];
    loop {
        let read = file
            .read(&mut block)
            .map_err(|e| Error::new(format!("cannot read {}: {e}", path.display())))?;
        if read == 0 {
            break;
        }
        hasher.update(&block[..read]);
    }
    Ok(crate::bytes::hex(&hasher.finalize()))
}

/// Refuse unless the exe's SHA-256 equals `expected`. Fails closed when unreadable.
pub(crate) fn require_build_at(exe: &Path, expected_sha256: &str, probe: &str) -> Result<()> {
    if expected_sha256.is_empty() {
        return Err(Error::new(format!(
            "{probe}: this probe records NO build claim for its virtual addresses, so there is \
             nothing to verify them against. A VA is only meaningful for the build it was derived \
             on, and hooking another build's address succeeds silently while measuring unrelated \
             code. Re-derive the VAs, or record the build's runtime SHA-256 in the probe."
        )));
    }
    let Ok(actual) = sha256_file(exe) else {
        return Err(Error::new(format!(
            "{probe}: cannot read {}, so the build behind its virtual addresses cannot be \
             confirmed. Refusing to attach.",
            exe.display()
        )));
    };
    if actual != expected_sha256 {
        return Err(Error::new(format!(
            "{probe}: build mismatch.\n  probe's VAs were derived on {expected_sha256}\n  the exe \
             that would be launched is {actual}\nRe-derive the VAs against this build before \
             trusting any capture: a hook on an address from another build attaches successfully \
             and measures unrelated code."
        )));
    }
    Ok(())
}

/// Resolve the private exe and check the build before any attach happens.
pub(crate) fn require_build(expected_sha256: &str, probe: &str) -> Result<PathBuf> {
    if expected_sha256.is_empty() {
        return Err(Error::new(format!(
            "{probe}: this probe records NO build claim for its virtual addresses, so there is \
             nothing to verify them against. A VA is only meaningful for the build it was derived \
             on, and hooking another build's address succeeds silently while measuring unrelated \
             code. Re-derive the VAs, or record the build's runtime SHA-256 in the probe."
        )));
    }
    let exe = private_executable()?;
    require_build_at(&exe, expected_sha256, probe)?;
    Ok(exe)
}

/// Whether `sc.exe query` output says the Easy Anti-Cheat service is stopped or absent.
pub(crate) fn eac_query_says_stopped(stdout: &str) -> bool {
    stdout.contains("STOPPED") || stdout.contains("1060")
}

/// False unless Windows says the Easy Anti-Cheat service is stopped or absent.
pub(crate) fn eac_stopped() -> bool {
    Command::new("sc.exe")
        .args(["query", EAC_SERVICE])
        .output()
        .is_ok_and(|answer| eac_query_says_stopped(&String::from_utf8_lossy(&answer.stdout)))
}

/// Whether a process name looks like an Easy Anti-Cheat process.
pub(crate) fn is_eac_process(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.contains("easyanticheat")
        || lower.contains("easy anti-cheat")
        || lower.starts_with("eac_")
}

/// The PID to attach to: `--pid`, then `EVERFALL_CLIENT_PID`, then the only client.
pub(crate) fn choose_client(
    running: &[u32],
    requested: Option<u32>,
    env_pid: Option<&str>,
) -> Result<u32> {
    let requested = match (requested, env_pid.filter(|text| !text.is_empty())) {
        (Some(pid), _) => Some(pid),
        (None, Some(text)) => Some(
            text.parse()
                .map_err(|_| Error::new(format!("EVERFALL_CLIENT_PID is not a PID: {text}")))?,
        ),
        (None, None) => None,
    };
    if let Some(pid) = requested {
        if running.contains(&pid) {
            return Ok(pid);
        }
        return Err(Error::new(format!(
            "PID {pid} is not a running {CLIENT_NAME}; running: {running:?}"
        )));
    }
    if running.len() != 1 {
        return Err(Error::new(format!(
            "{} {CLIENT_NAME} running {running:?}; choose one with --pid (see `efm status`)",
            running.len()
        )));
    }
    Ok(running[0])
}

/// Path checks are case-insensitive on Windows and compare canonical paths.
pub(crate) fn same_executable(left: &Path, right: &Path) -> bool {
    match (std::fs::canonicalize(left), std::fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left
            .to_string_lossy()
            .eq_ignore_ascii_case(&right.to_string_lossy()),
        _ => left
            .to_string_lossy()
            .eq_ignore_ascii_case(&right.to_string_lossy()),
    }
}

fn process_executable(pid: u32) -> Result<PathBuf> {
    let script = format!("(Get-Process -Id {pid}).Path");
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .output()
        .map_err(|e| Error::new(format!("cannot query PID {pid} executable: {e}")))?;
    if !output.status.success() {
        return Err(Error::new(format!("PID {pid} executable is unreadable")));
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if text.is_empty() {
        return Err(Error::new(format!("PID {pid} executable is unreadable")));
    }
    Ok(PathBuf::from(text))
}

fn verify_running_executable(pid: u32, expected: &Path, probe: &str) -> Result<()> {
    let actual = process_executable(pid)
        .map_err(|e| Error::new(format!("{probe}: {e}; refusing to attach.")))?;
    if !same_executable(&actual, expected) {
        return Err(Error::new(format!(
            "{probe}: PID {pid} runs {}, not the private client {}; refusing to attach.",
            actual.display(),
            expected.display()
        )));
    }
    Ok(())
}

fn client_pids(device: &Device<'_>) -> Vec<u32> {
    device
        .enumerate_processes()
        .into_iter()
        .filter(|process| process.get_name().eq_ignore_ascii_case(CLIENT_NAME))
        .map(|process| process.get_pid())
        .collect()
}

fn check_no_eac_process(device: &Device<'_>, probe: &str) -> Result<()> {
    for process in device.enumerate_processes() {
        if is_eac_process(process.get_name()) {
            return Err(Error::new(format!(
                "{probe}: Easy Anti-Cheat process present ({}); refusing to attach",
                process.get_name()
            )));
        }
    }
    Ok(())
}

fn wait_for_clients(device: &Device<'_>, wait: Duration, probe: &str) -> Result<Vec<u32>> {
    let deadline = Instant::now() + wait;
    loop {
        let running = client_pids(device);
        if !running.is_empty() {
            return Ok(running);
        }
        if wait.is_zero() {
            return Ok(running);
        }
        if Instant::now() >= deadline {
            return Err(Error::new(format!(
                "{probe}: no {CLIENT_NAME} before --wait expired"
            )));
        }
        thread::sleep(Duration::from_millis(300));
    }
}

/// The Frida objects borrow their parents; leaking them once per probe process
/// lets one struct own the chain without unsafe code.
pub(crate) struct Probe {
    manager: &'static DeviceManager<'static>,
    session: &'static Session<'static>,
    script: &'static Script<'static>,
    pid: u32,
    next_id: u64,
}

impl Probe {
    pub(crate) fn pid(&self) -> u32 {
        self.pid
    }

    pub(crate) fn is_detached(&self) -> bool {
        self.session.is_detached()
    }

    /// Run one script call, bounded by `timeout`.
    pub(crate) fn call(&mut self, name: &str, args: &Value, timeout: Duration) -> Result<Value> {
        let id = self.next_id;
        self.next_id += 1;
        let request = json!({
            "probe_call": true,
            "id": id,
            "name": name,
            "args": args,
        });
        self.script
            .post(request.to_string(), None)
            .map_err(|e| Error::new(format!("post {name}: {e}")))?;
        agent::wait_reply(id, timeout)
    }

    /// End the probe: kill the client, or teardown, unload and detach in order.
    pub(crate) fn shutdown(&mut self, mode: ShutdownMode) -> Result<String> {
        if matches!(mode, ShutdownMode::Kill) {
            println!("[shutdown] closing client {}", self.pid);
            let mut device = self
                .manager
                .get_local_device()
                .map_err(|e| Error::new(format!("local Frida device: {e}")))?;
            device
                .kill(self.pid)
                .map_err(|e| Error::new(format!("kill PID {}: {e}", self.pid)))?;
            return Ok("kill".to_owned());
        }
        if self.session.is_detached() {
            return Ok("client gone".to_owned());
        }
        let mut done: Vec<&str> = Vec::new();
        match self.call("teardown", &json!([]), TEARDOWN_LIMIT) {
            Ok(_) => {
                done.push("teardown");
                thread::sleep(SETTLE);
            }
            Err(error) => println!("[shutdown] teardown failed ({error}); close this client"),
        }
        match self.script.unload() {
            Ok(()) => {
                done.push("unload");
                thread::sleep(SETTLE);
            }
            Err(error) => println!("[shutdown] unload failed ({error})"),
        }
        // shortcut: frida 0.17's unload and detach are blocking sync calls without a timeout; the teardown RPC is limited to 90 s. Upgrade if those calls can hang after a freeze.
        match self.session.detach() {
            Ok(()) => done.push("detach"),
            Err(error) => println!("[shutdown] detach failed ({error})"),
        }
        Ok(if done.is_empty() {
            "none".to_owned()
        } else {
            done.join("+")
        })
    }
}

/// Check build and anti-cheat, choose the client, verify its executable and load the agent.
pub(crate) fn attach(source: &str, options: &AttachOptions<'_>) -> Result<Probe> {
    let exe = require_build(options.build, options.probe)?;
    if !eac_stopped() {
        return Err(Error::new(format!(
            "{}: Easy Anti-Cheat is not confirmed stopped. Refusing to attach.",
            options.probe
        )));
    }
    let frida = Box::leak(Box::new(crate::frida_ffi::obtain()));
    let manager: &'static DeviceManager<'static> =
        Box::leak(Box::new(DeviceManager::obtain(frida)));
    let device: &'static Device<'static> =
        Box::leak(Box::new(manager.get_local_device().map_err(|e| {
            Error::new(format!("{}: local Frida device: {e}", options.probe))
        })?));
    check_no_eac_process(device, options.probe)?;
    let running = wait_for_clients(device, options.wait, options.probe)?;
    let env_pid = env::var("EVERFALL_CLIENT_PID").ok();
    let pid = choose_client(&running, options.pid, env_pid.as_deref())?;
    if !options.attach_delay.is_zero() {
        thread::sleep(options.attach_delay);
    }
    if !client_pids(device).contains(&pid) {
        return Err(Error::new(format!(
            "{}: {CLIENT_NAME} {pid} exited before attach",
            options.probe
        )));
    }
    verify_running_executable(pid, &exe, options.probe)?;
    let session: &'static Session<'static> =
        Box::leak(Box::new(device.attach(pid).map_err(|e| {
            Error::new(format!("{}: attach to PID {pid}: {e}", options.probe))
        })?));
    // frida 0.17.2 does not NUL-terminate the name before calling into C, so give it one.
    let options_name = format!("{}\0", options.probe);
    let mut script_option = ScriptOption::new().set_name(&options_name);
    let mut script = match session.create_script(source, &mut script_option) {
        Ok(script) => script,
        Err(error) => {
            let _ = session.detach();
            return Err(Error::new(format!(
                "{}: create script: {error}",
                options.probe
            )));
        }
    };
    if let Err(error) = script.handle_message(agent::QueueHandler) {
        let _ = session.detach();
        return Err(Error::new(format!(
            "{}: subscribe to script messages: {error}",
            options.probe
        )));
    }
    if let Err(error) = script.load() {
        let _ = script.unload();
        let _ = session.detach();
        return Err(Error::new(format!(
            "{}: load script: {error}",
            options.probe
        )));
    }
    let script: &'static Script<'static> = Box::leak(Box::new(script));
    let mut probe = Probe {
        manager,
        session,
        script,
        pid,
        next_id: 1,
    };
    if let Err(error) = probe.call("ping", &json!([]), Duration::from_secs(10)) {
        let _ = probe.shutdown(ShutdownMode::Orderly);
        return Err(error);
    }
    Ok(probe)
}

/// `.azoth/captures/probes/<name>`, creating the folder and keeping only the file name.
pub(crate) fn probe_capture(name: &str) -> Result<PathBuf> {
    let path = paths::repository()?.join(".azoth/captures/probes").join(
        Path::new(name)
            .file_name()
            .ok_or_else(|| Error::new(format!("bad output name {name}")))?,
    );
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| Error::new(format!("cannot create {}: {e}", parent.display())))?;
    }
    Ok(path)
}

/// Default JSONL path for the temporary remote-render shim.
pub(crate) fn shim_log() -> Result<PathBuf> {
    Ok(paths::repository()?.join(".azoth/logs/runs/run-remote-render-shim/shim.jsonl"))
}

#[cfg(test)]
#[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn refuses_to_guess_or_attach_to_a_non_client() -> Result<()> {
        assert_eq!(choose_client(&[10], None, None)?, 10);
        assert!(choose_client(&[10, 20], None, None).is_err());
        assert_eq!(choose_client(&[10, 20], None, Some("10"))?, 10);
        assert_eq!(choose_client(&[10, 20], Some(20), Some("10"))?, 20);
        assert!(choose_client(&[10], Some(99), None).is_err());
        assert!(choose_client(&[10], None, Some("nope")).is_err());
        Ok(())
    }

    #[test]
    fn recognizes_eac_states_and_processes() {
        assert!(eac_query_says_stopped("STATE : 1 STOPPED"));
        assert!(eac_query_says_stopped("FAILED 1060"));
        assert!(!eac_query_says_stopped("STATE : 4 RUNNING"));
        assert!(is_eac_process("EasyAntiCheat_EOS.exe"));
        assert!(is_eac_process("eac_start.exe"));
        assert!(!is_eac_process("NewWorld.exe"));
    }

    #[test]
    fn build_guard_fails_closed_without_a_game() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("everfall-probe-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(|e| Error::new(e.to_string()))?;
        let exe = dir.join("fake.exe");
        let mut file = File::create(&exe).map_err(|e| Error::new(e.to_string()))?;
        file.write_all(b"probe-build-test")
            .map_err(|e| Error::new(e.to_string()))?;
        let digest = sha256_file(&exe)?;
        assert!(require_build_at(&exe, &digest, "test").is_ok());
        assert!(require_build_at(&exe, "", "test").is_err());
        let mismatch = require_build_at(&exe, &"0".repeat(64), "test")
            .expect_err("mismatch fails")
            .to_string();
        assert!(mismatch.contains("build mismatch"));
        assert!(mismatch.contains("measures unrelated code"));
        assert!(require_build_at(&dir.join("missing.exe"), &digest, "test").is_err());
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn output_paths_keep_the_file_name_under_the_repository() -> Result<()> {
        let path = probe_capture("nested/example.json")?;
        assert_eq!(
            path.file_name().and_then(|n| n.to_str()),
            Some("example.json")
        );
        assert!(
            path.parent()
                .is_some_and(|p| p.ends_with(".azoth/captures/probes"))
        );
        let dir = std::env::temp_dir().join(format!("everfall-same-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(|e| Error::new(e.to_string()))?;
        let exe = dir.join("client.exe");
        File::create(&exe).map_err(|e| Error::new(e.to_string()))?;
        assert!(same_executable(&exe, &dir.join(".").join("CLIENT.EXE")));
        assert!(!same_executable(&exe, &dir.join("other.exe")));
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}
