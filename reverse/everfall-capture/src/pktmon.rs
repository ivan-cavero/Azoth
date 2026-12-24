//! pktmon lifecycle: NIC capture in multi-file mode (keeps the login at the start),
//! low-disk guard, stop framing and pcapng conversion.
//!
//! pktmon is only started by `start` when the shell already has Administrator
//! rights. This module never elevates privileges and never touches the game process.

use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::error::Result;
use crate::proc::{CmdOutput, run_command};

/// Stop pktmon when the session volume has less than 2 GiB free.
pub(crate) const MIN_FREE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const FILE_SIZE_MB: &str = "1024";
const DISK_CHECK_EVERY: Duration = Duration::from_secs(5);

fn pktmon(args: &[String], timeout: Duration) -> Result<CmdOutput> {
    run_command("pktmon", args, timeout)
}

fn strings(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| (*a).to_string()).collect()
}

fn trimmed_output(out: &CmdOutput) -> String {
    let mut parts = Vec::new();
    for text in [&out.stdout, &out.stderr] {
        let t = text.trim();
        if !t.is_empty() {
            parts.push(t.to_string());
        }
    }
    parts.join(" / ")
}

/// A running or finished pktmon session for one capture folder.
#[derive(Debug)]
pub(crate) struct PktmonCapture {
    network: PathBuf,
    active: bool,
    filters_present: bool,
    last_disk_check: Option<Instant>,
}

/// Start filters and capture in multi-file mode on the NIC.
///
/// # Errors
/// Returns the pktmon message when capture could not be started.
pub(crate) fn start_capture(session: &Path) -> std::result::Result<PktmonCapture, String> {
    let network = session.join("network");
    if let Err(err) = fs::create_dir_all(&network) {
        return Err(format!("cannot create network folder: {err}"));
    }
    let etl = network.join("pktmon.etl");
    let etl_string = etl.to_string_lossy().into_owned();

    let _ = pktmon(&strings(&["stop"]), Duration::from_secs(20));
    std::thread::sleep(Duration::from_millis(300));
    let _ = pktmon(&strings(&["filter", "remove"]), Duration::from_secs(20));
    let _ = pktmon(
        &strings(&["filter", "add", "NW-HTTPS", "-t", "TCP", "-p", "443"]),
        Duration::from_secs(20),
    );
    let _ = pktmon(
        &strings(&["filter", "add", "NW-UDP", "-t", "UDP"]),
        Duration::from_secs(20),
    );
    let _ = pktmon(
        &strings(&["filter", "add", "NW-DNS", "-t", "UDP", "-p", "53"]),
        Duration::from_secs(20),
    );
    let args = [
        "start".to_string(),
        "--capture".to_string(),
        "--comp".to_string(),
        "nics".to_string(),
        "--pkt-size".to_string(),
        "0".to_string(),
        "--file-name".to_string(),
        etl_string,
        "--file-size".to_string(),
        FILE_SIZE_MB.to_string(),
        "--log-mode".to_string(),
        "multi-file".to_string(),
    ];
    match pktmon(&args, Duration::from_secs(30)) {
        Ok(out) if out.success => Ok(PktmonCapture {
            network,
            active: true,
            filters_present: true,
            last_disk_check: Some(Instant::now()),
        }),
        Ok(out) => {
            let detail = trimmed_output(&out);
            let _ = pktmon(&strings(&["filter", "remove"]), Duration::from_secs(20));
            Err(format!("pktmon start failed (code {}): {detail}", out.code))
        }
        Err(err) => {
            let _ = pktmon(&strings(&["filter", "remove"]), Duration::from_secs(20));
            Err(format!("pktmon could not be run: {err}"))
        }
    }
}

impl PktmonCapture {
    fn stop_active(&mut self) -> Vec<String> {
        let mut messages = Vec::new();
        if self.active {
            match pktmon(&strings(&["stop"]), Duration::from_secs(60)) {
                Ok(out) if !out.success => {
                    let detail = trimmed_output(&out);
                    if !detail.to_ascii_lowercase().contains("not running") {
                        messages.push(format!("pktmon stop failed: {detail}"));
                    }
                }
                Ok(_) => {}
                Err(err) => messages.push(format!("pktmon stop error: {err}")),
            }
            self.active = false;
        }
        if self.filters_present {
            let _ = pktmon(&strings(&["filter", "remove"]), Duration::from_secs(20));
            self.filters_present = false;
        }
        messages
    }

    /// Stop pktmon when free space on the session volume drops below the floor.
    ///
    /// Returns the message to show/log when it stopped, or None.
    pub(crate) fn check_low_disk(&mut self, session: &Path) -> Option<String> {
        if !self.active {
            return None;
        }
        let now = Instant::now();
        if self
            .last_disk_check
            .is_some_and(|t| now.duration_since(t) < DISK_CHECK_EVERY)
        {
            return None;
        }
        self.last_disk_check = Some(now);
        let free = crate::win32::free_disk_space(session)?;
        if free >= MIN_FREE_BYTES {
            return None;
        }
        let messages = self.stop_active();
        let gib = gib_string(free);
        let mut message = format!(
            "free disk space low ({gib} GiB free): stopped pktmon; Game.log, netstat, DNS and files continue"
        );
        for extra in messages {
            message.push_str("; ");
            message.push_str(&extra);
        }
        Some(message)
    }

    fn collect_etls(&self) -> Vec<PathBuf> {
        let Ok(entries) = fs::read_dir(&self.network) else {
            return Vec::new();
        };
        let mut list: Vec<(SystemTime, String, PathBuf)> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let lower = name.to_lowercase();
            let extension = path
                .extension()
                .and_then(std::ffi::OsStr::to_str)
                .unwrap_or("");
            if !lower.starts_with("pktmon")
                || extension.eq_ignore_ascii_case("pcapng")
                || extension.eq_ignore_ascii_case("json")
                || !lower.contains(".etl")
            {
                continue;
            }
            let meta = entry.metadata().ok();
            let when = meta
                .as_ref()
                .and_then(|m| m.created().or_else(|_| m.modified()).ok())
                .unwrap_or(UNIX_EPOCH);
            list.push((when, name, path));
        }
        list.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        list.into_iter().map(|(_, _, p)| p).collect()
    }

    fn convert(&self, messages: &mut Vec<String>) -> bool {
        let etls = self.collect_etls();
        if etls.is_empty() {
            return false;
        }
        let pcap = self.network.join("pktmon.pcapng");
        let mut parts = Vec::new();
        for (index, etl) in etls.iter().enumerate() {
            let part = self.network.join(format!(".pktmon-part{index}.pcapng"));
            let args = vec![
                "etl2pcap".to_string(),
                etl.to_string_lossy().into_owned(),
                "--out".to_string(),
                part.to_string_lossy().into_owned(),
            ];
            match pktmon(&args, Duration::from_secs(600)) {
                Ok(out) if out.success && part.is_file() => parts.push(part),
                Ok(out) => {
                    let detail = trimmed_output(&out);
                    messages.push(format!(
                        "etl2pcap failed for {} (code {}): {detail}",
                        etl.display(),
                        out.code
                    ));
                }
                Err(err) => messages.push(format!(
                    "etl2pcap could not run for {}: {err}",
                    etl.display()
                )),
            }
        }
        if parts.is_empty() {
            return false;
        }
        let merged = if parts.len() == 1 {
            match fs::rename(&parts[0], &pcap) {
                Ok(()) => true,
                Err(_) => fs::copy(&parts[0], &pcap).is_ok(),
            }
        } else {
            merge_parts(&parts, &pcap).is_ok()
        };
        if merged {
            for part in &parts {
                let _ = fs::remove_file(part);
            }
            true
        } else {
            messages.push(format!("could not write {}", pcap.display()));
            false
        }
    }

    /// Stop pktmon and convert every captured ETL segment into pktmon.pcapng.
    ///
    /// Returns messages to log (failures or e.g. a segment that failed to convert).
    pub(crate) fn finish(&mut self) -> Vec<String> {
        let mut messages = self.stop_active();
        self.convert(&mut messages);
        messages
    }
}

fn merge_parts(parts: &[PathBuf], pcap: &Path) -> std::io::Result<()> {
    let mut out = OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .open(pcap)?;
    for part in parts {
        let mut input = fs::File::open(part)?;
        let mut buf = vec![0u8; 1024 * 1024];
        loop {
            let read = input.read(&mut buf)?;
            if read == 0 {
                break;
            }
            out.write_all(&buf[..read])?;
        }
    }
    out.flush()?;
    Ok(())
}

/// Format bytes as GiB with one decimal without floating-point casts.
pub(crate) fn gib_string(bytes: u64) -> String {
    let gib = 1024u128 * 1024 * 1024;
    let tenths = u128::from(bytes) * 10 / gib;
    format!("{}.{}", tenths / 10, tenths % 10)
}

/// Stop any leftover pktmon capture/filters (used by stop when the watcher died).
pub(crate) fn stop_system_only() -> Vec<String> {
    let mut messages = Vec::new();
    for args in [strings(&["stop"]), strings(&["filter", "remove"])] {
        if let Err(err) = pktmon(&args, Duration::from_secs(30)) {
            messages.push(format!("pktmon cleanup error: {err}"));
        }
    }
    messages
}

impl Drop for PktmonCapture {
    fn drop(&mut self) {
        if self.active || self.filters_present {
            let _ = self.stop_active();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::gib_string;

    #[test]
    fn free_space_is_shown_in_gib_with_one_decimal() {
        assert_eq!(gib_string(super::MIN_FREE_BYTES), "2.0");
        assert_eq!(gib_string(1536 * 1024 * 1024), "1.5");
        assert_eq!(gib_string(0), "0.0");
    }
}
