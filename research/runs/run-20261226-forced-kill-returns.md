---
id: run-20261226-forced-kill-returns
date: 2026-12-26
title: Forced kill and normal close returns of a player while the other stays in the world
result: inconclusive
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 9c0699b19858df50c6d2bef0136e6e923eec7fe675a15b1d33095ce1c466f4a8
folder: .azoth/logs/runs/run-20261226-forced-kill-returns
findings: []
---

**Result at a glance: 3 observers crashed and 4 returns survived during this session.**
- Returns: **5 returns**; **4** had the observer alive >60 s later (normal close B 117.5 s, forced kill B
  116.1 s, forced kill A 170.9 s, extra idle-menu A re-entry 64.4 s); **1** had the observer crash
  3.59 s after the rejoin (B crashed after A returned).
- Crashes: **3** (A twice, B once), all 3.6-4.0 s after a remote-actor leave/enter/rejoin; two of
  them happened before any return (A after B's forced-kill leave; A after B's first enter).
- Conditions: same server SHA 9c0699b1..., two clients A/B, no probe, EAC absent; early crashes were
  during forced-kill/normal setup attempts, the last 3 required returns were on one stable pair.
- Because observers both crashed and survived in this session, the question is not settled: result
  inconclusive.

## Question

When a player's client process is killed by force, or closed normally, and the player returns
while the other client stays in the world, does the observer (a) stop showing the player, (b)
survive at least 60 s after the return without the 2026-12-24 rejoin crash, and (c) see exactly
one copy at the right place on return, and where does the returning player appear?

## Setup

- EAC absent. Rebuilt worldd from server/ (cargo build -p everfall-worldd, up to date) and
  rebuilt efm release (sources newer than old exe). Worldd SHA-256
  9c0699b19858df50c6d2bef0136e6e923eec7fe675a15b1d33095ce1c466f4a8, process PID 16344 runs
  server/target/debug/everfall-worldd.exe started 2026-12-26 20:54:36Z.
- Services were stopped before the run and started with efm services start (gateway 7064,
  world 16344, caddy 3824). EFM_AGENT=live-tarka.
- The server build 9c0699b1... was a local checkout build with uncommitted changes; that
  source state is not in origin/main.
- Fresh A PID 18892 (actor 00112233445566778899aabbccddeeff, port 27000) entered in 59.5 s;
  fresh B PID 2632 (actor 0a1b2c3d4e5f60718293a4b5c6d7e8f9, port 27001) entered in 66.3 s.
  Both spawned overlapping at (9343.196, 2787.625). A strafed right with key 0x20 700 so
  the two bodies render separately in pictures (A foreground, B about 3 m ahead).
- All times UTC.

## Result

### Attempt 1a: B killed by force, A crashed before B returned (first pass)

- Before: at 21:09:14Z both in world, A PID 18892 (actor 0011..., port 27000), B PID 2632
  (actor 0a1b..., port 27001). A sees B about 3 m ahead in `1a-before-A.png` and
  `1a-before-sheet.png`.
- **Kill B:** exact PID 2632 (checked: NewWorld.exe, private runtime Bin64, creation
  21:55:02 local; A was PID 18892) stopped with Stop-Process -Force at **21:10:43.989Z**.
  A still drew B at +0.8 s (`1a-kill+0.8s-A.png`).
- Server closed B's silent peer 10 s after the kill: world log
  `21:10:53.9861423Z Closed: silent for 10 s (peer 127.0.0.1:27001)` and
  `21:10:53.9862809Z remote-actor leave actor=0a1b... (peer 127.0.0.1:27000)`
  (10.0 s after kill).
- **A then crashed before B was restarted:** Windows event 1000 at **21:10:57.641Z**
  (local 22:10:57), `Faulting process id 0x49CC` = 18892, exception 0xc0000005, fault
  offset `0x00000000049255b1` (NewWorld.exe, 1.460.6033.60291). A's Game.log ends
  `21:10:57.485` with
  `[WARNING] GameConnection: GameConnectionWrapper::OnLocalNetworkConnectionWarning countReceived: 1 {}`
  and has no FATAL or RegisterEntity line. Crash was 3.655 s after the leave line to A,
  13.65 s after the kill, and with nobody re-entering, so it is not the 2026-12-24 rejoin
  crash at offset 0x70b1742. A's session closed silent at 21:11:15.413Z.
  Saved before restarting: `1a-A-crash-Game.log`, `1a-B-killed-Game.log`,
  `1a-world-slice.log`, WER report folder (Report.wer: offset 0x49255b1, c0000005,
  EventTime 134427930577988677), `1a-crash-windows-events.txt` (event 1000 at
  21:10:57.641Z, event 1001 bucket 1391029763622898509), and the LocalDumps dump
  `1a-A-crash-NewWorld.exe.18892.dmp` (154,510,760 bytes, from
  %LOCALAPPDATA%\CrashDumps). Attempt 1a was redone on fresh clients below.

### Attempt 1a again: fresh A/B, A crashed on B's first enter

- Fresh pair started 21:15:40Z: A PID 8092 (actor 0011..., port 27000) launched, B PID 5724
  (actor 0a1b..., port 27001). Sessions in world log: A session actor 21:16:22.187Z, B session
  actor 21:16:41.449Z. Both in world at 21:16:54Z. World sent first `remote-actor enter` for
  both at **21:16:52.025Z**.
- **A crashed at 21:16:56.024Z** (event 1000, PID 0x1F9C=8092), exception 0xc0000005 at
  NewWorld.exe offset `0x00000000069df6c0`. A Game.log ends 21:16:55.851
  `OnLocalNetworkConnectionWarning countReceived: 1 {}` (0.17 s before the event);
  slice warnings 21:16:52.279, Player Actor B 21:16:52.442, no FATAL. 4.0 s after the
  remote-actor enter, before any kill, close or input. B stayed alive and was alone in world;
  world `21:17:11.944Z Closed: silent for 10 s (peer 127.0.0.1:27000)`,
  `21:17:11.945Z remote-actor leave actor=0011... (peer 127.0.0.1:27001)`.
  Saved: `1a2-A-crash-Game.log`, `1a2-crash-windows-events.txt`, `1a2-WER-Report`
  (offset 0x69df6c0, c0000005, EventTime 134427934161939893),
  `1a2-A-crash-NewWorld.exe.8092.dmp` (154,795,711 bytes), `1a2-world-slice.log`.

### Attempt 1a third event: A restarted and returned while B stayed; B crashed

- A restarted fresh at 21:21:08Z, launched PID 8092 again, entered world 21:21:56Z. B PID 5724
  was still in world alone. World at 21:21:54.025Z logged
  `remote-actor rejoin actor=001122... (peer 27001)` and
  `remote-actor enter actor=001122... x=9343.642 y=2786.733 z=87.487`.
- **B crashed at 21:21:57.614Z** (event 1000, PID 0x165C=5724), heap corruption
  exception 0xc0000374 in ntdll.dll+0x118095 (fault offset 0x118095; WER Sig[7] says
  PCH_01_FROM_ntdll+0x1628A4). B Game.log ends 21:21:57.487
  `OnLocalNetworkConnectionWarning countReceived: 1 {}` (0.127 s before); slice warnings
  21:21:54.310, Player Actor A 21:21:54.524, no FATAL. 3.589 s after rejoin/enter.
  Observer B survived only 3.6 s after the return, then crashed; A (the returning player)
  stayed alive in world alone. World `21:22:13.344Z Closed: silent for 10 s (peer 127.0.0.1:27001)`,
  `21:22:13.346Z remote-actor leave actor=0a1b... (peer 127.0.0.1:27000)`.
  Saved: `1a2-B-crash-Game.log`, `1a2-crash-windows-events-B.txt`, `1a2-WER-Report-B`
  (c0000374, EventTime 134427937178035530), `1a2-B-crash-NewWorld.exe.5724.dmp`
  (154,621,061 bytes), `1a2-world-slice-B.log`.
- A still alive at 21:24:54Z, alone in world (`1a3-A-alone-after-B-crash.png`); B not restarted
  again for this run.


### Additional return: A idle-expired to the menu, B stayed, A re-entered same PID

- While B was being started for the first 1b pass, A PID 17620 (idle in world since 21:29) was
  sent to the menu at about 21:58:16, and world closed A silent at 21:58:31.611Z. B (fresh
  PID 23472, entered 21:59:22Z) stayed in world. A re-entered from the menu in the same PID
  17620: session actor 22:01:01.777Z, remote-actor enter of A to B 22:01:13.730Z. B was alive
  and in world at 22:02:18Z (64.4 s later), A at spawn offset (9344.072, 2785.826) with one
  copy (sheet 1b-A-return-sheet.png). Not counted as task 1b because A had left; still a return
  with observer alive >60 s.

### Task 1b pass: normal close and return of B, A in world and watching

- Watcher A PID 17620 (actor 001122... port 27001) at (9344.986, 2783.943), yaw 0.4532 facing
  spawn; B PID 23472 (actor 0a1b... port 27000) at spawn (9343.196, 2787.624). Both in world;
  sheet `1b2-before-sheet.png` shows A own with B ahead, one copy each.
- `efm close B` called at **22:04:42.722Z** returned 22:04:44.726Z. World:
  `22:04:44.7147627Z Closed: control close generation=8 transport_removed=true (peer 27000)`,
  `22:04:44.7256592Z remote-actor leave actor=0a1b... (peer 27001)` (2.004 s after the call).
  A capture at 22:04:45.274Z (`1b2-after-leave-A.png`) shows the old place empty, B gone;
  capture at +5.5 s (22:04:50.416Z, `1b2-after-leave+5.5s-A.png`) also empty. A alive.
- B restarted fresh 22:05:55.215Z, PID 2948, entered 22:06:47.97Z. World: session actor 0a1b
  at 22:06:34.505Z; `22:06:46.2648493Z remote-actor rejoin actor=0a1b...` and
  `remote-actor enter actor=0a1b... x=9343.642 y=2786.733 z=87.487` to A; also enter A to B.
  A and B positions after return: B (9343.196, 2787.624) spawn, A unchanged
  (9344.986, 2783.943); sheet `1b2-return-sheet.png` and individual `1b2-return-A.png` show
  one B at spawn, one A, no second copy. A alive at **22:08:43.720Z** (117.5 s after return),
  stage in_world, A Game.log no FATAL/RegisterEntity; B alive. B was closed and restarted
  normally; no crash.

### Task 1a pass: forced kill of B, A in world and watching

- On the same final pair (A PID 17620, actor 0011...; B PID 2948, actor 0a1b...; A at
  9344.986,2783.943 facing spawn; before sheet `1a4-before-sheet.png`):
- Confirmed PID 2948 is NewWorld.exe of the private runtime; Stop-Process -Force at
  **22:10:43.414Z**. A still drew the remote B at +0.8 s (22:10:44.362Z, `1a4-kill+0.8s-A.png`)
  while the server still waited for silence.
- World `22:10:53.3854217Z Closed: silent for 10 s (peer 27000)`,
  `22:10:53.385531Z remote-actor leave actor=0a1b... (peer 27001)`: **10.081 s after kill**.
  A capture at 22:10:55.355Z (`1a4-after-leave-A.png`) shows B gone and old place empty;
  +2.3 s capture still gone; A alive after >4 s (past the 3.6 s early-crash window).
- B restarted fresh 22:11:41.799Z, PID 20504, entered 22:12:24.554Z. Session actor 0a1b at
  22:12:12.676Z; `22:12:22.6452586Z remote-actor rejoin actor=0a1b...` and enter to A
  (x=9343.642 y=2786.733 z=87.487). B position on return (9343.196, 2787.624) spawn; A
  unchanged (9344.986, 2783.943); one copy in `1a4-return-sheet.png`. A alive at
  **22:14:18.765Z** (116.1 s after return), in_world, sees=1 both, no crash.

### Swap: forced kill of A, B in world and watching

- A PID 17620 (actor 0011...) moved with D 450 to (9346.981, 2785.307); B PID 20504
  (actor 0a1b...) moved with W 800 to (9346.015, 2781.830), look 3600 to yaw 0.4531 facing
  spawn. Sheet `1a5-before-sheet.png`. B is watcher, A is target.
- Confirmed PID 17620 is NewWorld.exe; Stop-Process -Force at **22:16:25.674Z**. B drew A at
  +0.8 s (22:16:26.638Z). World `22:16:35.686385Z Closed: silent for 10 s (peer 27001)`,
  `22:16:35.6864539Z remote-actor leave actor=001122... (peer 27000)`: **10.114 s after
  kill**. B captures at 22:16:37.787Z (`1a5-after-leave-B.png`) and +2.3 s show A gone;
  B alive.
- A restarted fresh 22:17:39.873Z, PID 22108, entered 22:18:33.262Z. Session actor 0011 at
  22:18:14.340Z; `22:18:31.5257135Z remote-actor rejoin actor=001122...` and enter to B
  (x=9343.642 y=2786.733 z=87.487). A position on return (9343.984, 2786.006) (spawn with
  collision offset); B unchanged (9346.015, 2781.830); `1a5-return-sheet.png` and
  `1a5-return-B.png` / `1a5-return-A.png` show one A at spawn, one B, no second copy.
  B alive at **22:21:22.405Z** (170.9 s after return), in_world, sees=1 both, no crash.

### Summary of task 1

- Normal close of B and forced kill of B both left A in world; leave appeared 2.0 s after close
  and 10.08-10.11 s after force kill (client silence timeout); observer's picture after leave
  shows the old place empty and no ghost; returns showed exactly one copy at spawn
  (9343.2-9344.0, 2786-2787.6), not the old place; observer survived >60 s without crash in
  every successful pass (117 s, 116 s, 171 s; extra idle return 64 s).
- The early attempts had 3 client crashes (A twice, B once) 3.6-4.0 s after a remote-actor
  leave/enter/rejoin, saved with Game.log, world slice, WER report and dumps above; the final
  pair did not crash on the three later returns. Cause unknown; not the 122 ms 2026-12-24
  crash site.

## Not tested

- Stock client; network cuts; why the three early crashes happened (dumps not analyzed).
- Whether repeated returns of the same process survive indefinitely; forced kill was done once
  per direction, normal close of B once.
