use super::{
    BELOW_NORMAL_PRIORITY_CLASS, CREATE_DEFAULT_ERROR_MODE, CREATE_SUSPENDED,
    CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DeleteProcThreadAttributeList,
    EXTENDED_STARTUPINFO_PRESENT, FromRawHandle, GetClientRect, GetCurrentThreadId,
    GetWindowThreadProcessId, HANDLE, HWND, Identity, InitializeProcThreadAttributeList,
    IsWindowVisible, LPARAM, LPPROC_THREAD_ATTRIBUTE_LIST, OwnedHandle,
    PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROCESS_INFORMATION, PWSTR, Path, RECT, Result,
    ResumeThread, STARTF_USESHOWWINDOW, STARTUPINFOEXW, STARTUPINFOW, SW_SHOWNOACTIVATE,
    SetPriorityClass, Slot, TerminateProcess, UpdateProcThreadAttribute, WAIT_TIMEOUT,
    WINSTA_ALL_ACCESS, WINSTA_WRITEATTRIBUTES, WaitForInputIdle, WaitForSingleObject, identity,
};
use std::os::windows::ffi::OsStrExt;
use windows::Win32::System::Threading::PROCESS_CREATION_FLAGS;
use windows::{
    Win32::System::StationsAndDesktops::{
        CloseDesktop, CloseWindowStation, CreateDesktopW, DESKTOP_CONTROL_FLAGS,
        DESKTOP_CREATEWINDOW, DESKTOP_READOBJECTS, DESKTOP_SWITCHDESKTOP, DESKTOP_WRITEOBJECTS,
        EnumDesktopWindows, GetThreadDesktop, GetUserObjectInformationW, HDESK, HWINSTA,
        OpenDesktopW, OpenInputDesktop, OpenWindowStationW, SetThreadDesktop, SwitchDesktop,
        UOI_NAME,
    },
    core::PCWSTR,
};

fn desktop_name(d: HDESK) -> Result<String> {
    let mut buf = [0u16; 256];
    // SAFETY: the desktop handle is borrowed, the byte count covers the output array.
    unsafe {
        GetUserObjectInformationW(
            HANDLE(d.0),
            UOI_NAME,
            Some(buf.as_mut_ptr().cast()),
            512,
            None,
        )?;
    }
    Ok(String::from_utf16(
        &buf[..buf.iter().position(|v| *v == 0).unwrap_or(buf.len())],
    )?)
}

fn largest_window(desk: HDESK, pid: u32) -> Result<Option<HWND>> {
    struct Search {
        pid: u32,
        area: i64,
        window: Option<HWND>,
    }
    #[expect(
        clippy::multiple_unsafe_ops_per_block,
        reason = "one Win32 call sequence under one SAFETY argument"
    )]
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> windows::core::BOOL {
        // SAFETY: EnumDesktopWindows calls synchronously with a live exclusive Search.
        unsafe {
            let search = &mut *(data.0 as *mut Search);
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&raw mut pid));
            let mut rect = RECT::default();
            if pid == search.pid
                && IsWindowVisible(hwnd).as_bool()
                && GetClientRect(hwnd, &raw mut rect).is_ok()
            {
                let area = i64::from(rect.right) * i64::from(rect.bottom);
                if area > search.area {
                    search.area = area;
                    search.window = Some(hwnd);
                }
            }
        }
        true.into()
    }
    let mut search = Search {
        pid,
        area: 0,
        window: None,
    };
    // SAFETY: search lives through the synchronous enumeration.
    unsafe {
        EnumDesktopWindows(
            Some(desk),
            Some(visit),
            LPARAM(std::ptr::from_mut(&mut search) as isize),
        )?;
    }
    Ok(search.window)
}
#[cfg(test)]
fn isolated(run: impl FnOnce(PCWSTR, HDESK, HDESK) -> Result<()>) -> Result<()> {
    on_desktop(&format!("EverfallTest{}", std::process::id()), true, run)
}
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "private helper, called a few lines away"
)]
#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
fn on_desktop<T>(
    name: &str,
    create: bool,
    run: impl FnOnce(PCWSTR, HDESK, HDESK) -> Result<T>,
) -> Result<T> {
    let wide: Vec<_> = name.encode_utf16().chain([0]).collect();
    let ptr = PCWSTR(wide.as_ptr());
    // SAFETY: no windows on this test thread; restore its desktop before closing the private one.
    unsafe {
        let old = GetThreadDesktop(GetCurrentThreadId())?;
        let private = if create {
            CreateDesktopW(
                ptr,
                PCWSTR::null(),
                None,
                DESKTOP_CONTROL_FLAGS::default(),
                DESKTOP_CREATEWINDOW.0 | DESKTOP_READOBJECTS.0 | DESKTOP_WRITEOBJECTS.0,
                None,
            )?
        } else {
            OpenDesktopW(
                ptr,
                DESKTOP_CONTROL_FLAGS::default(),
                false,
                DESKTOP_READOBJECTS.0
                    | DESKTOP_WRITEOBJECTS.0
                    | DESKTOP_CREATEWINDOW.0
                    | DESKTOP_SWITCHDESKTOP.0,
            )?
        };
        if let Err(e) = SetThreadDesktop(private) {
            let _ = CloseDesktop(private);
            return Err(e.into());
        }
        let result = (|| {
            let current = desktop_name(GetThreadDesktop(GetCurrentThreadId())?)?;
            let input =
                OpenInputDesktop(DESKTOP_CONTROL_FLAGS::default(), false, DESKTOP_READOBJECTS)?;
            let active = desktop_name(input);
            CloseDesktop(input)?;
            let active = active?;
            #[cfg(test)]
            println!("worker={current} input={active}");
            if current != name || current == active {
                return Err("Desktop separation failed".into());
            }
            run(ptr, private, old)
        })();
        SetThreadDesktop(old)?;
        CloseDesktop(private)?;
        result
    }
}

#[test]
#[ignore = "Requires an interactive Windows session"]
fn private_window() -> Result<()> {
    isolated(|_, _, _| crate::capture::tests::capture_offscreen_test_window())
}

#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
fn spawn_restricted(
    app: &[u16],
    cmd: &mut [u16],
    cwd: &[u16],
    desktop: PCWSTR,
    env: Option<&[u16]>,
) -> Result<PROCESS_INFORMATION> {
    // SAFETY: private caller provides terminated buffers. Only the read-limited station is inherited.
    unsafe {
        let station = OpenWindowStationW(
            windows::core::w!("WinSta0"),
            true,
            (WINSTA_ALL_ACCESS & !WINSTA_WRITEATTRIBUTES) as u32,
        )?;
        let mut size = 0;
        let _ = InitializeProcThreadAttributeList(None, 1, None, &raw mut size);
        let mut storage = vec![0usize; size.div_ceil(size_of::<usize>())];
        let list = LPPROC_THREAD_ATTRIBUTE_LIST(storage.as_mut_ptr().cast());
        let result = (|| -> Result<_> {
            InitializeProcThreadAttributeList(Some(list), 1, None, &raw mut size)?;
            let mut name = desktop.as_wide().to_vec();
            name.push(0);
            let si = STARTUPINFOEXW {
                StartupInfo: STARTUPINFOW {
                    cb: size_of::<STARTUPINFOEXW>() as u32,
                    dwFlags: STARTF_USESHOWWINDOW,
                    wShowWindow: SW_SHOWNOACTIVATE.0 as u16,
                    lpDesktop: PWSTR(name.as_mut_ptr()),
                    ..Default::default()
                },
                lpAttributeList: list,
            };
            let mut pi = PROCESS_INFORMATION::default();
            let created = UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                Some(std::ptr::from_ref(&station).cast()),
                size_of::<HWINSTA>(),
                None,
                None,
            )
            .and_then(|()| {
                CreateProcessW(
                    PCWSTR(app.as_ptr()),
                    Some(PWSTR(cmd.as_mut_ptr())),
                    None,
                    None,
                    true,
                    CREATE_DEFAULT_ERROR_MODE
                        | EXTENDED_STARTUPINFO_PRESENT
                        | if env.is_some() {
                            CREATE_SUSPENDED | CREATE_UNICODE_ENVIRONMENT
                        } else {
                            PROCESS_CREATION_FLAGS::default()
                        },
                    env.map(|block| block.as_ptr().cast()),
                    PCWSTR(cwd.as_ptr()),
                    &raw const si.StartupInfo,
                    &raw mut pi,
                )
            });
            DeleteProcThreadAttributeList(list);
            created?;
            Ok(pi)
        })();
        let _ = CloseWindowStation(station);
        result
    }
}

#[test]
#[ignore = "Run via restricted_station only"]
#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
fn station_child() -> Result<()> {
    use windows::Win32::{
        Foundation::{ERROR_ACCESS_DENIED, ERROR_SUCCESS, SetLastError},
        UI::WindowsAndMessaging::{ClipCursor, GetClipCursor},
    };
    // SAFETY: only re-request the existing bounds from the isolated test desktop.
    unsafe {
        let name = desktop_name(GetThreadDesktop(GetCurrentThreadId())?)?;
        if !name.starts_with("EverfallTest") {
            return Err("Expected test desktop".into());
        }
        let mut bounds = RECT::default();
        GetClipCursor(&raw mut bounds)?;
        SetLastError(ERROR_SUCCESS);
        match ClipCursor(Some(&raw const bounds)) {
            Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => Ok(()),
            Err(e) => Err(e.into()),
            Ok(()) => Err("Cursor writes still allowed".into()),
        }
    }
}

#[test]
#[ignore = "Requires an interactive session"]
#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
fn restricted_station() -> Result<()> {
    use windows::Win32::{
        Foundation::{CloseHandle, WAIT_OBJECT_0},
        System::Threading::GetExitCodeProcess,
    };
    let path = std::env::current_exe()?;
    let app: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let cwd: Vec<_> = std::env::current_dir()?
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    let mut cmd: Vec<_> = "efm.exe --exact client::desktop::station_child --ignored --nocapture"
        .encode_utf16()
        .chain([0])
        .collect();
    isolated(|desktop, _, _| {
        let pi = spawn_restricted(&app, &mut cmd, &cwd, desktop, None)?;
        // SAFETY: own both returned handles until wait completes.
        unsafe {
            let _owner = OwnedHandle::from_raw_handle(pi.hProcess.0);
            CloseHandle(pi.hThread)?;
            if WaitForSingleObject(pi.hProcess, 10000) != WAIT_OBJECT_0 {
                return Err("Test child timeout".into());
            }
            let mut status = 0;
            GetExitCodeProcess(pi.hProcess, &raw mut status)?;
            if status != 0 {
                return Err(format!("Station test failed: {status}").into());
            }
        }
        Ok(())
    })
}
fn environment(temp: &Path) -> Vec<u16> {
    let mut vars: Vec<_> = std::env::vars_os()
        .filter(|(k, _)| !k.eq_ignore_ascii_case("TEMP") && !k.eq_ignore_ascii_case("TMP"))
        .collect();
    for key in ["TEMP", "TMP"] {
        vars.push((key.into(), temp.as_os_str().to_owned()));
    }
    vars.sort_by_cached_key(|(key, _)| key.to_string_lossy().to_uppercase());
    let mut block = Vec::new();
    for (key, value) in vars {
        block.extend(key.encode_wide());
        block.push(u16::from(b'='));
        block.extend(value.encode_wide());
        block.push(0);
    }
    block.push(0);
    block
}

#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
pub(super) fn launch(
    slot: Slot,
    path: &Path,
    temp: &Path,
    record: impl FnOnce(&Identity) -> Result<()>,
) -> Result<Identity> {
    let bin = path.parent().ok_or("Missing Bin64")?;
    let app: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let cwd: Vec<_> = bin.as_os_str().encode_wide().chain([0]).collect();
    let mut cmd = vec![34];
    cmd.extend(path.as_os_str().encode_wide());
    cmd.extend(
        format!(
            "\" +lc_listWorlds -logfile \"{}\"",
            temp.join("Game.log").display()
        )
        .encode_utf16()
        .chain([0]),
    );
    let env = environment(temp);
    let number = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_micros() as u64;
    on_desktop(&name(slot, number), true, |desktop, _, _| {
        let pi = spawn_restricted(&app, &mut cmd, &cwd, desktop, Some(&env))?;
        // SAFETY: both handles are owned here. Publish the session before the game can create windows.
        unsafe {
            let _owner = OwnedHandle::from_raw_handle(pi.hProcess.0);
            let _thread = OwnedHandle::from_raw_handle(pi.hThread.0);
            let result = (|| -> Result<Identity> {
                let mut id = identity(pi.hProcess, pi.dwProcessId)?;
                id.desktop = number;
                record(&id)?;
                // Bots yield the processor to whatever the user is doing.
                SetPriorityClass(pi.hProcess, BELOW_NORMAL_PRIORITY_CLASS)?;
                if ResumeThread(pi.hThread) == u32::MAX {
                    return Err(windows::core::Error::from_thread().into());
                }
                Ok(id)
            })();
            if result.is_err() {
                TerminateProcess(pi.hProcess, 1)?;
            } else {
                WaitForInputIdle(pi.hProcess, 10000);
            }
            result
        }
    })
}

#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
pub(super) fn window<T>(
    id: &Identity,
    slot: Slot,
    action: impl FnOnce(HWND) -> Result<T>,
) -> Result<T> {
    let find = |desk| {
        largest_window(desk, id.pid)?.ok_or_else(|| -> Box<dyn std::error::Error> {
            format!("Client {slot} has no visible window yet").into()
        })
    };
    if id.manual {
        // SAFETY: borrows this thread's own desktop, which needs no closing.
        return action(find(unsafe { GetThreadDesktop(GetCurrentThreadId())? })?);
    }
    on_desktop(&name(slot, id.desktop), false, |_, desk, _| {
        action(find(desk)?)
    })
}

/// Shows the client's desktop to the user until they press the return bar or Ctrl+F12, `limit`
/// passes, or the client exits. True when the user wants to keep the client.
/// Real devices then reach the game directly, because its desktop is the one receiving input.
#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
pub(super) fn visit(
    id: &Identity,
    slot: Slot,
    process: HANDLE,
    limit: Option<std::time::Duration>,
) -> Result<bool> {
    use crate::bar;
    use std::sync::{
        Arc,
        atomic::{AtomicU8, Ordering::Relaxed},
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_F12};
    struct Home(HDESK);
    impl Drop for Home {
        #[expect(
            clippy::multiple_unsafe_ops_per_block,
            reason = "one Win32 call sequence under one SAFETY argument"
        )]
        fn drop(&mut self) {
            // SAFETY: this guard owns the handle; switching back must happen on every exit path.
            unsafe {
                let _ = SwitchDesktop(self.0);
                let _ = CloseDesktop(self.0);
            }
        }
    }
    on_desktop(&name(slot, id.desktop), false, |_, desk, _| {
        // SAFETY: both desktop handles outlive the loop; key state is a plain query.
        unsafe {
            let home = Home(OpenInputDesktop(
                DESKTOP_CONTROL_FLAGS::default(),
                false,
                DESKTOP_SWITCHDESKTOP,
            )?);
            let choice = Arc::new(AtomicU8::new(bar::WAITING));
            let title = match crate::control::probe(slot) {
                Some(p) => format!("Client {slot}: probe {} attached", p.label),
                None => format!("You control client {slot}"),
            };
            let strip = bar::show(desk, title, Arc::clone(&choice));
            let switched = SwitchDesktop(desk);
            let start = std::time::Instant::now();
            let down = |key: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY| {
                GetAsyncKeyState(i32::from(key.0)) < 0
            };
            while switched.is_ok()
                && WaitForSingleObject(process, 15) == WAIT_TIMEOUT
                && choice.load(Relaxed) == bar::WAITING
                && !(down(VK_CONTROL) && down(VK_F12))
                && limit.is_none_or(|limit| start.elapsed() < limit)
            {}
            drop(home);
            let keep = choice.swap(bar::CLOSE, Relaxed) == bar::KEEP;
            let _ = strip.join();
            switched?;
            Ok(keep)
        }
    })
}

/// Returns the user to the normal desktop if a takeover process died without doing it.
#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
pub(crate) fn home() -> Result<()> {
    // SAFETY: opens the interactive desktop by name and closes the handle after switching.
    unsafe {
        let desk = OpenDesktopW(
            windows::core::w!("Default"),
            DESKTOP_CONTROL_FLAGS::default(),
            false,
            DESKTOP_SWITCHDESKTOP.0,
        )?;
        let result = SwitchDesktop(desk);
        CloseDesktop(desk)?;
        Ok(result?)
    }
}

fn name(slot: Slot, number: u64) -> String {
    format!("Everfall{slot}{number}")
}

pub(super) fn launch_manual(
    path: &Path,
    temp: &Path,
    record: impl FnOnce(&Identity) -> Result<()>,
) -> Result<Identity> {
    use std::os::windows::io::AsRawHandle;
    let child = std::process::Command::new(path)
        .arg("+lc_listWorlds")
        .arg("-logfile")
        .arg(temp.join("Game.log"))
        .current_dir(path.parent().ok_or("Missing Bin64")?)
        .spawn()?;
    let mut id = identity(HANDLE(child.as_raw_handle()), child.id())?;
    id.manual = true;
    record(&id)?;
    Ok(id)
}

#[test]
#[ignore = "Requires an interactive Windows session"]
#[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
fn return_bar_shows_and_answers() -> Result<()> {
    use crate::bar;
    use std::sync::{
        Arc,
        atomic::{AtomicU8, Ordering::Relaxed},
    };
    use windows::Win32::{
        Foundation::WPARAM,
        UI::WindowsAndMessaging::{PostMessageW, WM_LBUTTONUP},
    };
    isolated(|_, desk, _| {
        let choice = Arc::new(AtomicU8::new(bar::WAITING));
        let strip = bar::show(desk, "You control client A".into(), Arc::clone(&choice));
        std::thread::sleep(std::time::Duration::from_millis(500));
        let hwnd = bar::find(desk).ok_or("No return bar")?;
        if let Some(path) = std::env::var_os("EFM_BAR_IMAGE") {
            crate::capture::save(hwnd, Path::new(&path))?;
        }
        // SAFETY: the test owns this window; the point is inside the first button at any scale.
        unsafe {
            let mut rect = RECT::default();
            GetClientRect(hwnd, &raw mut rect)?;
            let (x, y) = (rect.right * 450 / 780, rect.bottom / 2);
            PostMessageW(
                Some(hwnd),
                WM_LBUTTONUP,
                WPARAM(0),
                LPARAM((y << 16 | x) as isize),
            )?;
        }
        strip.join().map_err(|_| "The bar thread failed")?;
        assert_eq!(choice.load(Relaxed), bar::LEAVE);
        Ok(())
    })
}

#[test]
fn temp_block_has_private_paths() {
    let env = environment(Path::new(r"D:\test folder"));
    assert!(env.ends_with(&[0, 0]));
    for key in ["TEMP", "TMP"] {
        let expected: Vec<_> = format!("{key}=D:\\test folder").encode_utf16().collect();
        assert_eq!(env.split(|c| *c == 0).filter(|v| *v == expected).count(), 1);
    }
}
