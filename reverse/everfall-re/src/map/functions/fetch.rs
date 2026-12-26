//! Pulling every sweep candidate's address, extent and decompilation status
//! from zword in bulk. `zword sweep-page` answers one candidate's full
//! graph and decompilation record at a time and caps a page at 128 rows, so
//! fetching all ~612k candidates needs ~4,800 calls; a handful of worker
//! threads run them concurrently; each call's own cost does not grow with
//! the offset (measured: ~3s flat from offset 0 to offset 600,000 on this
//! sweep), so wall time is `call_count` / workers * `per_call`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::Deserialize;

use crate::error::{Error, Result};
use crate::map::functions::record::Status;

/// Candidates per `sweep-page` call; the tool refuses more.
const PAGE_LIMIT: u32 = 128;

/// One candidate's address, size and outcome, exactly as the sweep stored it.
#[derive(Debug, Clone)]
pub(crate) struct Candidate {
    pub(crate) va: u64,
    /// One past the last byte zword attributes to this candidate. Exact when
    /// `.pdata` backs the candidate, inferred (often wrong) otherwise.
    pub(crate) end: u64,
    pub(crate) status: Status,
}

/// Where zword runs from and which store it pages. The shared sweep store is
/// read-only here: paging a sweep never writes to it.
#[derive(Debug, Clone)]
pub(crate) struct Zword {
    pub(crate) exe: PathBuf,
    pub(crate) store: PathBuf,
    pub(crate) binary_id: String,
    pub(crate) sweep_id: String,
}

#[derive(Deserialize)]
struct Page {
    entries: Vec<Entry>,
    next_offset: Option<u64>,
}

#[derive(Deserialize)]
struct Entry {
    candidate: EntryCandidate,
    result: EntryResult,
}

#[derive(Deserialize)]
struct EntryCandidate {
    address: u64,
    /// Absent for a rare candidate zword found only as a data pointer, with
    /// no exception-table or next-candidate range to bound it.
    #[serde(default)]
    extent: Option<EntryExtent>,
}

#[derive(Deserialize)]
struct EntryExtent {
    end: u64,
}

#[derive(Deserialize)]
struct EntryResult {
    status: String,
}

/// Sets a spawned zword's process priority below normal, so a long bulk
/// fetch does not compete with the operator's own work or another agent's
/// use of the same store.
#[cfg(windows)]
fn lower_priority(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
    command.creation_flags(BELOW_NORMAL_PRIORITY_CLASS);
}

#[cfg(not(windows))]
fn lower_priority(_command: &mut Command) {}

impl Zword {
    /// One page starting at `offset`, and where the next one starts (`None`
    /// past the last candidate).
    fn page(&self, offset: u64) -> Result<(Vec<Candidate>, Option<u64>)> {
        let mut command = Command::new(&self.exe);
        command
            .arg("sweep-page")
            .arg(&self.binary_id)
            .arg(&self.sweep_id)
            .args(["--store"])
            .arg(&self.store)
            .args([
                "--offset",
                &offset.to_string(),
                "--limit",
                &PAGE_LIMIT.to_string(),
            ]);
        lower_priority(&mut command);
        let output = command
            .output()
            .map_err(|e| Error::new(format!("cannot run {}: {e}", self.exe.display())))?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        // zword's own path-trust warning, when one is printed, follows the
        // JSON answer on its own line; the answer itself is never wrapped.
        let json_line = stdout
            .lines()
            .find(|line| line.trim_start().starts_with('{'))
            .ok_or_else(|| {
                Error::new(format!(
                    "sweep-page {offset}: no JSON in output: {}",
                    String::from_utf8_lossy(&output.stderr)
                ))
            })?;
        let page: Page = serde_json::from_str(json_line)
            .map_err(|e| Error::new(format!("sweep-page {offset}: {e}: {json_line}")))?;
        let candidates = page
            .entries
            .into_iter()
            .map(|entry| {
                let status = Status::parse(&entry.result.status).ok_or_else(|| {
                    Error::new(format!(
                        "sweep-page {offset}: unknown status {}",
                        entry.result.status
                    ))
                })?;
                Ok(Candidate {
                    va: entry.candidate.address,
                    // 0 (never a valid end, always <= va) tells the caller
                    // to fall back to its own minimal extent.
                    end: entry.candidate.extent.map_or(0, |e| e.end),
                    status,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok((candidates, page.next_offset))
    }
}

/// Every candidate the sweep found, sorted by address. `workers` threads
/// fetch pages concurrently; a worker that errors stops the whole fetch.
pub(crate) fn fetch_all(zword: &Zword, total: u64, workers: usize) -> Result<Vec<Candidate>> {
    let page_count = total.div_ceil(u64::from(PAGE_LIMIT));
    let next_page = AtomicUsize::new(0);
    let pages: Mutex<Vec<Option<Vec<Candidate>>>> =
        Mutex::new((0..page_count).map(|_| None).collect());
    let failure: Mutex<Option<Error>> = Mutex::new(None);

    std::thread::scope(|scope| {
        for _ in 0..workers.max(1) {
            scope.spawn(|| {
                loop {
                    if failure.lock().expect("lock poisoned").is_some() {
                        return;
                    }
                    let page_index = next_page.fetch_add(1, Ordering::SeqCst);
                    if page_index as u64 >= page_count {
                        return;
                    }
                    let offset = page_index as u64 * u64::from(PAGE_LIMIT);
                    match zword.page(offset) {
                        Ok((candidates, _next)) => {
                            pages.lock().expect("lock poisoned")[page_index] = Some(candidates);
                        }
                        Err(error) => {
                            *failure.lock().expect("lock poisoned") = Some(error);
                            return;
                        }
                    }
                }
            });
        }
    });

    if let Some(error) = failure.into_inner().expect("lock poisoned") {
        return Err(error);
    }
    let mut candidates: Vec<Candidate> = pages
        .into_inner()
        .expect("lock poisoned")
        .into_iter()
        .flat_map(Option::unwrap_or_default)
        .collect();
    candidates.sort_by_key(|c| c.va);
    Ok(candidates)
}

/// Reads the sweep's own progress record: the candidate count every page
/// request needs to know how many pages to ask for.
pub(crate) fn sweep_candidate_count(
    exe: &Path,
    store: &Path,
    binary_id: &str,
    sweep_id: &str,
) -> Result<u64> {
    let mut command = Command::new(exe);
    command
        .arg("sweep-progress")
        .arg(binary_id)
        .arg(sweep_id)
        .arg("--store")
        .arg(store);
    lower_priority(&mut command);
    let output = command
        .output()
        .map_err(|e| Error::new(format!("cannot run {}: {e}", exe.display())))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let json_line = stdout
        .lines()
        .find(|line| line.trim_start().starts_with('{'))
        .ok_or_else(|| Error::new("sweep-progress: no JSON in output"))?;
    let value: serde_json::Value = serde_json::from_str(json_line)?;
    value
        .get("candidate_count")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| Error::new("sweep-progress: no candidate_count"))
}
