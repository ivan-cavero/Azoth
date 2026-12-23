use crate::{
    client::{Result, Slot, window},
    control::require_ai,
    progress::Stage,
    raw::{Channel, Event},
};
use std::{
    thread,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{ERROR_DEVICE_NOT_CONNECTED, ERROR_SUCCESS, POINT, RECT, WIN32_ERROR},
    Graphics::Gdi::ClientToScreen,
    UI::{
        Input::KeyboardAndMouse::{
            MAPVK_VK_TO_VSC, MAPVK_VSC_TO_VK_EX, MapVirtualKeyW, VIRTUAL_KEY, VK_DOWN, VK_ESCAPE,
            VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB,
            VK_UP, VkKeyScanW,
        },
        WindowsAndMessaging::{
            AdjustWindowRectEx, GUITHREADINFO, GWL_EXSTYLE, GWL_STYLE, GetClientRect,
            GetGUIThreadInfo, GetWindowLongW, GetWindowThreadProcessId, SWP_ASYNCWINDOWPOS,
            SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SetWindowPos, WINDOW_EX_STYLE, WINDOW_STYLE,
        },
    },
};

#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
pub(crate) fn focus(slot: Slot) -> Result<serde_json::Value> {
    window(slot, |hwnd, _, pid| {
        let mut owner = 0;
        let mut info = GUITHREADINFO {
            cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: query only the managed window's thread with an initialized output buffer.
        unsafe {
            let tid = GetWindowThreadProcessId(hwnd, Some(&raw mut owner));
            if tid == 0 || owner != pid {
                return Err("Client window expired".into());
            }
            GetGUIThreadInfo(tid, &raw mut info)?;
            Ok(
                serde_json::json!({"pid":pid,"thread":tid,"active":info.hwndActive==hwnd,
                "focus":if info.hwndFocus==hwnd {"client"}else if info.hwndFocus.0.is_null() {"none"}else{"other"},
                "capture":info.hwndCapture==hwnd}),
            )
        }
    })
}

fn point(x: i32, y: i32, rect: RECT) -> Result<POINT> {
    if x < 0 || y < 0 || x >= rect.right || y >= rect.bottom {
        return Err("Point outside client area".into());
    }
    Ok(POINT { x, y })
}

/// One keyboard event as Raw Input sees it: the scan code is what the game reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Code {
    vk: u16,
    scan: u16,
    extended: bool,
}

fn code(name: &str) -> Option<Code> {
    let named = match name.to_ascii_lowercase().as_str() {
        "space" => Some(VK_SPACE),
        "enter" => Some(VK_RETURN),
        "esc" => Some(VK_ESCAPE),
        "tab" => Some(VK_TAB),
        "shift" => Some(VK_LSHIFT),
        "ctrl" => Some(VK_LCONTROL),
        "alt" => Some(VK_LMENU),
        "up" => Some(VK_UP),
        "down" => Some(VK_DOWN),
        "left" => Some(VK_LEFT),
        "right" => Some(VK_RIGHT),
        _ => match *name.as_bytes() {
            [c] if c.is_ascii_alphanumeric() => Some(VIRTUAL_KEY(c.to_ascii_uppercase().into())),
            _ => None,
        },
    };
    if let Some(vk) = named {
        // SAFETY: pure lookup in the active keyboard layout.
        let scan = unsafe { MapVirtualKeyW(vk.0.into(), MAPVK_VK_TO_VSC) } as u16;
        let extended = matches!(vk, VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT);
        return Some(Code {
            vk: vk.0,
            scan,
            extended,
        });
    }
    // Raw Input MakeCode is one byte; only E0 extends it. A bare 0xE1 is a literal scan
    // byte (not extended), while E1-prefixed extended codes are rejected.
    if let Some(hex) = name.strip_prefix("0x").or_else(|| name.strip_prefix("0X")) {
        let raw = u16::from_str_radix(hex, 16).ok()?;
        let (scan, extended) = if (0x01..=0xff).contains(&raw) {
            (raw, false)
        } else if (0xe0_01..=0xe0_ff).contains(&raw) {
            (raw & 0xff, true)
        } else {
            return None;
        };
        let mapped = if extended {
            u32::from(0xe000 | scan)
        } else {
            u32::from(scan)
        };
        // SAFETY: pure lookup in the active keyboard layout.
        let vk = unsafe { MapVirtualKeyW(mapped, MAPVK_VSC_TO_VK_EX) } as u16;
        return Some(Code { vk, scan, extended });
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Keystroke {
    code: Code,
    shift: bool,
}

/// Text is sent as Raw Input scan codes with Shift when the active layout needs it: the game
/// ignores posted `WM_KEYDOWN`/`WM_CHAR` (research/docs/LESSONS.md, 2026-09-19) and reads
/// Raw Input, but no live test yet proves whether its console accepts these injected keys or
/// would need `SendInput`'s `KEYEVENTF_UNICODE`. Characters with no key in the active layout
/// are rejected before anything is sent.
fn translate_text(text: &str) -> Result<Vec<Keystroke>> {
    let mut strokes = Vec::new();
    for ch in text.chars() {
        let unit = u16::try_from(u32::from(ch))
            .map_err(|_| format!("Character {ch:?} has no key in the active keyboard layout"))?;
        // SAFETY: pure lookup in the active keyboard layout.
        let mapped = unsafe { VkKeyScanW(unit) };
        if mapped == -1 {
            return Err(
                format!("Character {ch:?} has no key in the active keyboard layout").into(),
            );
        }
        let mapped = mapped as u16;
        let state = mapped >> 8;
        if state & !1 != 0 {
            return Err(
                format!("Character {ch:?} needs Ctrl or Alt, which text does not send").into(),
            );
        }
        let vk = VIRTUAL_KEY(mapped & 0xff);
        // SAFETY: pure lookup in the active keyboard layout.
        let scan = unsafe { MapVirtualKeyW(vk.0.into(), MAPVK_VK_TO_VSC) } as u16;
        if scan == 0 {
            return Err(format!("Character {ch:?} has no scan code").into());
        }
        strokes.push(Keystroke {
            code: Code {
                vk: vk.0,
                scan,
                extended: false,
            },
            shift: state & 1 != 0,
        });
    }
    Ok(strokes)
}

/// Waits while the AI still owns the client. Returns early, with an error, on a takeover.
pub(crate) fn hold(slot: Slot, ms: u64) -> Result<()> {
    let end = Instant::now() + Duration::from_millis(ms);
    loop {
        require_ai(slot)?;
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(());
        }
        thread::sleep(left.min(Duration::from_millis(15)));
    }
}

fn press(channel: &Channel, slot: Slot, down: &Event, up: &Event, ms: u64) -> Result<()> {
    channel.send(down)?;
    let held = hold(slot, ms);
    // Always released, also when the hold was cut short.
    channel.send(up)?;
    held
}

fn type_text(channel: &Channel, slot: Slot, strokes: &[Keystroke]) -> Result<()> {
    let shift = code("shift").ok_or("No shift key in the active keyboard layout")?;
    let shift_event = |down| Event::Key {
        vk: shift.vk,
        scan: shift.scan,
        extended: shift.extended,
        down,
    };
    for stroke in strokes {
        let event = |down| Event::Key {
            vk: stroke.code.vk,
            scan: stroke.code.scan,
            extended: stroke.code.extended,
            down,
        };
        if stroke.shift {
            channel.send(&shift_event(true))?;
        }
        let result = press(channel, slot, &event(true), &event(false), 20);
        if stroke.shift {
            // Always release Shift, also when the key hold was cut short.
            let released = channel.send(&shift_event(false));
            result?;
            released?;
        } else {
            result?;
        }
        hold(slot, 30)?;
    }
    Ok(())
}

/// AI input. Everything here is refused while a person holds the client.
pub(crate) fn post(command: &str, slot: Slot, args: &[String]) -> Result<()> {
    // Validate the whole string first: a character without a key must not type half of it.
    let strokes = match (command, args) {
        ("text", [text]) => Some(translate_text(text)?),
        _ => None,
    };
    require_ai(slot)?;
    window(slot, |hwnd, _, pid| {
        let channel = Channel::open(hwnd, pid)?;
        let mouse = |buttons| Event::Mouse {
            buttons,
            wheel: 0,
            dx: 0,
            dy: 0,
        };
        let aim = |x: &str, y: &str| -> Result<()> {
            let mut rect = RECT::default();
            // SAFETY: window verified ownership and rect is writable.
            unsafe { GetClientRect(hwnd, &raw mut rect)? }
            let mut at = point(x.parse()?, y.parse()?, rect)?;
            // SAFETY: same verified window; at is writable.
            if !unsafe { ClientToScreen(hwnd, &raw mut at) }.as_bool() {
                return Err("Client window expired".into());
            }
            channel.cursor(at)?;
            channel.send(&mouse(0))
        };
        match (command, args) {
            ("move", [x, y]) => aim(x, y),
            ("click" | "rclick", [x, y]) => {
                aim(x, y)?;
                hold(slot, 120)?;
                let (down, up) = if command == "click" { (1, 2) } else { (4, 8) };
                press(&channel, slot, &mouse(down), &mouse(up), 120)
            }
            ("button", [name, ms]) => {
                let (down, up) = match name.as_str() {
                    "left" => (1, 2),
                    "right" => (4, 8),
                    "middle" => (16, 32),
                    _ => return Err("Expected left, right or middle".into()),
                };
                press(&channel, slot, &mouse(down), &mouse(up), duration(ms)?)
            }
            ("wheel", [steps]) => channel.send(&Event::Mouse {
                buttons: 0x400,
                wheel: steps.parse::<i16>()?.checked_mul(120).ok_or("Too many steps")?,
                dx: 0,
                dy: 0,
            }),
            ("look", [dx, dy]) => {
                channel.release_cursor()?;
                channel.send(&Event::Mouse { buttons: 0, wheel: 0, dx: dx.parse()?, dy: dy.parse()? })
            }
            ("key", [name, ms]) => {
                let code = code(name)
                    .ok_or("Expected a letter, digit, named key such as space, or scan code 0xNN")?;
                let event = |down| Event::Key {
                    vk: code.vk,
                    scan: code.scan,
                    extended: code.extended,
                    down,
                };
                press(&channel, slot, &event(true), &event(false), duration(ms)?)
            }
            ("text", [_]) => type_text(
                &channel,
                slot,
                strokes.as_ref().ok_or("text needs a string")?,
            ),
            _ => Err("Usage: efm key|button NAME MS, text STRING, click|rclick|move X Y, look DX DY, wheel STEPS (client first)".into()),
        }
    })
}

fn duration(ms: &str) -> Result<u64> {
    let ms = ms.parse()?;
    if !(30..=5000).contains(&ms) {
        return Err("Duration must be 30–5000 ms".into());
    }
    Ok(ms)
}

/// The client opens its game socket (local port 27000 and up) when it starts entering a world.
/// The world server sees the same port, which is how its log lines are matched to a client.
#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
pub(crate) fn port(pid: u32) -> Result<Option<u16>> {
    use windows::Win32::{
        NetworkManagement::IpHelper::{GetExtendedUdpTable, UDP_TABLE_OWNER_PID},
        Networking::WinSock::AF_INET,
    };
    let mut size = 0;
    // SAFETY: first call only reports the size; the second fills an aligned buffer of that size.
    unsafe {
        GetExtendedUdpTable(
            None,
            &raw mut size,
            false,
            AF_INET.0.into(),
            UDP_TABLE_OWNER_PID,
            0,
        );
        let mut words = vec![0u32; size as usize / 4 + 64];
        size = words.len() as u32 * 4;
        let status = GetExtendedUdpTable(
            Some(words.as_mut_ptr().cast()),
            &raw mut size,
            false,
            AF_INET.0.into(),
            UDP_TABLE_OWNER_PID,
            0,
        );
        if status != 0 {
            return Err(format!("UDP table unavailable: {status}").into());
        }
        // Rows of address, port in network order, owner.
        let rows = words[0] as usize;
        Ok(words[1..]
            .as_chunks::<3>()
            .0
            .iter()
            .take(rows)
            .map(|[_, port, owner]| (u16::from_be(*port as u16), *owner))
            .find(|(port, owner)| *owner == pid && (27000..27100).contains(port))
            .map(|(port, _)| port))
    }
}

/// Shrinks a bot's window. Its saved resolution is shared with the user's own settings,
/// so the size is set on the window and not in the game.
#[expect(
    clippy::multiple_unsafe_ops_per_block,
    reason = "one Win32 call sequence under one SAFETY argument"
)]
pub(crate) fn fit(slot: Slot) -> Result<()> {
    window(slot, |hwnd, _, _| {
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 1280,
            bottom: 720,
        };
        // SAFETY: verified window, writable rect; the asynchronous flag never waits for the game.
        unsafe {
            let style = WINDOW_STYLE(GetWindowLongW(hwnd, GWL_STYLE) as u32);
            let ex = WINDOW_EX_STYLE(GetWindowLongW(hwnd, GWL_EXSTYLE) as u32);
            AdjustWindowRectEx(&raw mut rect, style, false, ex)?;
            let flags = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
            Ok(SetWindowPos(
                hwnd,
                None,
                0,
                0,
                rect.right - rect.left,
                rect.bottom - rect.top,
                flags,
            )?)
        }
    })
}

/// How many frames the game may draw without reacting before the same input is tried again.
/// Counted in frames, not seconds: a slow client gets proportionally longer.
const REACTION_FRAMES: u32 = 20;

/// How long a stage may last before a person or an agent has to look at it: this many frames
/// and also this many seconds. Frames give a slow client more time; seconds cover loading
/// screens, which draw without a limit. `None` while the game may not draw at all.
#[expect(
    clippy::match_same_arms,
    reason = "each stage keeps its own measured note"
)]
fn patience(stage: Stage) -> Option<(u32, u64)> {
    match stage {
        // Loading bar, logos and then the title itself: 15 s when nothing is wrong.
        Stage::Title => Some((900, 45)),
        // Play normally works at the first or second press. More could press something else.
        Stage::Menu => Some((5 * REACTION_FRAMES, 5)),
        Stage::Queue | Stage::EnteringWorld => Some((900, 45)),
        // No frames are counted behind the loading screen, so only `NO_FRAMES` applies there.
        Stage::LoadingWorld => None,
        Stage::Starting | Stage::InWorld | Stage::Disconnected | Stage::Closing => None,
    }
}
/// The loading bar finishes filling over the first 31 to 37 frames after loading.
const WORLD_FRAMES: u32 = 60;
/// Without frames to count, only the clock can tell that the game hangs.
const NO_FRAMES: Duration = Duration::from_secs(300);

/// Goes from any point after launch into the world, one confirmed step at a time.
/// Play is pressed only at the menu: pressing it again in the queue asks to leave it.
/// When the game does not follow (a welcome message, first-time setup, an error), it stops
/// pressing and hands over with a picture. Calling it again continues from wherever it is.
pub(crate) fn enter_world(slot: Slot) -> Result<String> {
    let mut stage = None;
    let mut changed = Instant::now();
    let mut first: Option<u32> = None;
    let mut pressed: Option<u32> = None;
    let mut last: Option<u32> = None;
    crate::progress::clear_attention(slot)?;
    loop {
        let now = crate::progress::read(slot)?;
        if stage != Some(now.stage) {
            (stage, changed) = (Some(now.stage), Instant::now());
            (first, pressed, last) = (None, None, None);
        }
        match now.stage {
            Stage::InWorld => {
                // The log is up to a second ahead of the screen. The count stands still while
                // loading, then catches up in one jump: only frames after that show the world.
                let frame = crate::raw::frames(crate::client::pid(slot)?)?;
                if last.is_none_or(|at| frame.wrapping_sub(at) >= REACTION_FRAMES) {
                    first = Some(frame);
                }
                last = Some(frame);
                if first.is_some_and(|at| frame.wrapping_sub(at) >= WORLD_FRAMES) {
                    fit(slot)?;
                    let seconds = now.seconds_to_world.unwrap_or_default();
                    let picture = crate::capture::capture(slot)?;
                    return Ok(format!(
                        "In the world {seconds:.1} s after launch. A message may still be open, look at {picture}"
                    ));
                }
            }
            Stage::Disconnected => {
                return Err(format!(
                    "disconnected: Client {slot} lost the server. Run `efm restart {slot}`"
                )
                .into());
            }
            Stage::Closing => return Err(format!("Client {slot} is closing").into()),
            Stage::Starting => {}
            Stage::Title
            | Stage::Menu
            | Stage::Queue
            | Stage::EnteringWorld
            | Stage::LoadingWorld => {
                let frame = crate::raw::frames(crate::client::pid(slot)?)?;
                // The game restarts its count once while loading.
                if first.is_none_or(|at| frame < at) {
                    (first, pressed) = (Some(frame), None);
                }
                let drawn = frame - first.unwrap_or(frame);
                if patience(now.stage).is_some_and(|(frames, seconds)| {
                    drawn >= frames && changed.elapsed() >= Duration::from_secs(seconds)
                }) {
                    return hand_over(slot, now.stage);
                }
                if pressed.is_none_or(|at| frame.wrapping_sub(at) >= REACTION_FRAMES) {
                    pressed = Some(frame);
                    match now.stage {
                        Stage::Title => post("key", slot, &["space".into(), "100".into()])?,
                        Stage::Menu => press_play(slot)?,
                        _ => {}
                    }
                }
            }
        }
        if changed.elapsed() > NO_FRAMES {
            return hand_over(slot, now.stage);
        }
        hold(slot, 50)?;
    }
}

fn hand_over(slot: Slot, stage: Stage) -> Result<String> {
    let picture = crate::capture::capture(slot).unwrap_or_else(|e| format!("no picture: {e}"));
    let place = stage.text();
    crate::progress::set_attention(slot, &format!("{place}, but the game does not continue"))?;
    Err(format!(
        "needs_you: {place}, but the game does not continue. Look at {picture}, answer what it shows \
         with click, key or look, check with capture, and run `efm enter {slot}` to go on"
    )
    .into())
}
fn press_play(slot: Slot) -> Result<()> {
    let play = window(slot, |hwnd, _, _| {
        let mut rect = RECT::default();
        // SAFETY: verified window and writable rect.
        unsafe { GetClientRect(hwnd, &raw mut rect)? }
        // Button position measured at 1440x900.
        Ok([rect.right * 868 / 1000, rect.bottom * 829 / 1000].map(|v| v.to_string()))
    })?;
    post("click", slot, &play)
}

fn verb(command: &str) -> &'static str {
    match command {
        "click" => "Click",
        "rclick" => "Right click",
        _ => "Move the pointer to",
    }
}

/// What a command does in the game, for the log.
pub(crate) fn describe(command: &str, args: &[String]) -> String {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let seconds = |ms: &str| ms.parse::<f64>().map_or(0., |ms| ms / 1000.);
    match (command, &words[..]) {
        ("key", [key, ms]) => {
            if key.starts_with("0x") || key.starts_with("0X") {
                return format!("Press scan {key} for {:.1} s", seconds(ms));
            }
            let action = match key.to_ascii_lowercase().as_str() {
                "w" => "Walk forward",
                "s" => "Walk back",
                "a" => "Walk left",
                "d" => "Walk right",
                "space" => "Jump or continue (space)",
                "tab" => "Inventory (tab)",
                "e" => "Interact (e)",
                "esc" => "Close or open menu (esc)",
                _ => return format!("Press {key} for {:.1} s", seconds(ms)),
            };
            format!("{action} for {:.1} s", seconds(ms))
        }
        ("text", [text]) => format!("Type {} characters", text.encode_utf16().count()),
        ("button", [name, ms]) => format!("Hold {name} mouse button for {:.1} s", seconds(ms)),
        ("look", [dx, dy]) => {
            let side = |v: &str, less: &str, more: &str| {
                let v: i32 = v.parse().unwrap_or(0);
                (v != 0).then(|| format!("{} {}", if v < 0 { less } else { more }, v.abs()))
            };
            let turns: Vec<_> = [side(dx, "left", "right"), side(dy, "up", "down")]
                .into_iter()
                .flatten()
                .collect();
            format!("Look {}", turns.join(", "))
        }
        ("wheel", [steps]) => format!("Scroll {steps}"),
        ("click" | "rclick" | "move", [x, y]) => format!("{} {x}, {y}", verb(command)),
        _ => format!("{command} {}", words.join(" ")),
    }
}

#[test]
fn commands_read_as_actions() {
    let say = |command: &str, args: &[&str]| {
        describe(
            command,
            &args
                .iter()
                .map(std::string::ToString::to_string)
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(say("key", &["w", "1500"]), "Walk forward for 1.5 s");
    assert_eq!(say("key", &["0x29", "100"]), "Press scan 0x29 for 0.1 s");
    assert_eq!(say("text", &["abc"]), "Type 3 characters");
    assert_eq!(say("look", &["-400", "20"]), "Look left 400, down 20");
    assert_eq!(say("click", &["10", "20"]), "Click 10, 20");
}
#[test]
fn scan_codes_accept_one_byte_or_e0_extended_only() {
    let space = code("0x39").expect("scan code");
    assert_eq!((space.scan, space.extended), (0x39, false));
    assert_eq!(code("space").expect("named key").scan, 0x39);
    let enter = code("0x1c").expect("plain scan");
    assert_eq!((enter.scan, enter.extended, enter.vk), (0x1c, false, 0x0d));
    let numpad_enter = code("0xE01C").expect("extended scan");
    assert_eq!(
        (numpad_enter.scan, numpad_enter.extended, numpad_enter.vk),
        (0x1c, true, 0x0d)
    );
    // A bare 0xE1 is a literal scan byte, not an extended prefix.
    let bare = code("0xE1").expect("literal E1 scan byte");
    assert_eq!((bare.scan, bare.extended), (0xE1, false));
    for accepted in ["0x01", "0xFF", "0xE001", "0xE0FF"] {
        assert!(code(accepted).is_some(), "{accepted} should be accepted");
    }
    for rejected in [
        "0x", "0x0", "0x00", "0x0100", "0xE000", "0xE100", "0xE1FF", "0xFFFF", "0x10000",
    ] {
        assert!(code(rejected).is_none(), "{rejected} should be rejected");
    }
    assert!(code("~").is_none());
    assert_eq!(code("space").expect("space").vk, VK_SPACE.0);
}

#[test]
#[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
fn text_translates_to_real_keys_with_shift() -> Result<()> {
    // SAFETY: pure lookup in the active keyboard layout.
    let scan_of = |vk: u16| unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC) } as u16;
    let lower = translate_text("h")?;
    assert_eq!(lower.len(), 1);
    assert!(!lower[0].shift);
    assert_eq!(lower[0].code.scan, scan_of(u16::from(b'H')));
    assert_eq!(lower[0].code.vk, u16::from(b'H'));
    let upper = translate_text("H")?;
    assert!(upper[0].shift);
    assert_eq!(upper[0].code, lower[0].code);
    let digit = translate_text("1")?;
    assert!(!digit[0].shift);
    assert_eq!(digit[0].code.scan, scan_of(u16::from(b'1')));
    let space = translate_text(" ")?;
    assert!(!space[0].shift);
    assert_eq!(space[0].code.scan, code("space").expect("space").scan);
    let unsupported = translate_text("he中llo");
    assert!(unsupported.is_err(), "unsupported character must fail");
    Ok(())
}
#[test]
fn bounds_exclude_edges() {
    let rect = RECT {
        right: 1440,
        bottom: 900,
        ..Default::default()
    };
    assert_eq!(point(1439, 899, rect).unwrap(), POINT { x: 1439, y: 899 });
    for (x, y) in [(-1, 0), (0, -1), (1440, 0), (0, 900)] {
        assert!(point(x, y, rect).is_err());
    }
}

fn connected_slots(statuses: impl IntoIterator<Item = u32>) -> Result<Vec<usize>> {
    let mut slots = Vec::new();
    for (index, status) in statuses.into_iter().enumerate() {
        match WIN32_ERROR(status) {
            ERROR_SUCCESS => slots.push(index),
            ERROR_DEVICE_NOT_CONNECTED => (),
            _ => return Err(format!("XInput slot {index}: error {status}").into()),
        }
    }
    Ok(slots)
}

pub(crate) fn controllers(seconds: u32) -> Result<()> {
    use windows::Win32::UI::Input::XboxController::{
        XINPUT_CAPABILITIES, XINPUT_FLAG, XInputGetCapabilities, XUSER_MAX_COUNT,
    };
    if seconds > 300 {
        return Err("Expected 0–300 seconds".into());
    }
    let start = std::time::Instant::now();
    let mut previous = None;
    for sample in 0..=seconds {
        thread::sleep(Duration::from_secs(u64::from(sample)).saturating_sub(start.elapsed()));
        let slots = connected_slots((0..XUSER_MAX_COUNT).map(|index| {
            let mut caps = XINPUT_CAPABILITIES::default();
            // SAFETY: index is within XInput's range and caps is a writable output buffer.
            unsafe { XInputGetCapabilities(index, XINPUT_FLAG(0), &raw mut caps) }
        }))?;
        if previous.as_ref() != Some(&slots) {
            println!(
                "{}",
                serde_json::json!({"elapsed_ms":start.elapsed().as_millis(),"xinput_slots":slots})
            );
            previous = Some(slots);
        }
    }
    Ok(())
}

#[test]
#[expect(clippy::panic_in_result_fn, reason = "a failed assertion is the test")]
fn disconnected_slots_do_not_shift_indices() -> Result<()> {
    use windows::Win32::Foundation::ERROR_ACCESS_DENIED;
    let absent = ERROR_DEVICE_NOT_CONNECTED.0;
    assert_eq!(connected_slots([absent, 0, absent, 0])?, [1, 3]);
    assert!(connected_slots([absent; 4])?.is_empty());
    assert!(connected_slots([0, ERROR_ACCESS_DENIED.0]).is_err());
    Ok(())
}
