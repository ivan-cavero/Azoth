//! The strip shown on top of a client's desktop, so a person always sees the way back.
#![expect(
    clippy::unreadable_literal,
    reason = "0xRRGGBB colours read as design tools write them"
)]
use crate::client::Result;
use std::{
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering::Relaxed},
    },
    thread::{self, JoinHandle},
};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{
            BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush,
            DEFAULT_CHARSET, DRAW_TEXT_FORMAT, DT_CENTER, DT_LEFT, DT_SINGLELINE, DT_VCENTER,
            DeleteObject, DrawTextW, EndPaint, FillRect, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
            SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
        },
        System::{
            LibraryLoader::GetModuleHandleW,
            StationsAndDesktops::{HDESK, SetThreadDesktop},
        },
        UI::{
            HiDpi::{
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem,
                SetThreadDpiAwarenessContext,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWLP_USERDATA,
                GetSystemMetrics, GetWindowLongPtrW, HWND_TOPMOST, IDC_ARROW, LoadCursorW, MSG,
                MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT, RegisterClassW,
                SM_CXSCREEN, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
                SetWindowLongPtrW, SetWindowPos, ShowWindow, WM_LBUTTONUP, WM_PAINT, WNDCLASSW,
                WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
            },
        },
    },
    core::w,
};

/// What the person chose. Stored in the shared `AtomicU8`.
pub(crate) const WAITING: u8 = 0;
pub(crate) const LEAVE: u8 = 1;
pub(crate) const KEEP: u8 = 2;
/// Set by the owner of the bar to take it down.
pub(crate) const CLOSE: u8 = 3;

const SIZE: (i32, i32) = (780, 46);
const BUTTONS: [(u8, RECT, &str); 2] = [
    (
        LEAVE,
        RECT {
            left: 372,
            top: 8,
            right: 602,
            bottom: 38,
        },
        "Back to my desktop (Ctrl+F12)",
    ),
    (
        KEEP,
        RECT {
            left: 612,
            top: 8,
            right: 770,
            bottom: 38,
        },
        "Leave, keep it mine",
    ),
];

struct Shared {
    choice: Arc<AtomicU8>,
    title: String,
    dpi: i32,
}

/// Runs the strip on its own thread, bound to `desk`. The caller keeps `desk` open until it joins.
pub(crate) fn show(desk: HDESK, title: String, choice: Arc<AtomicU8>) -> JoinHandle<()> {
    let desk = desk.0 as usize;
    thread::spawn(move || {
        if let Err(e) = run(HDESK(desk as _), title, &choice) {
            eprintln!("return bar unavailable: {e}");
        }
    })
}

#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
fn run(desk: HDESK, title: String, choice: &Arc<AtomicU8>) -> Result<()> {
    // SAFETY: this thread owns the window and pumps its messages; `shared` outlives the window.
    unsafe {
        SetThreadDesktop(desk)?;
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let dpi = GetDpiForSystem().cast_signed();
        let shared = Shared {
            choice: Arc::clone(choice),
            title,
            dpi,
        };
        let class = WNDCLASSW {
            lpfnWndProc: Some(message),
            hInstance: GetModuleHandleW(None)?.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: w!("EverfallReturnBar"),
            ..Default::default()
        };
        RegisterClassW(&raw const class);
        let (width, height) = (SIZE.0 * dpi / 96, SIZE.1 * dpi / 96);
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class.lpszClassName,
            w!("Everfall"),
            WS_POPUP,
            (GetSystemMetrics(SM_CXSCREEN) - width) / 2,
            0,
            width,
            height,
            None,
            None,
            Some(class.hInstance),
            None,
        )?;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, &raw const shared as isize);
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        while choice.load(Relaxed) == WAITING {
            let mut msg = MSG::default();
            while PeekMessageW(&raw mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&raw const msg);
            }
            // The game may raise itself above the strip.
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            MsgWaitForMultipleObjects(None, false, 100, QS_ALLINPUT);
        }
        DestroyWindow(hwnd)?;
    }
    Ok(())
}

#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
extern "system" fn message(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: user data is null or the `Shared` that outlives this window on the same thread.
    unsafe {
        let shared = (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Shared).as_ref();
        match (msg, shared) {
            (WM_PAINT, Some(shared)) => {
                paint(hwnd, shared);
                LRESULT(0)
            }
            (WM_LBUTTONUP, Some(shared)) => {
                let point = [lparam.0 as i16, (lparam.0 >> 16) as i16]
                    .map(|v| i32::from(v) * 96 / shared.dpi);
                if let Some(choice) = hit(point) {
                    shared.choice.store(choice, Relaxed);
                }
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

fn hit([x, y]: [i32; 2]) -> Option<u8> {
    BUTTONS
        .iter()
        .find(|(_, r, _)| (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y))
        .map(|b| b.0)
}

/// `0xRRGGBB` to the order GDI wants.
fn color(rgb: u32) -> COLORREF {
    COLORREF(rgb.swap_bytes() >> 8)
}

/// SAFETY: called from `message` for `WM_PAINT` with the window's own thread.
#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
unsafe fn paint(hwnd: HWND, shared: &Shared) {
    let px = |v: i32| v * shared.dpi / 96;
    let scale = |r: RECT| RECT {
        left: px(r.left),
        top: px(r.top),
        right: px(r.right),
        bottom: px(r.bottom),
    };
    // SAFETY: the paint DC and every GDI object live until the end of this block.
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &raw mut ps);
        let fill = |rect: RECT, rgb: u32| {
            let brush = CreateSolidBrush(color(rgb));
            FillRect(dc, &raw const rect, brush);
            let _ = DeleteObject(brush.into());
        };
        let font = CreateFontW(
            -px(14),
            0,
            0,
            0,
            600,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            w!("Segoe UI"),
        );
        let old = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        let write = |text: &str, mut rect: RECT, rgb: u32, align: DRAW_TEXT_FORMAT| {
            let mut wide: Vec<u16> = text.encode_utf16().collect();
            SetTextColor(dc, color(rgb));
            DrawTextW(
                dc,
                &mut wide,
                &raw mut rect,
                align | DT_VCENTER | DT_SINGLELINE,
            );
        };
        fill(
            scale(RECT {
                left: 0,
                top: 0,
                right: SIZE.0,
                bottom: SIZE.1,
            }),
            0x15120d,
        );
        fill(
            scale(RECT {
                left: 0,
                top: SIZE.1 - 2,
                right: SIZE.0,
                bottom: SIZE.1,
            }),
            0xd6ae66,
        );
        write(
            &shared.title,
            scale(RECT {
                left: 16,
                top: 0,
                right: 366,
                bottom: SIZE.1,
            }),
            0xf0e6cf,
            DT_LEFT,
        );
        for (choice, rect, text) in BUTTONS {
            let (back, ink) = if choice == LEAVE {
                (0xd6ae66, 0x1a150c)
            } else {
                (0x322a1d, 0xf0e6cf)
            };
            fill(scale(rect), back);
            write(text, scale(rect), ink, DT_CENTER);
        }
        SelectObject(dc, old);
        let _ = DeleteObject(font.into());
        let _ = EndPaint(hwnd, &raw const ps);
    }
}

/// The strip window on `desk`, for tests.
#[cfg(test)]
pub(crate) fn find(desk: HDESK) -> Option<HWND> {
    use windows::Win32::{
        System::StationsAndDesktops::EnumDesktopWindows, UI::WindowsAndMessaging::GetClassNameW,
    };
    #[expect(
        clippy::multiple_unsafe_ops_per_block,
        reason = "one Win32 call sequence under one SAFETY argument"
    )]
    extern "system" fn each(hwnd: HWND, out: LPARAM) -> windows::core::BOOL {
        let mut name = [0; 32];
        // SAFETY: `out` is the caller's Option, alive during the enumeration.
        unsafe {
            let len = GetClassNameW(hwnd, &mut name) as usize;
            if String::from_utf16_lossy(&name[..len]) == "EverfallReturnBar" {
                *(out.0 as *mut Option<HWND>) = Some(hwnd);
            }
        }
        true.into()
    }
    let mut found = None;
    // SAFETY: the desktop handle is open and `found` outlives the call.
    unsafe {
        let _ = EnumDesktopWindows(Some(desk), Some(each), LPARAM(&raw mut found as isize));
    }
    found
}

#[test]
fn only_the_buttons_react() {
    assert_eq!(hit([400, 20]), Some(LEAVE));
    assert_eq!(hit([700, 20]), Some(KEEP));
    assert_eq!(hit([607, 20]), None);
    assert_eq!(hit([400, 2]), None);
}
