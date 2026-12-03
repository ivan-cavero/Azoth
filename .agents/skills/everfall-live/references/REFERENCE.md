# Live session reference

Measured method moved here from the retired `azoth-live-debug` and
`azoth-computer-use` skills. `SKILL.md` is the procedure; this is the detail.

## Clean A/B attempts

Use for an explicitly requested local client or world-server A/B experiment.
This skill does not authorize starting the game, sending input, changing
Windows routing, or attaching instrumentation when the task is only static
analysis or repository cleanup.

## Before an attempt

- Read `STATUS.md`, `research/docs/WORLD-DEBUGGING.md`, and the relevant
  entries in `research/atlas/levers.md`.
- Identify one question and one variable. Prefer static analysis, captured
  server logs, or an existing fixture if they can answer it without a game
  restart.
- Revalidate the installed build and confirm EAC is inactive before any
  Frida/debugger/memory operation. If the state is uncertain, use static and
  server-side evidence instead.
- Keep official routing and the private client separate. Do not change host
  routing or launch the game unless the user asked for that live operation.
- Check the host route with `python ef.py mode status`; separately verify that
  only one gateway, world server, and Caddy process is serving the attempt.

## Measure one clean attempt

- Each world A/B variant needs a fresh `NewWorld.exe`; the failed client does
  not recreate its `ClientContext` for another attempt.
- Record the process id and the `%LOCALAPPDATA%\AGS\New World\Game.log`
  boundary. The game ignores the launcher's `LOCALAPPDATA` override, so the log
  is under the real profile, not `private-client/profile/`; see
  [`PRIVATE-CLIENT-RUNBOOK.md`](../../../../research/docs/PRIVATE-CLIENT-RUNBOOK.md). Treat counters as
  meaningful only after the log shows
  `ProcessPendingReliableMsgQueue processing 26 messages`.
- Set `AZOTH_LOG_RAW=1` on the world server when distinguishing missing UDP
  packets from DTLS rejection. The combined `ef.py dev` process does not inherit
  ad hoc environment changes made in another shell.
- Snapshot a run with `scripts/session/capture-world-run.py`. Do not truncate or rewrite
  an append-only traffic log while its service is running.
- For screenshots, run `scripts/gui/shrink-image.py` before opening the image.

## Close the loop

Compare the single changed variable against the baseline and state which layer
the evidence reaches: UDP, DTLS, Carrier ACK, application reader, bundle,
entity/component creation, or local-player behavior. Update the focused atlas
entry or symbol record immediately. If the predicted signal did not occur,
check that the attempt and instrumentation were live before rejecting the
hypothesis. Do not start another variant until that discrepancy is explained.

## Driving the game window

Use this skill to interact with the running New World window: enter the world,
press keys, click UI, capture what the player sees, and measure whether the
scene changed. It complements (never bypasses) the EAC rules in
the section above and `research/docs/EAC.md`.

## Decide with state, observe with pixels

A screenshot is a lossy, expensive observation; a state signal is cheap and
exact. Before capturing pixels, check whether the answer already exists:

- `Game.log` (client state machine, RMIs, warnings) — ingest with
  `python ef.py re ingest-log`.
- `services/gateway/traffic.jsonl` / world `rep_traffic.jsonl` (what the
  client actually sent/received).
- Probe counters (`python ef.py probe list`) for component/function facts.

Take a screenshot only when the question is visual (did the menu open, is the
character rendered, did the view move). Never decide "the game ignored input"
from pixels alone when a log line or counter can settle it.

## Input channels (measured, in preference order)

| Channel | Tool | Use for | Do not use for |
| --- | --- | --- | --- |
| Window messages | `scripts/gui/post-input.py` | Keys/clicks without stealing the user's focus or cursor | Anything the engine reads via Raw Input (movement may not register) |
| Real SendInput keys | `scripts/gui/send-input.py` | Console (`~` = VK 0xC0), text, single keys the game ignores via messages | Holding a key |
| Real SendInput hold | `scripts/gui/hold-key.py` | Movement (W = scan `0x11` / VK `0x57`), ~1.5 s holds | Single menu keys (overkill) |
| Real SendInput click | `scripts/gui/click-window.py` | Game UI buttons (window-local x y) | — |
| orca computer | harness skill | Other apps (browsers, editors) | The game: its press-key cannot hold, lacks `~`, and its clicks do not reach a Raw Input window |

The game reads Raw Input; only `SendInput` with a real scan code reaches its
movement path. Window-posted input reaches menus but may not reach movement —
verify per action, one variable at a time.

## Focus: the step everyone skips

`SetForegroundWindow` is refused unless the caller is foreground; a synthetic
key then lands in whatever window the user is in (measured 2026-10-04: an
entire "W does not move" round went to Discord). Always:

1. `python scripts/gui/focus-window.py "<title substring>" --check` — refuses if
   focus failed; never send input after a refused focus.
2. Send the input.
3. Verify the effect on state (log/counter) or a fresh screenshot.

The user shares this machine. Prefer `post-input.py` when the user may be
typing; use focus-stealing channels only for the measured action, then release.

## Screenshot pipeline

1. `python ef.py shot <out.png>` — captures the game window (PrintWindow; no
   focus steal).
2. `python scripts/gui/shrink-image.py <capture.png>` — ALWAYS; never read the
   raw PNG.
3. Read the shrunk image. It is scaled: map any coordinate back
   (`window_x = shrunk_x * window_width / shrunk_width`) before passing
   window-local coordinates to `click-window.py`.
4. Coordinates expire: after any action that changes the screen, re-capture
   before clicking again. Never click from a stale frame.

## Measure change, do not eyeball it

For "did X change the screen" questions, use `scripts/gui/bmp-diff.py` on before/
after captures and report the motion ratio; the repo threshold for "no
movement" is ~0.12–0.13x. One action per measurement, fresh captures both
sides, and record the exact input sent (scan code, hold duration, focus
verification) with the result in the session notes.

## Known in-game surfaces (verified live)

- `change_camera` = O, `toggle_camera` = Insert, `teleport_player` = T,
  `camera_free_look` = LAlt; `debug_camera` free-fly exists but ships
  disabled (`enable="0"`, PAK edit — see `research/atlas/levers.md`).
- The game console opens with `~` (send via `send-input.py key c0`); retail
  ignores `autoexec.cfg`.
- After entering the world, require the `ProcessPendingReliableMsgQueue
  processing 26 messages` marker before interpreting any counters.

## Close the loop

Record what was sent, what the state signal showed, and what the pixels
showed; label the finding observed/validated in the relevant atlas or
client-map file. Remove one-off harness tweaks afterwards; keep the shared
scripts as the only input path.
