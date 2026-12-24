//! Win32 calls, kept together so unsafe stays inside this module.
//!
//! Every function here is passive: Toolhelp process list, `PROCESS_QUERY_LIMITED_INFORMATION`
//! image path (never `VM_READ`), local time, free disk space and the console Ctrl+C handler.

use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Console::{
    CTRL_BREAK_EVENT, CTRL_C_EVENT, CTRL_CLOSE_EVENT, CTRL_LOGOFF_EVENT, CTRL_SHUTDOWN_EVENT,
    SetConsoleCtrlHandler,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::{BOOL, PCWSTR, PWSTR};

static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);

/// One process row from Toolhelp.
#[derive(Debug, Clone)]
pub(crate) struct RawProcess {
    pub name: String,
    pub pid: u32,
    pub ppid: u32,
    pub threads: u32,
}

/// Local date/time fields from `GetLocalTime`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LocalTime {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
}

/// Marks a Ctrl+C/Ctrl+Break/close request, read by the watcher loop.
pub(crate) fn request_stop() {
    STOP_REQUESTED.store(true, Ordering::SeqCst);
}

/// Whether Ctrl+C or another stop request arrived.
pub(crate) fn stop_requested() -> bool {
    STOP_REQUESTED.load(Ordering::SeqCst)
}

/// Clears the stop flag (used at the start of a run).
pub(crate) fn clear_stop() {
    STOP_REQUESTED.store(false, Ordering::SeqCst);
}

#[expect(unsafe_code, reason = "Win32 console handler callback signature")]
unsafe extern "system" fn console_handler(event: u32) -> BOOL {
    if matches!(
        event,
        CTRL_C_EVENT
            | CTRL_BREAK_EVENT
            | CTRL_CLOSE_EVENT
            | CTRL_LOGOFF_EVENT
            | CTRL_SHUTDOWN_EVENT
    ) {
        STOP_REQUESTED.store(true, Ordering::SeqCst);
        if !matches!(event, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
            // Windows ends the process when this returns, and after about 5 s in any case.
            // The main thread needs that time to stop pktmon.
            let started = Instant::now();
            while !FINISHED.load(Ordering::SeqCst) && started.elapsed() < CLOSE_WAIT {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        return BOOL(1);
    }
    BOOL(0)
}

/// How long a closing console waits for the capture to finish.
const CLOSE_WAIT: Duration = Duration::from_millis(4500);
static FINISHED: AtomicBool = AtomicBool::new(false);

/// Lets a closing console end the process: the capture has cleaned up.
pub(crate) fn mark_finished() {
    FINISHED.store(true, Ordering::SeqCst);
}

/// Installs the console handler. No privilege or game process is touched.
#[expect(unsafe_code, reason = "SetConsoleCtrlHandler is the Win32 console API")]
pub(crate) fn install_console_handler() -> bool {
    // SAFETY: console_handler is a valid PHANDLER_ROUTINE for the process lifetime.
    unsafe { SetConsoleCtrlHandler(Some(console_handler), true).is_ok() }
}

/// Local time from the Win32 API.
#[expect(unsafe_code, reason = "GetLocalTime is the Win32 wall clock call")]
pub(crate) fn local_time() -> LocalTime {
    // SAFETY: GetLocalTime returns a plain SYSTEMTIME by value and has no pointers.
    let t = unsafe { GetLocalTime() };
    LocalTime {
        year: t.wYear,
        month: t.wMonth,
        day: t.wDay,
        hour: t.wHour,
        minute: t.wMinute,
        second: t.wSecond,
    }
}

/// Free bytes available to the caller on the volume holding `path`.
#[expect(
    unsafe_code,
    reason = "GetDiskFreeSpaceExW is the Win32 disk-space call"
)]
pub(crate) fn free_disk_space(path: &std::path::Path) -> Option<u64> {
    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free: u64 = 0;
    // SAFETY: the path is a NUL-terminated UTF-16 buffer and free is a valid out pointer.
    let ok = unsafe { GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&raw mut free), None, None) };
    ok.ok().map(|()| free)
}

/// Toolhelp process list. Does not open any process.
#[expect(unsafe_code, reason = "Toolhelp Win32 process snapshot")]
#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Toolhelp snapshot sequence under one SAFETY argument"
)]
pub(crate) fn process_list() -> Vec<RawProcess> {
    let mut out = Vec::new();
    // SAFETY: snapshot is owned by the guard; PROCESSENTRY32W size is initialized.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return out;
        };
        let _owner = OwnedHandle::from_raw_handle(snapshot.0);
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snapshot, &raw mut entry).is_err() {
            return out;
        }
        loop {
            let name = entry
                .szExeFile
                .split(|v| *v == 0)
                .next()
                .unwrap_or_default();
            out.push(RawProcess {
                name: String::from_utf16_lossy(name),
                pid: entry.th32ProcessID,
                ppid: entry.th32ParentProcessID,
                threads: entry.cntThreads,
            });
            if Process32NextW(snapshot, &raw mut entry).is_err() {
                return out;
            }
        }
    }
}

/// Image path of a process using `PROCESS_QUERY_LIMITED_INFORMATION` only.
#[expect(
    unsafe_code,
    reason = "OpenProcess/QueryFullProcessImageNameW Win32 calls"
)]
pub(crate) fn image_path(pid: u32) -> Option<PathBuf> {
    let mut buffer = vec![0u16; 32_768];
    let mut len = buffer.len() as u32;
    // SAFETY: the handle is opened with limited query only, never VM_READ.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()? };
    // SAFETY: takes ownership of the just-opened handle exactly once; closed on drop.
    let _owner = unsafe { OwnedHandle::from_raw_handle(handle.0) };
    // SAFETY: the handle stays owned by _owner and buffer/len are valid out parameters.
    let ok = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &raw mut len,
        )
    };
    if ok.is_err() || len == 0 {
        return None;
    }
    Some(PathBuf::from(String::from_utf16_lossy(
        &buffer[..len as usize],
    )))
}

/// Whether any Toolhelp row has this PID.
#[must_use]
pub(crate) fn pid_alive(pid: u32) -> bool {
    pid != 0 && process_list().iter().any(|p| p.pid == pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_time_has_a_plausible_year() {
        let t = local_time();
        assert!(t.year >= 2020, "unexpected local year {}", t.year);
        assert!((1..=12).contains(&t.month), "unexpected month {}", t.month);
    }

    #[test]
    fn free_space_is_reported_for_the_current_drive() {
        let free = free_disk_space(std::path::Path::new("."));
        assert!(
            free.is_some_and(|bytes| bytes > 0),
            "free space call failed"
        );
    }
}
