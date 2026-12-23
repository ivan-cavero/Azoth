//! Per-client input: feeds synthetic Raw Input to the managed private client only.
//!
//! Three import table entries of the verified 1.460 private build are redirected in that
//! process's memory. The file on disk and the user's own input are never touched.
use crate::client::Result;
use std::{
    ffi::c_void,
    fs,
    mem::size_of,
    os::windows::io::{FromRawHandle, OwnedHandle},
};
use windows::{
    Win32::{
        Foundation::{ERROR_BAD_LENGTH, HANDLE, HWND, LPARAM, POINT, WPARAM},
        System::{
            Diagnostics::{
                Debug::{FlushInstructionCache, ReadProcessMemory, WriteProcessMemory},
                ToolHelp::{
                    CreateToolhelp32Snapshot, MODULEENTRY32W, Module32FirstW, TH32CS_SNAPMODULE,
                },
            },
            LibraryLoader::{GetModuleHandleW, GetProcAddress},
            Memory::{
                MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READ, PAGE_PROTECTION_FLAGS, PAGE_READWRITE,
                VirtualAllocEx, VirtualProtectEx,
            },
            Threading::{OpenProcess, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE},
        },
        UI::WindowsAndMessaging::{PostMessageW, WM_ACTIVATE, WM_INPUT, WM_SETFOCUS},
    },
    core::{s, w},
};

// Import table RVAs measured in private build 97F17DF3 (DUMPBIN /imports:user32.dll).
const RAW_IMPORT: usize = 0x07ec_b660;
const CURSOR_IMPORT: usize = 0x07ec_b540;
const FOREGROUND_IMPORT: usize = 0x07ec_b5c8;
const CURSOR_STUB: usize = 0x80;
const FOREGROUND_STUB: usize = 0xc0;
/// Offset in the data page of the window the client must see as foreground.
const WINDOW: usize = 16;
const PACKET: usize = 48;
const SLOT: usize = 64;
const SLOTS: u32 = 63;

pub(crate) enum Event {
    Key {
        vk: u16,
        scan: u16,
        extended: bool,
        down: bool,
    },
    Mouse {
        buttons: u16,
        wheel: i16,
        dx: i32,
        dy: i32,
    },
}

fn packet(event: &Event) -> [u8; PACKET] {
    let mut out = [0; PACKET];
    let mut put = |at: usize, bytes: &[u8]| out[at..at + bytes.len()].copy_from_slice(bytes);
    put(4, &(PACKET as u32).to_le_bytes());
    match *event {
        Event::Key {
            vk,
            scan,
            extended,
            down,
        } => {
            put(0, &1u32.to_le_bytes());
            put(24, &scan.to_le_bytes());
            put(
                26,
                &(u16::from(!down) | u16::from(extended) << 1).to_le_bytes(),
            );
            put(30, &vk.to_le_bytes());
            put(32, &(if down { 0x100u32 } else { 0x101 }).to_le_bytes());
        }
        Event::Mouse {
            buttons,
            wheel,
            dx,
            dy,
        } => {
            put(28, &buttons.to_le_bytes());
            put(30, &wheel.to_le_bytes());
            put(36, &dx.to_le_bytes());
            put(40, &dy.to_le_bytes());
        }
    }
    out
}

/// `GetRawInputData` at 0, `GetCursorPos` at `CURSOR_STUB`, `GetForegroundWindow` at `FOREGROUND_STUB`.
/// Real input handles go to the original. The client drops mouse look unless it is foreground,
/// which Windows never reports for a window on a private desktop.
fn stubs(data: usize, raw: usize, cursor: usize) -> Vec<u8> {
    let mut code = vec![0x48, 0x89, 0xc8, 0x48, 0xc1, 0xe8, 0x10, 0x49, 0xba]; // rax=handle>>16; r10=
    code.extend((data >> 16).to_le_bytes());
    code.extend([0x4c, 0x39, 0xd0, 0x75, 0x38]); // not ours: original
    code.extend([0x4d, 0x85, 0xc0, 0x75, 0x0a]); // buffer given: copy
    code.extend([0x41, 0xc7, 0x01, 0x30, 0, 0, 0, 0x31, 0xc0, 0xc3]); // *size=48; return 0
    code.extend([0x41, 0x83, 0x39, 0x30, 0x72, 0x1f]); // buffer too small: -1
    code.extend([0x0f, 0x10, 0x01, 0x41, 0x0f, 0x11, 0x00]);
    code.extend([0x0f, 0x10, 0x41, 0x10, 0x41, 0x0f, 0x11, 0x40, 0x10]);
    code.extend([0x0f, 0x10, 0x41, 0x20, 0x41, 0x0f, 0x11, 0x40, 0x20]);
    code.extend([0xb8, 0x30, 0, 0, 0, 0xc3, 0x83, 0xc8, 0xff, 0xc3]);
    code.extend([0x48, 0xb8]);
    code.extend(raw.to_le_bytes());
    code.extend([0xff, 0xe0]);
    code.resize(CURSOR_STUB, 0xcc);
    code.extend([0x48, 0xb8]);
    code.extend(data.to_le_bytes());
    code.extend([0x83, 0x78, 0x08, 0, 0x74, 0x0c]); // no virtual cursor: original
    code.extend([0x48, 0x8b, 0, 0x48, 0x89, 0x01, 0xb8, 1, 0, 0, 0, 0xc3]);
    code.extend([0x48, 0xb8]);
    code.extend(cursor.to_le_bytes());
    code.extend([0xff, 0xe0]);
    code.resize(FOREGROUND_STUB, 0xcc);
    code.extend([0x48, 0xb8]);
    code.extend((data + WINDOW).to_le_bytes());
    code.extend([0x48, 0x8b, 0, 0xc3]);
    code
}

pub(crate) struct Channel {
    process: HANDLE,
    _owner: OwnedHandle,
    data: usize,
    hwnd: HWND,
}

impl Channel {
    /// Caller must hold the managed identity of `pid` (see `client::window`).
    #[expect(
        clippy::multiple_unsafe_ops_per_block,
        reason = "one Win32 call sequence under one SAFETY argument"
    )]
    pub(crate) fn open(hwnd: HWND, pid: u32) -> Result<Self> {
        let _lock = lock()?;
        // SAFETY: handles are owned; remote addresses are checked before any write.
        unsafe {
            let access = PROCESS_VM_READ | PROCESS_VM_WRITE | PROCESS_VM_OPERATION;
            let process = OpenProcess(access, false, pid)?;
            let owner = OwnedHandle::from_raw_handle(process.0);
            let base = image_base(pid)?;
            let user32 = GetModuleHandleW(w!("user32.dll"))?;
            let raw =
                GetProcAddress(user32, s!("GetRawInputData")).ok_or("No GetRawInputData")? as usize;
            let cursor =
                GetProcAddress(user32, s!("GetCursorPos")).ok_or("No GetCursorPos")? as usize;
            let current = read_word(process, base + RAW_IMPORT)?;
            let data = if current == raw {
                if read_word(process, base + CURSOR_IMPORT)? != cursor {
                    return Err("Unexpected GetCursorPos import; restart the client".into());
                }
                let foreground = GetProcAddress(user32, s!("GetForegroundWindow"))
                    .ok_or("No GetForegroundWindow")? as usize;
                if read_word(process, base + FOREGROUND_IMPORT)? != foreground {
                    return Err("Unexpected GetForegroundWindow import; restart the client".into());
                }
                let data = allocate(process)?;
                let code = allocate(process)?;
                let bytes = stubs(data, raw, cursor);
                write(process, code, &bytes)?;
                let mut old = PAGE_PROTECTION_FLAGS(0);
                VirtualProtectEx(process, code as _, 4096, PAGE_EXECUTE_READ, &raw mut old)?;
                FlushInstructionCache(process, Some(code as _), bytes.len())?;
                // The raw entry goes last: once it is redirected, all are.
                write(process, data + WINDOW, &(hwnd.0 as usize).to_le_bytes())?;
                patch(process, base + CURSOR_IMPORT, code + CURSOR_STUB)?;
                patch(process, base + FOREGROUND_IMPORT, code + FOREGROUND_STUB)?;
                patch(process, base + RAW_IMPORT, code)?;
                // The engine latches "active" on these messages, which it handled before our redirect.
                PostMessageW(Some(hwnd), WM_ACTIVATE, WPARAM(1), LPARAM(0))?;
                PostMessageW(Some(hwnd), WM_SETFOCUS, WPARAM(0), LPARAM(0))?;
                data
            } else {
                let mut found = vec![0; stubs(0, 0, 0).len()];
                read(process, current, &mut found)?;
                let data = usize::from_le_bytes(found[9..17].try_into()?) << 16;
                if found != stubs(data, raw, cursor) {
                    return Err("Unexpected GetRawInputData import; restart the client".into());
                }
                data
            };
            Ok(Self {
                process,
                _owner: owner,
                data,
                hwnd,
            })
        }
    }

    pub(crate) fn cursor(&self, point: POINT) -> Result<()> {
        let mut bytes = [0; 12];
        bytes[..4].copy_from_slice(&point.x.to_le_bytes());
        bytes[4..8].copy_from_slice(&point.y.to_le_bytes());
        bytes[8] = 1;
        write(self.process, self.data, &bytes)
    }

    /// Hands cursor queries back to Windows after a menu click.
    pub(crate) fn release_cursor(&self) -> Result<()> {
        write(self.process, self.data + 8, &[0; 4])
    }

    pub(crate) fn send(&self, event: &Event) -> Result<()> {
        let _lock = lock()?;
        let mut count = [0; 4];
        read(self.process, self.data + 12, &mut count)?;
        let next = u32::from_le_bytes(count).wrapping_add(1);
        write(self.process, self.data + 12, &next.to_le_bytes())?;
        // shortcut: a slot is reused after 63 events, add acknowledgements for faster streams
        let slot = self.data + SLOT * (1 + (next % SLOTS) as usize);
        write(self.process, slot, &packet(event))?;
        // SAFETY: the slot lives as long as the client; only our stub interprets this handle.
        unsafe {
            PostMessageW(
                Some(self.hwnd),
                WM_INPUT,
                WPARAM(0),
                LPARAM(slot.cast_signed()),
            )?;
        }
        Ok(())
    }
}

fn lock() -> Result<fs::File> {
    let file = fs::File::create(crate::client::sessions().join("input.lock"))?;
    file.lock()?;
    Ok(file)
}

#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
fn image_base(pid: u32) -> Result<usize> {
    // SAFETY: the snapshot is owned and the entry size is initialized.
    unsafe {
        // Windows reports a bad length while the process is still loading modules.
        let snapshot = loop {
            match CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid) {
                Err(e) if e.code() == ERROR_BAD_LENGTH.to_hresult() => {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                snapshot => break snapshot?,
            }
        };
        let _owner = OwnedHandle::from_raw_handle(snapshot.0);
        let mut entry = MODULEENTRY32W {
            dwSize: size_of::<MODULEENTRY32W>() as u32,
            ..Default::default()
        };
        Module32FirstW(snapshot, &raw mut entry)?;
        Ok(entry.modBaseAddr as usize)
    }
}

/// Frames drawn since launch: a counter in the pinned build's own data, only read.
/// Found by scanning two clients for a value that grew at the frame cap in both.
#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
pub(crate) fn frames(pid: u32) -> Result<u32> {
    const FRAMES: usize = 0x9F3_CFF4;
    // SAFETY: the handle is owned by the guard until the read ends.
    unsafe {
        let process = OpenProcess(PROCESS_VM_READ, false, pid)?;
        let _owner = OwnedHandle::from_raw_handle(process.0);
        let mut value = [0; 4];
        read(process, image_base(pid)? + FRAMES, &mut value)?;
        Ok(u32::from_le_bytes(value))
    }
}

fn allocate(process: HANDLE) -> Result<usize> {
    // SAFETY: a fresh private page in the managed process.
    let page = unsafe {
        VirtualAllocEx(
            process,
            None,
            4096,
            MEM_COMMIT | MEM_RESERVE,
            PAGE_READWRITE,
        )
    };
    if page.is_null() {
        return Err(windows::core::Error::from_thread().into());
    }
    Ok(page as usize)
}

fn read(process: HANDLE, at: usize, out: &mut [u8]) -> Result<()> {
    // SAFETY: the kernel validates the remote range; `out` is writable for its length.
    unsafe {
        ReadProcessMemory(
            process,
            at as *const c_void,
            out.as_mut_ptr().cast(),
            out.len(),
            None,
        )?;
    }
    Ok(())
}

fn read_word(process: HANDLE, at: usize) -> Result<usize> {
    let mut out = [0; 8];
    read(process, at, &mut out)?;
    Ok(usize::from_le_bytes(out))
}

fn write(process: HANDLE, at: usize, bytes: &[u8]) -> Result<()> {
    // SAFETY: the kernel validates the remote range; `bytes` is readable for its length.
    unsafe {
        WriteProcessMemory(
            process,
            at as *const c_void,
            bytes.as_ptr().cast(),
            bytes.len(),
            None,
        )?;
    }
    Ok(())
}

#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
fn patch(process: HANDLE, at: usize, value: usize) -> Result<()> {
    let mut old = PAGE_PROTECTION_FLAGS(0);
    // SAFETY: `at` is an aligned import entry whose current value the caller verified.
    unsafe {
        VirtualProtectEx(process, at as _, 8, PAGE_READWRITE, &raw mut old)?;
        let written = write(process, at, &value.to_le_bytes());
        VirtualProtectEx(process, at as _, 8, old, &raw mut old)?;
        written
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Threading::GetCurrentProcess;

    extern "system" fn real_raw(_: usize, _: u32, _: *mut u8, _: *mut u32, _: u32) -> u32 {
        77
    }
    extern "system" fn real_cursor(_: *mut POINT) -> i32 {
        55
    }

    #[test]
    #[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
    #[expect(
        clippy::multiple_unsafe_ops_per_block,
        reason = "one Win32 call sequence under one SAFETY argument"
    )]
    fn stubs_serve_our_packets_and_forward_the_rest() -> Result<()> {
        // SAFETY: runs the generated stubs on pages of this test process with valid buffers.
        unsafe {
            let me = GetCurrentProcess();
            let (data, code) = (allocate(me)?, allocate(me)?);
            write(
                me,
                code,
                &stubs(
                    data,
                    real_raw as *const () as usize,
                    real_cursor as *const () as usize,
                ),
            )?;
            let mut old = PAGE_PROTECTION_FLAGS(0);
            VirtualProtectEx(me, code as _, 4096, PAGE_EXECUTE_READ, &raw mut old)?;
            type Raw = extern "system" fn(usize, u32, *mut u8, *mut u32, u32) -> u32;
            type Cursor = extern "system" fn(*mut POINT) -> i32;
            let raw = std::mem::transmute::<usize, Raw>(code);
            let cursor = std::mem::transmute::<usize, Cursor>(code + CURSOR_STUB);

            let sent = packet(&Event::Key {
                vk: 32,
                scan: 0x39,
                extended: false,
                down: false,
            });
            write(me, data + SLOT, &sent)?;
            let (mut size, mut out) = (0, [0u8; PACKET]);
            assert_eq!(
                raw(
                    data + SLOT,
                    0x1000_0003,
                    std::ptr::null_mut(),
                    &raw mut size,
                    24
                ),
                0
            );
            assert_eq!(size, 48);
            assert_eq!(
                raw(
                    data + SLOT,
                    0x1000_0003,
                    out.as_mut_ptr(),
                    &raw mut size,
                    24
                ),
                48
            );
            assert_eq!(out, sent);
            size = 47;
            assert_eq!(
                raw(
                    data + SLOT,
                    0x1000_0003,
                    out.as_mut_ptr(),
                    &raw mut size,
                    24
                ),
                u32::MAX
            );
            assert_eq!(
                raw(0x1234, 0x1000_0003, out.as_mut_ptr(), &raw mut size, 24),
                77
            );

            let mut point = POINT::default();
            assert_eq!(cursor(&raw mut point), 55);
            write(me, data, &[5, 0, 0, 0, 7, 0, 0, 0, 1, 0, 0, 0])?;
            assert_eq!((cursor(&raw mut point), point.x, point.y), (1, 5, 7));

            let foreground =
                std::mem::transmute::<usize, extern "system" fn() -> usize>(code + FOREGROUND_STUB);
            write(me, data + WINDOW, &0xabcdusize.to_le_bytes())?;
            assert_eq!(foreground(), 0xabcd);
        }
        Ok(())
    }
}
