---
id: finding-2026-12-22-private-desktop-launch-negative-control
date: 2026-12-22
title: Private desktop tests mostly yield negative or partial results; synthetic input reached the world
status: current
replaced_by:
evidence: [live, decompile, static-data, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x1449d6ff0, 0x1471546d0]
cards: []
runs: []
source: research/atlas/meanings.md:4659-4798
---

### 2026-12-22 — Private desktop launch (negative control)

Partial, before world entry. Private build SHA-256
`97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C`.
A test window rendered on a non-input desktop. The private game exited twice
without updating Game.log or yielding a frame; the operator saw a PAK validation
dialog. The second exit code was 1. Cause unknown. No protocol fields tested.
Evidence: `.azoth/logs/desktop-test-20261222-194521.log` and
`.azoth/logs/desktop-test-20261222-194606.log`.

Follow-up on the same build, 2026-12-22 (measured, pre-world only). With
ordinary drive paths the game wrote Game.log. Querying the other thread's
desktop failed with access denied. Reopening the named desktop recovered
three frames and allowed normal close (desktop-test-20261222-195008.log).
Enumerating both desktops by PID in a fresh run found a visible game window
only on the private desktop at the sampled times. Nine 720x450 thumbnails,
eight changes, two black frames, two early enumeration errors, normal close.
Evidence: `.azoth/logs/desktop-test-20261222-195217.log`. No world, input,
focus continuity or AppData isolation claim. No protocol fields changed.

Input follow-up (same private build, partial). The operator saw no game
window but reported a pointer jump. On WinSta0, two jumps of 2238 and 1962 px
coincided with cursor bounds changes. SW_SHOWNOACTIVATE still produced a
bounds change at 27.746 s; the trial requested close and the client exited.
A 35 s no-client control had 2255 samples without a bounds change. Correlation
only: no caller attribution. Window separation does not prove input isolation.
Logs under `.azoth/logs/`: `desktop-test-20261222-195504.log`,
`desktop-test-20261222-195804.log`, `input-baseline-20261222-195845.log`.

Restricted station handle (same private build, measured during startup only).
In a test child, reapplying the current ClipCursor bounds succeeded with
WINSTA_ALL_ACCESS and returned access denied without WINSTA_WRITEATTRIBUTES.
The game inherited only the restricted WinSta0 handle via the process handle
list. PID 33556 on EverfallTest31516: 4151 input samples, no observed bounds
change, threshold jump or foreground acquisition. Ten valid thumbnails,
nine changes, one black frame and two initial enumeration errors. Normal
exit. Evidence: `.azoth/logs/desktop-test-20261222-200209.log`. One run;
no in-world or concurrent input test. This is not a security boundary.

Manager integration (same private build, startup only). The operator reported
no disturbance in the restricted-handle trial. On the next launch, efm start
exited and three independent metrics queries recovered PID 7392. A black
frame preceded two 1440x900 BMP captures, then efm close requested WM_CLOSE
and the process exited. AppData is still shared. No protocol changes.
Evidence: `.azoth/logs/manager-desktop-20261222-200552.log` and
`.azoth/sessions/a-134424399529205515/`.

Private desktop splash input (2026-12-22, measured negative). Private client SHA-256
97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C,
PID 22608. Caddy, gateway and Rust worldd listening on loopback. Posted Enter,
click (720,707), activation notifications followed by Enter, then Space (scan
0x39, 350 ms). The splash remained visible eight seconds after Space; no world
entry observed. Queue acceptance does not prove game input. Raw Input dependence
remains unconfirmed. No wire fields inferred. Evidence: .azoth/logs/manager-input-1797966537817/actions.jsonl
and .azoth/sessions/a-134424401499196212/{1797966592588,1797966701489}.bmp.

Private desktop input routing (2026-12-22, static, partial). Private NewWorld.exe
SHA-256 97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C.
DUMPBIN /imports:user32.dll and /disasm: calls via RegisterRawInputDevices
at VA 0x1462F038C (keyboard, usage page 1, usage 6) and 0x1462F1749 (mouse,
page 1, usage 2) each request one 16-byte RAWINPUTDEVICE, flags 0, target NULL.
Neither requests RIDEV_INPUTSINK. GetRawInputData is imported. This supports a
foreground input path; runtime registration success, subsequent changes and the
specific splash consumer remain unknown. See .azoth/logs/manager-input-1797966537817/actions.jsonl
for the separate negative window-message test. No network fields inferred.

Private desktop WM_INPUT dispatch (static, partial, 2026-12-22). Private SHA-256
97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C.
DUMPBIN /imports:user32.dll and /disasm:nobytes: message 0xFF maps via switch
index 0xFC, entry 11 to VA 0x147136940. GetRawInputData queries size then reads
RID_INPUT at 0x147136957/975 (24-byte header). Dispatch at 0x14713699A passes
the structure to 0x1449D6FF0 with an indirect listener callback. Candidate
receivers at 0x146371E7A and 0x146371F9B require type 1 (keyboard) and 0
(mouse) respectively. Both branch out on NULL GetFocus (0x146371E89 and
0x146371FAA), before accessing scan code/flags/VKey or mouse buttons.
Matches public Lumberyard InputDeviceKeyboard_Windows.cpp and
InputDeviceMouse_Windows.cpp OnRawInputEvent. Listener binding, live thread
focus and splash action mapping unverified. Posted key messages do not
supply an HRAWINPUT. No network fields inferred.

Private desktop local focus (2026-12-22, measured). Private client SHA-256
97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C.
PID 25140, window thread 28000. efm focus (GetGUIThreadInfo) reported the
managed HWND active and focused in all eight samples, including splash and
around a posted Space (900 ms). Splash still visible ~5 s after key release.
Missing window-thread focus alone does not explain that failure. No runtime
evidence of RAWINPUT delivery or which thread consumed the splash action.
Evidence: .azoth/logs/manager-focus-1797967102305/{focus.log,action.json} and
.azoth/sessions/a-134424407120243302/{1797967150335,1797967162379}.bmp.

Private desktop controller exposure (2026-12-22, partial). Private SHA-256
97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C.
PID 28112 had HID.DLL and XInput9_1_0.dll loaded in four samples through
splash; separate XInputGetCapabilities queries returned ERROR_DEVICE_NOT_CONNECTED
for all four indices. Module presence does not establish polling or isolation.
.azoth/logs/manager-pad-1797967735370/{modules,presence}.jsonl;
.azoth/sessions/a-134424413688111734/1797967810690.bmp.
Static GamepadsEnabled reference 0x146392DDC resembles serialization metadata
(size 4, offset 0xE8). Candidate default 4 at 0x1462F225C matches public
Lumberyard InputSystemComponent.cpp; effective runtime value and support for
startup overrides unknown. Private Engine.pak config/game.xml lacked an explicit
GamepadsEnabled string. No input, vibration or memory changes requested by probe.

Private desktop physical controller (2026-12-22, measured negative). Private SHA-256
97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C.
PID 7952, XInput slot 0 present before launch and after both manual trials.
User confirmed short and two-second A/cross presses and no perceived interference.
Splash still displayed after each, window thread focused locally, XInput9_1_0
loaded. No button states recorded. No conclusion about polling, hotplug,
other applications or gameplay isolation. Evidence .azoth/logs/manager-pad-live-1797969062404/
and .azoth/sessions/a-134424426710683426/{1797969113300,1797969183257,1797969214716}.bmp.

Private desktop controller hotplug (2026-12-22, measured at splash only).
Private SHA-256 97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C.
PID 28840. efm controllers recorded XInput slot 0 at 2 ms, empty at 26000 ms,
slot 0 again at 34001 ms. User confirmed reconnect and two-second press with
no perceived interference. Splash still visible afterwards; local window focus
present before and after. No proof of device identity, button delivery, other
application access or in-world isolation. .azoth/logs/manager-hotplug-1797969265233/events.jsonl
and .azoth/sessions/a-134424428729075965/{1797969313465,1797969368897}.bmp.

Private desktop synthetic input (2026-12-22, measured). Private client SHA-256
97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C.
efm redirects three USER32 import entries in the managed process memory only
(file on disk unchanged): GetRawInputData RVA 0x7ECB660, GetCursorPos 0x7ECB540,
GetForegroundWindow 0x7ECB5C8, then posts WM_INPUT whose handle is a 48-byte
RAWINPUT in that process. Space passed the splash, a click on Jugar entered the
world, Tab opened the inventory, left click attacked. everfall-worldd saw W and S
change x/y and mouse deltas change yaw/pitch, also with W held during look.
Mouse look needs the engine to consider its window active: with the raw path alone
yaw stayed -2.6885 while keys and clicks worked. The foreground redirect alone did
not fix it; adding posted WM_ACTIVATE (handler 0x14713686C) and WM_SETFOCUS
(0x1471368E4, calls 0x1471546D0) did. Which of the two messages is needed, and
whether the foreground redirect is needed with them, was not separated.
Separately: everfall-worldd kept the session of a closed client on peer port
27000 and the next client got a connection error until worldd was restarted.
Not tested: two clients at once, the user's devices while in world, right button,
wheel. No wire fields inferred. Evidence: .azoth/logs/manager-inject-1797969639516/ (movement.json,
look.json, actions.jsonl) and .azoth/logs/manager-inject-final-1797970848372/control.json.
