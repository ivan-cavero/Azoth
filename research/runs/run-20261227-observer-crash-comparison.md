---
id: run-20261227-observer-crash-comparison
date: 2026-12-27
title: Which condition brings the observer crash back: main HEAD with musket commit vs origin/main without it
result: inconclusive
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server:
folder: .azoth/logs/runs/run-20261227-observer-crash-comparison
findings: []
---

## Question

Which condition brings the observer crash back: the current main HEAD with the local musket
commit (M) or origin/main without it (B)? Three observers crashed 3.6-4.0 s after a
remote-actor leave/enter/rejoin on 2026-12-26; four later returns on the same server binary
had observers alive >60 s.

## Difference review before the first cycle

| Property | Crashes (A 21:10:57, A 21:16:56, B 21:21:57) | Clean returns (22:01, 22:04, 22:10, 22:16) |
| --- | --- | --- |
| worldd binary | same process PID 16344, SHA 9c0699b1... (built 20:46Z from dirty tree: HEAD + uncommitted abilities) | same PID 16344 and SHA |
| Order of actions | C1: A+B in world, B force-killed -> leave -> crash before return. C2: fresh A entered, fresh B entered -> first remote enter -> crash. C3: A restarted/returned while B stayed -> rejoin -> crash | R1: A idle-menu re-entry, B watching. R2: B normal close -> return. R3: B force kill -> return. R4: A force kill -> return |
| Weapon in hand | default sword+shield (key 2 not pressed yet) | default sword+shield (re-entry resets gear; no key 2 pressed in these returns) |
| Aiming/shooting | none | none during the return windows (Task 2 was 21:34-21:44, before them) |
| Time in world (observer) | C1 ~15m04s; C2 ~21s; C3 ~5m06s | R1 ~1m52s; R2 ~5m33s; R3 ~11m09s; R4 ~6m19s |
| Client age (observer) | C1 ~16m04s; C2 ~1m16s; C3 ~6m17s | R1 ~2m30s; R2 ~39m17s; R3 ~44m53s; R4 ~6m50s |
| Probe attached | none (failed actor-slots probe build attempt before C1, no attach) | none |
| Other load on PC | own builds only before C1 (probe build failed at ~21:07); none during C2/C3; other agents' compiles not measured | none known from own work; other agents not measured |
| Server state | PID 16344 first 27 min, first 4 remote-actor events | PID 16344 later (70-84 min), after Task 2 musket shots, new client processes |

Likeliest controllable difference: the server build; the old binary was dirty (HEAD + uncommitted
abilities), while M is clean HEAD e0d8c631 (the local musket commit) and B is origin/main
1d402d74 (without it). Hypothesis: M (with the musket commit) brings the crash back; B does
not. Refuted if M has no crashes while B crashes, or B crashes at the same or higher rate,
or if M has no crash in the 5-cycle block (zero in a few cycles does not prove safety).

## Setup

- M worktree detached at e0d8c631c75ddc6c9eed3d0990d2634765531691 (a local commit with
  the musket changes, not in origin/main), own target under
  `<TEMP>\opencode\everfall-m-e0d8c631`; B worktree detached at origin/main
  1d402d74436267102744ed0dc7569c485c1743dd, own target under
  `<TEMP>\opencode\everfall-b-1d402d74`. Built `cargo build -p everfall-worldd`. M SHA-256
  f1af21acc51d013d2ba4e01f89286b52cc6bae7fb0ed7fe2e798b402da30d09; B SHA-256
  b92d357c6bd40420e3989a809fb96cfe39c776f71924e1f51f637e179b56e510. `origin/main..HEAD` is
  only commit e0d8c631 (11 files: musket replication server changes + docs/tests).
- Client 97f17df3...; EAC absent; EFM_AGENT=live-tarka; all times UTC. No probes attached.
- Block order M, B, M, B, five cycles each; clients fresh at each block and after any crash.
  Cycle: both in world drawing each other; one closes normally; wait 15 s (poll live);
  fresh process starts+enters; wait 20 s (poll live); alternate leaver (cycle 1 A leaves).
- After a crash: preserve dump, Game.log, world log slice and WER report under .azoth before
  restarting anything; logs/dumps not quoted beyond needed timestamp lines.

## Cycles

All times UTC. Each cycle's `cycle-<label>-world-events.txt` holds its filtered world log
events (close/leave/rejoin/enter). Leaver alternates A, B, A, B, A in every block.
`block-*-start.png` holds the setup compare-now picture; `efm players` showed sees=1 both.
Setup note: block M1 pair was restarted once after a helper-script bug ($PID readonly) before
any cycle started; no crash.

### Block M1 (build M f1af21ac..., fresh pair)

| Cycle | Leaver | Close/leave (UTC) | Return enter (UTC) | Wait | Result |
| --- | --- | --- | --- | --- | --- |
| M1-C1 | A | leave 00:13:42.091 | enter 00:14:37.371 | alive at 00:14:59.182 | no crash |
| M1-C2 | B | leave 00:15:41.631 | enter 00:16:38.871 | alive at 00:17:00.440 | no crash |
| M1-C3 | A | leave 00:17:53.431 | enter 00:18:50.331 | alive at 00:19:12.512 | no crash |
| M1-C4 | B | leave 00:19:58.151 | enter 00:20:52.791 | alive at 00:21:14.417 | no crash |
| M1-C5 | A | leave 00:21:44.791 | enter 00:22:39.716 | alive at 00:23:01.981 | no crash |

M block 1: **5 cycles, 0 crashes** (no setup crash).

### Block B1 (build B b92d357c..., fresh pair)

| Cycle | Leaver | Close/leave (UTC) | Return enter (UTC) | Wait | Result |
| --- | --- | --- | --- | --- | --- |
| B1-C1 | A | leave 00:25:46.778 | enter 00:26:43.440 | alive at 00:27:05.613 | no crash |
| B1-C2 | B | leave 00:27:28.998 | enter 00:28:24.758 | alive at 00:28:46.505 | no crash |
| B1-C3 | A | leave 00:29:07.278 | enter 00:30:01.398 | alive at 00:30:23.322 | no crash |
| B1-C4 | B | leave 00:30:44.458 | enter 00:31:38.958 | alive at 00:32:00.899 | no crash |
| B1-C5 | A | leave 00:32:26.618 | enter 00:33:20.798 | alive at 00:33:42.656 | no crash |

B block 1: **5 cycles, 0 crashes** (no setup crash).

### Block M2 setup crash (before M2-C1) — both clients crashed together

- Fresh pair at 00:34:26 (A PID 6164, B PID 18728) entered: sessions 00:35:00.834 (A) and
  00:35:16.761 (B); world sent `remote-actor enter` to both at **00:35:26.5902Z**.
- **Both clients crashed ~3.73 s later:** B PID 18728 at **00:35:30.3174Z**, c0000005 offset
  `0x69df6c0`; A PID 6164 at **00:35:30.3302Z**, c0000005 offset `0xacefe0`. Event 1000
  times 00:35:30.3173823 (PID 0x4928=18728) and 00:35:30.3302492 (PID 0x1814=6164); WER
  EventTime 134428053304542042 / 134428053304609447; both Game.logs end with the network
  warning; no probe, default sword+shield, no input. World closed both silent 00:35:46.28/.36.
- Preserved before restarting: `crash-M2-SETUP-temp-a-Game.log`, `-temp-b-Game.log`,
  `crash-M2-SETUP-NewWorld.exe.6164.dmp` (155,124,193), `crash-M2-SETUP-NewWorld.exe.18728.dmp`
  (155,035,941), both WER folders, `crash-M2-SETUP-events.txt`,
  `crash-M2-SETUP-world-slice.log` (00:34:2x-00:36:0x). Both of this pair's crash dumps exist.
- This is a build-M crash event (not a cycle; no leave was done). Restarting both clients fresh
  (same world process PID 15544) and then running the M2 cycles.

### Block M2 cycles (after pair restart A PID 10244, B PID 23144)

| Cycle | Leaver | Close/leave (UTC) | Return enter (UTC) | Wait | Result |
| --- | --- | --- | --- | --- | --- |
| M2-C1 | A | leave 00:41:05.831 | enter 00:41:59.991 | alive at 00:42:21.857 | no crash |
| M2-C2 | B | leave 00:43:45.730 | enter 00:44:40.710 | alive at 00:45:02.635 | no crash |
| M2-C3 | A | leave 00:47:05.650 | enter 00:48:07.230 | alive at 00:48:29.425 | no crash |
| M2-C4 | B | leave 00:49:39.110 | enter 00:50:34.051 | alive at 00:50:56.039 | no crash |
| M2-C5 | A | leave 00:51:31.970 | enter 00:52:27.470 | alive at 00:52:49.441 | no crash |

M block 2: **5 cycles, 0 crashes**, plus the setup crash above (both clients, remote-enter event).
Build M total: 10 cycles, 0 crash in cycles, 1 setup event with 2 client crashes.

### Block B2 (build B b92d357c..., fresh pair)

| Cycle | Leaver | Close/leave (UTC) | Return enter (UTC) | Wait | Result |
| --- | --- | --- | --- | --- | --- |
| B2-C1 | A | leave 00:55:58.382 | enter 00:56:54.303 | alive at 00:57:16.220 | no crash |
| B2-C2 | B | leave 00:58:23.342 | enter 00:59:18.182 | alive at 00:59:39.979 | no crash |
| B2-C3 | A | leave 01:01:10.643 | enter 01:02:08.542 | alive at 01:02:30.354 | no crash |
| B2-C4 | B | leave 01:03:43.562 | enter 01:04:40.702 | alive at 01:05:02.559 | no crash |
| B2-C5 | A | leave 01:06:31.822 | enter 01:07:26.302 | alive at 01:07:48.134 | no crash |

B block 2: **5 cycles, 0 crashes** (no setup crash). Build B total: 10 cycles, 0 crashes.

## Result

| Build | Cycles | Crashes in cycles | Setup crashes | Crash address and delay |
| --- | --- | --- | --- | --- |
| M = HEAD e0d8c631, SHA f1af21ac... | 10 (M1+M2) | 0 | 1 event, 2 clients | B PID 18728: 0xc0000005 at 0x69df6c0, 3.727 s after remote-actor enter 00:35:26.5902Z; A PID 6164: 0xc0000005 at 0xacefe0, 3.740 s after the same enter |
| B = origin/main 1d402d74, SHA b92d357c... | 10 (B1+B2) | 0 | 0 | none |

- Total 20 cycles (10 each), no cycle crashed; one fresh-pair setup on M crashed both
  clients together 3.73 s after first remote-actor enter. STOP EARLY was not reached (2 client
  crashes in one event < 3, B 0 in the same 10-cycle totals); stopped after all 20 cycles.
- Conclusion: the only crash in the comparison happened on M (with the musket commit), on a
  fresh-pair remote-actor enter, and both clients died within 13 ms of each other; B had no
  crash in 10 cycles and 2 setups. Offset 0x69df6c0 repeats the 2026-12-26 crash offset.
  Confidence is low (one event, no cycle crash, fewer than 3 crashes); suggestive of M, not
  proof that M is unsafe or B safe. Zero crashes in 10 cycles per build does not prove safety.
  Musket-in-hand repeat was not run because the pre-cycle difference review showed default
  sword+shield and no aiming/shooting in both the three old crashes and the clean returns
  (the comparison did not point to the weapon in hand). Result is inconclusive, not a
  confirmed build difference. The later run-20261227-three-players.md crashed A 4/4 after a
  leave on origin/main without the musket commit, so that commit is not required for the crash.

## Restore

- Closed both clients; restored original main binary (backup 9c0699b1...) into
  server/target/debug/everfall-worldd.exe; stopped all services to the initial state (stopped,
  no clients). Worktrees left at `<TEMP>\opencode\everfall-m-e0d8c631`
  and `<TEMP>\opencode\everfall-b-1d402d74`; build binaries copied into the run folder.

## Not tested

- Musket in hand/aim/shoot cycles (see above). More blocks/fresh-pair setups for confidence;
  why M setup crashed both clients together while M1 setup and both B setups did not; whether
  B can crash after more cycles. Dumps not analysed here. Stock client.
