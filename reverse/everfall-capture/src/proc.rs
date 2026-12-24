//! Passive OS sources: Toolhelp process list, netstat, DNS cache, file versions,
//! SHA-256 and external commands run without a window and with a timeout.

use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::defaults::{CHANNEL_CONFIG_URL, process_role};
use crate::error::Result;
use crate::json::{PyJson, split_lines_py};
use crate::patterns::is_watched_dns_name;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Output of one OS command.
#[derive(Debug)]
pub(crate) struct CmdOutput {
    pub success: bool,
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// Run a program with a timeout, capturing stdout/stderr as UTF-8 with replacement.
///
/// # Errors
/// Returns an error only when the process cannot be spawned.
pub(crate) fn run_command(program: &str, args: &[String], timeout: Duration) -> Result<CmdOutput> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);
    let mut child = command.spawn()?;
    let stdout_handle = child.stdout.take();
    let stderr_handle = child.stderr.take();
    let out_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = stdout_handle {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });
    let err_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut pipe) = stderr_handle {
            let _ = pipe.read_to_end(&mut buf);
        }
        buf
    });
    let started = Instant::now();
    let mut timed_out = false;
    let status = loop {
        match child.try_wait()? {
            Some(status) => break Some(status),
            None if started.elapsed() >= timeout => {
                let _ = child.kill();
                let _ = child.wait();
                timed_out = true;
                break None;
            }
            None => std::thread::sleep(Duration::from_millis(25)),
        }
    };
    let out_bytes = out_thread.join().unwrap_or_default();
    let err_bytes = err_thread.join().unwrap_or_default();
    let mut stderr = String::from_utf8_lossy(&err_bytes).into_owned();
    if timed_out {
        stderr.push_str(" (timed out)");
    }
    let code = status.and_then(|s| s.code()).unwrap_or(-1);
    Ok(CmdOutput {
        success: status.is_some_and(|s| s.success()),
        code,
        stdout: String::from_utf8_lossy(&out_bytes).into_owned(),
        stderr,
    })
}

fn args_strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| (*a).to_string()).collect()
}

/// One tracked process row.
#[derive(Debug, Clone)]
pub(crate) struct ProcessRow {
    pub name: String,
    pub role: &'static str,
    pub pid: u32,
    pub ppid: u32,
    pub threads: u32,
}

/// Toolhelp snapshot filtered to the kit's process names, in snapshot order.
#[must_use]
pub(crate) fn list_processes() -> Vec<ProcessRow> {
    crate::win32::process_list()
        .into_iter()
        .filter_map(|p| {
            process_role(&p.name).map(|role| ProcessRow {
                name: p.name,
                role,
                pid: p.pid,
                ppid: p.ppid,
                threads: p.threads,
            })
        })
        .collect()
}

/// Image path via `PROCESS_QUERY_LIMITED_INFORMATION`, never `VM_READ`.
#[must_use]
pub(crate) fn query_image_path(pid: u32) -> Option<String> {
    crate::win32::image_path(pid).map(|p| p.to_string_lossy().into_owned())
}

/// One netstat row.
#[derive(Debug, Clone)]
pub(crate) struct NetRow {
    pub proto: String,
    pub local: String,
    pub remote: String,
    pub state: String,
    pub pid: u32,
}

/// Run `netstat -ano` and keep rows for the given PIDs.
#[must_use]
pub(crate) fn netstat_rows(pids: &HashSet<u32>) -> Vec<NetRow> {
    if pids.is_empty() {
        return Vec::new();
    }
    let Ok(out) = run_command("netstat", &args_strings(&["-ano"]), Duration::from_secs(20)) else {
        return Vec::new();
    };
    if !out.success {
        return Vec::new();
    }
    parse_netstat(&out.stdout, pids)
}

/// Parse netstat rows; the regex's optional state group is handled by token count.
#[must_use]
pub(crate) fn parse_netstat(raw: &str, pids: &HashSet<u32>) -> Vec<NetRow> {
    let mut rows = Vec::new();
    for line in split_lines_py(raw) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        if tokens.len() < 4 {
            continue;
        }
        let proto = tokens[0];
        if !proto.eq_ignore_ascii_case("TCP") && !proto.eq_ignore_ascii_case("UDP") {
            continue;
        }
        let after = &tokens[1..];
        let pid_token = after[after.len() - 1];
        if !pid_token.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let Ok(pid) = pid_token.parse::<u32>() else {
            continue;
        };
        if !pids.contains(&pid) {
            continue;
        }
        let state = match after.len() {
            3 => "",
            4 => after[2],
            _ => continue,
        };
        rows.push(NetRow {
            proto: proto.to_ascii_uppercase(),
            local: after[0].to_string(),
            remote: after[1].to_string(),
            state: state.to_string(),
            pid,
        });
    }
    rows
}

/// One DNS cache entry kept by the watcher.
#[derive(Debug, Clone)]
pub(crate) struct DnsEntry {
    pub name: String,
    pub data: String,
    pub kind: String,
    pub ttl: String,
}

impl DnsEntry {
    /// Object written inside dns.jsonl entries (name, data, type, ttl).
    #[must_use]
    pub(crate) fn to_json(&self) -> PyJson {
        crate::json::object! {
            "name" => self.name.as_str(),
            "data" => self.data.as_str(),
            "type" => self.kind.as_str(),
            "ttl" => self.ttl.as_str(),
        }
    }
}

fn py_truthy_str(value: Option<&Value>) -> String {
    match value {
        Some(Value::Bool(true)) => "True".to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// Snapshot of interesting DNS cache rows through PowerShell Get-DnsClientCache.
#[must_use]
pub(crate) fn dns_cache_snapshot() -> Vec<DnsEntry> {
    let command =
        "Get-DnsClientCache | Select-Object Name,Data,Type,TimeToLive | ConvertTo-Json -Compress";
    let Ok(out) = run_command(
        "powershell",
        &args_strings(&["-NoProfile", "-Command", command]),
        Duration::from_secs(15),
    ) else {
        return Vec::new();
    };
    if !out.success {
        return Vec::new();
    }
    parse_dns_json(out.stdout.trim())
}

/// Parse the PowerShell JSON into watched DNS rows.
#[must_use]
pub(crate) fn parse_dns_json(raw: &str) -> Vec<DnsEntry> {
    if raw.is_empty() {
        return Vec::new();
    }
    let Ok(value) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let rows: Vec<&Value> = match &value {
        Value::Object(_) => vec![&value],
        Value::Array(items) => items.iter().collect(),
        _ => Vec::new(),
    };
    let mut out = Vec::new();
    for row in rows {
        let Value::Object(map) = row else {
            continue;
        };
        let name = py_truthy_str(map.get("Name"));
        if !is_watched_dns_name(&name) {
            continue;
        }
        out.push(DnsEntry {
            name,
            data: py_truthy_str(map.get("Data")),
            kind: py_truthy_str(map.get("Type")),
            ttl: py_truthy_str(map.get("TimeToLive")),
        });
    }
    out
}

/// File version info via PowerShell, or `{}` when absent or failing.
#[must_use]
pub(crate) fn file_version(path: &Path) -> PyJson {
    if !path.exists() {
        return PyJson::Object(Vec::new());
    }
    let escaped = path.to_string_lossy().replace('\'', "''");
    let command = format!(
        "(Get-Item -LiteralPath '{escaped}').VersionInfo | Select-Object FileVersion,ProductVersion,FileDescription | ConvertTo-Json -Compress"
    );
    let Ok(out) = run_command(
        "powershell",
        &args_strings(&["-NoProfile", "-Command", &command]),
        Duration::from_secs(20),
    ) else {
        return PyJson::Object(Vec::new());
    };
    if !out.success || out.stdout.trim().is_empty() {
        return PyJson::Object(Vec::new());
    }
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(out.stdout.trim()) else {
        return PyJson::Object(Vec::new());
    };
    let mut pairs = Vec::new();
    for key in ["FileVersion", "ProductVersion", "FileDescription"] {
        if let Some(value) = map.get(key) {
            pairs.push((key.to_string(), PyJson::from_value(value)));
        }
    }
    PyJson::Object(pairs)
}

/// SHA-256 of a file, read from disk only. None when the file is absent.
///
/// # Errors
/// Returns an I/O error if the file exists but cannot be read.
pub(crate) fn sha256_file(path: &Path) -> Result<Option<String>> {
    if !path.is_file() {
        return Ok(None);
    }
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1024 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(Some(format!("{:x}", hasher.finalize())))
}

/// Fetch the public channel config with curl.exe; false on failure.
pub(crate) fn fetch_channel_config(dest: &Path) -> bool {
    if let Some(parent) = dest.parent()
        && !parent.as_os_str().is_empty()
        && fs::create_dir_all(parent).is_err()
    {
        return false;
    }
    let args = args_strings(&[
        "--ssl-no-revoke",
        "-fsSL",
        "--max-time",
        "20",
        "-o",
        &dest.to_string_lossy(),
        CHANNEL_CONFIG_URL,
    ]);
    let Ok(out) = run_command("curl.exe", &args, Duration::from_secs(25)) else {
        return false;
    };
    out.success && dest.is_file()
}

/// True when this shell has Administrator rights (for pktmon only).
#[must_use]
pub(crate) fn is_administrator() -> bool {
    let command = "([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)";
    let Ok(out) = run_command(
        "powershell",
        &args_strings(&["-NoProfile", "-Command", command]),
        Duration::from_secs(15),
    ) else {
        return false;
    };
    out.success && out.stdout.trim().eq_ignore_ascii_case("True")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn netstat_parses_tcp_and_udp_rows() {
        let raw = "  TCP    127.0.0.1:5000    127.0.0.1:443    ESTABLISHED    42\r\n  UDP    0.0.0.0:5353    *:*    42\r\n  TCP    x    1.2.3.4:9    ESTABLISHED    7\r\n";
        let pids: HashSet<u32> = [42].into_iter().collect();
        let rows = parse_netstat(raw, &pids);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].proto, "TCP");
        assert_eq!(rows[0].state, "ESTABLISHED");
        assert_eq!(rows[1].proto, "UDP");
        assert_eq!(rows[1].state, "");
        assert_eq!(rows[1].pid, 42);
    }

    #[test]
    fn dns_json_keeps_only_interesting_hosts_and_stringifies_ttl() {
        let raw = r#"[{"Name":"d2c74t4zimux3r.cloudfront.net","Data":"1.2.3.4","Type":"A","TimeToLive":42},{"Name":"example.org","Data":"5.6.7.8","Type":"A","TimeToLive":10}]"#;
        let rows = parse_dns_json(raw);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].name, "d2c74t4zimux3r.cloudfront.net");
        assert_eq!(rows[0].ttl, "42");
    }
}
