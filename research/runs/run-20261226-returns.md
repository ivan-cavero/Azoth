---
id: run-20261226-returns
date: 2026-12-26
title: B leaves and returns three times while A stays in the world
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: e9ed8cf26b33cdd74160c7cbbfdfa32ab14d98be3ac432f5ca3c64c10703c2a6
folder: .azoth/logs/runs/run-20261226-returns
findings: [finding-2026-12-24-rejoin-crash]
---

## Question

When B returns while A stays in the world, does A crash (the 2026-12-24 RegisterEntity crash
122 ms after remote-actor enter)?

## Setup

- Client 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c; worldd
  e9ed8cf26b33cdd74160c7cbbfdfa32ab14d98be3ac432f5ca3c64c10703c2a6; EAC absent.
- Two clean two-actor runs through the temporary UDP relay. Returns 1 and 2: A PID 3052 actor 0011
  entered 18:41; B PID 26024 actor 0a1b entered 18:41:35.661Z. Return 3: A PID 7584 and B PID 11452,
  started again at 19:15. A stayed in world in both; B's
  three returns were (1) same-process Play again after real idle exit, (2) automatic
  reconnect after about 10 s network cut, (3) same-process menu Play again after the 30 s
  cut's popup. Logs: world-clean-2actor-run.log, B-clean-2actor-run-Game.log.
- Separate observation: A PID 26052 died at 17:05:36Z during its first level load
  (`Loading level NewWorld_VitaeEterna`), Windows event 1000 c0000005 NewWorld.exe+0x5e7105f
  (WER bucket 1402464370327455159), No FATAL line in Game.log; A-first-crash-Game.log,
  A-first-crash-windows-events.txt, world-first-attempt.log. No other player was returning;
  not a rejoin-crash case.
- Also A PID 16220 left by its idle timer at 17:54:38.401Z despite meant to stay active
  (walk gap), and A PID 16220 same-process re-entry worked at 18:06:20.967Z alone.

## Result

- **3 returns of B with A in the world, 0 crashes of A**: two with A PID 3052, one with A PID 7584.
  1. `19:03:15.051Z remote-actor rejoin actor=0a1b...` / `remote-actor enter ... name=Azoth_Dev_2` (peer 55322, A's observer); B had re-entered by same PID after idle exit; A alive after.
  2. `19:09:13.559Z remote-actor rejoin actor=0a1b...` / `remote-actor enter ... (peer 55322)` after B's automatic reconnect; A alive after.
  3. `19:26:08.438Z remote-actor rejoin actor=0a1b...` / `remote-actor enter ... (peer 54520)` after B returned from the menu popup in the same PID; A alive after.
  Each rejoin line precedes its enter line; A's last state at 19:26:10.347Z was `in_world`, PID 7584.
- This server does not have the stop list of [run-20261226-live-stop-removal](run-20261226-live-stop-removal.md),
  which has 17 more returns without a crash.
- **3 of 3, 0 of 3 crashed. This does NOT prove the crash is fixed.**
- Return counts also include test 1's idle reentry and test 2's auto/manual reentries; exactly
  3 with A in the world. At least 2 more returns with A in the world are still needed
  before changing the rejoin crash conclusion (pending/client-rejoin-crash.md).
- Third-actor separate observation (fresh process, 3-actor server): A PID 412 in world; B
  fresh PID 6464 got `19:34:54.629Z session actor=1b2c3d4e5f60718293a4b5c6d7e8f90a` and
  `LevelInfoChanged ... changing` / `Calling clientContext->Initialize` at 19:34:54.990/.55.145Z,
  then `19:36:55.354Z State(WaitingForPlayerSpawn) is timeout ... connection_player_timeout`;
  A stayed in world. See pending-third-actor-entry-stuck.md.

## Not tested

- More than 2 returns with the same A process; the crash may be intermittent.
- Closing B cleanly with a process restart while A stays (only tested in 3-actor failures;
  the three counted returns used idle, auto-reconnect and menu, not efm close/launch).
- A fresh A and B pair in the current run were restarted at 19:28-19:31 for the third-actor
  test; returns after that are separate and not counted here.
