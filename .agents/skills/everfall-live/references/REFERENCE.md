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
  is under the real profile, not in the private copy's `profile/`; see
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

## Input and pictures

`efm` sends keys, clicks and camera movement to a client on its own desktop, so it
never takes the user's focus, mouse or keyboard. `efm capture A` returns the path of a
picture. Coordinates expire: capture again after any action that changes the screen.

The scripts in `scripts/gui/` are for a client started without `efm`. They need the
window on the user's desktop, and some take the focus: always run
`focus-window.py --check` first, because a key sent without focus lands in whatever
window the user is typing in (measured 2026-10-04). Shrink their screenshots with
`shrink-image.py` before opening them.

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
