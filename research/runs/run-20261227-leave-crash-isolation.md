---
id: run-20261227-leave-crash-isolation
date: 2026-12-27
title: Isolate the trigger of the observer crash after a simulated player leaves
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: a855cce700914a21ce2f2b01f9a13aaecd4c025789194b030abd890808960613
folder: .azoth/logs/runs/run-20261227-leave-crash-isolation
findings: []
---

## Question

What triggers the observer client crash seen 4/4 after a simulated player left on origin/main
ef7fbf07: does it need three actors, which client/order/actor slot, the leave or the enter,
stand/walk/time in world, which part of the leave (stop list / 0xa8), and does a real player
with the same actor GUID and time leave crash too? Outcome per trial: observer alive 60 s
after the leave, or crashed with offset and delay. 3 trials per case, stop at 2 crashes.

## Setup

- Throwaway detached worktree of origin/main 2008f40f397c5965250e81c66deea9222c9b8b0a
  (includes the silence pause) at %TEMP%\opencode\everfall-leave-isolation,
  own target folder.
- Switch build (only EVERFALL_LEAVE_SWITCH added to removal_chunks: none / stop-only / a8-only
  / both-2s deferring 0xa8 by 2000 ms, default unchanged) SHA-256
  1005ac055d333f9d91aca53b12e6d667f907adf4446a62cf9d547aee8ba0a326; base build (no server
  edits): worldd SHA-256
  a855cce700914a21ce2f2b01f9a13aaecd4c025789194b030abd890808960613; sim-client SHA-256
  fdf31f5b448ac486afbfe240c21f6991d47f61c883557b39ffeeb5e16564ebbf. Original main worldd
  9c0699b1... backed up in the run folder; gateway unchanged. Public certificate from worldd
  EVERFALL_PUBLIC_CERT_FILE used by sim --cert. EAC absent; all times UTC. Actor list
  00112233445566778899aabbccddeeff,0a1b2c3d4e5f60718293a4b5c6d7e8f9,00112233445576778899aabbccddeeff
  for A/B/sim fresh worlds.

## Result

Base build worldd a855cce7...; simulator fresh each trial. Crash offsets/times below use Windows
event 1000 UTC time against the world-log remote-actor leave time (script detection delay was later).

### Case 1 — Baseline A, B, simulated (stand 2 s, clean leave)

| Trial | World/SIM actor | Leave UTC | Outcome (60 s) | Crash offset / event delay |
| --- | --- | --- | --- | --- |
| baseline-1 | A 0011..., B 0a1b..., sim 00112233445576778899aabbccddeeff | 05:14:50.977 | alive 60 s | - |
| baseline-2 | same | 05:19:58.774 | A crashed | 0x1439c7a at 05:20:01.687, 2.913 s after leave |
| baseline-3 | same | 05:25:06.090 | A crashed | 0x7e9578 at 05:25:06.936, 0.846 s after leave |

Baseline on new build: 2/3 crashed (A), 1/3 alive60; stopped at two crashes. Evidence:
trial-baseline-*, crash-baseline-2/3 (dump, Game.log, WER, events, world slice).

### Case 2 — Only A plus simulated, B closed (stand 2 s, clean leave)

| Trial | Actors | Leave UTC | Outcome (60 s) | Crash offset / event delay |
| --- | --- | --- | --- | --- |
| twoactor-1 | A 0011..., sim 0a1b... | 05:27:18.185 | alive 60 s | - |
| twoactor-2 | A 0011..., sim 0a1b... | 05:30:52.917 | A crashed | 0x7cf4f8 at 05:30:54.420, 1.503 s after leave |

| twoactor-3 | A 0011..., sim 0a1b... | 05:35:45.937 | A crashed | 0x2a73a3 at 05:35:48.672, 2.735 s after leave |

Case 2: 2/3 crashed (A), 1/3 alive60; B not needed; smaller setup A+sim used from here.
Crash is intermittent (baseline 2/3, two-player 2/3). Revised rule from coordinator: a case
counts as crashes with ONE crash; did-not-crash only after 6 survivals in a row; reuse A across
survivals of one case and note leaves seen by that process.

## Not tested

- Interrupted trials: none; every listed trial finished (provider cuts happened between trials).
- Old leave-switch cases stopped after coordinator opened the top identity experiment; a4-only
  reached 3/6 survivals before pausing; only none-T1 and stop-only-T1 were run for the leave halves.
- Real B repeat was enter-only 90 s; no leave, no height-constant step (step 4 skipped because
  different identity survived 6/6); stock client and other characters not tested.

## Top experiment — identity (latest instruction)

- Simulator option added in throwaway worktree: EVERFALL_SIM_CHARACTER (default A UUID
  11111111-1111-1111-1111-111111111111); different identity set to second seeded character
  0a3b7422-70d3-439f-838b-90f1e1971e2a (name derived Azoth_Dev_2, outfit B). Sim build
  e8cef3943600a9d25f1154fb3d6b7e49e04abc8f55e3b633e200d2b5d30906fe.
- Worldd identity-split switch EVERFALL_REMOTE_IDENTITY: uuid-diff-name-same (name Azoth_Dev,
  outfit kept A/step1), uuid-same-name-diff (name Azoth_Dev_2, outfit kept A/step1); worldd
  SHA-256 2a27c9875d5a588c459dfb2a76a785cd676bd632080049d1eda3da0cc27d22e4. Both split modes use
  same actor GUID 0a1b..., same place, stand, timing 90 s after enter, new A process every trial.
- World log proof of identity: registration answered character_id=... and remote-actor enter
  ... name=... saved per trial in trial-*-world.log.

| Experiment | Trials (fresh A each) | Outcome | Fault (WerFault) / event offset |
| --- | --- | --- | --- |
| 1 Same identity as A (UUID A, name Azoth_Dev, outfit A) | enteronly-T1; same-T2; same-T3 = 3 valid total | crash, crash, alive90 | T1 fault 48.606 (0.573 s after enter), event 0x69e0430; T2 fault 09.338 (0.514 s), event 0x69df5b0 |
| 2 Different identity (UUID B, name Azoth_Dev_2, outfit B) | diff-T1..T6 | 6/6 alive90 (6 survivals in row) | none |
| 3a Different UUID same name (UUID B, name Azoth_Dev, outfit A) | splitA-T1..T6 | 6/6 alive90 | none |
| 3b Same UUID different name (UUID A, name Azoth_Dev_2, outfit A) | splitB-T1 | crashed (one crash stops case) | fault 40.590 (0.554 s after enter); event 0x7cf4f8 at 43.600 (3.010 s after fault) |
| 5 Real B own identity in front of NEW A | realB-T1..T6 | 6/6 alive90 (B name Azoth_Dev_2 actor 0a1b) | none |

- Step 3 answer: the **character UUID** matters. Different UUID with A's name (and A outfit)
  survived 6/6; same A UUID with different name Azoth_Dev_2 (outfit A) crashed at 0.554 s;
  same name alone is not enough. Step 2 survived, so step 4 (height/record-90 repeat) was not
  run. Step 5 real B with own identity survived 6/6 fresh-A trials; first-enter real B does not
  reproduce the simulated-identity crash.
- Smallest crashing sequence: fresh A in world + second player whose character UUID is A's own
  (11111111-1111-1111-1111-111111111111) enters (A + simulated player; leave not needed);
  fault 0.51-0.57 s after remote-actor enter; event 1000 ~3 s after WerFault. No leave and no 3
  actors required. Different name and step-2/3a identity survive. Earlier leave-switch none and
  stop-only also crashed, consistent with leave messages not needed.
- NEXT: task complete; binaries restored to original 9c0699b1 and services stopped.
- Conclusion and follow-up: later published fix validation (origin/main ba7a91cf, one live session
  per character + login race fix) is in run-20261227-leave-crash-fix-validation; client-rejoin-crash
  marked done. Results above remain unchanged.

## Trials log (base a855cce7, leave-switch 1005ac05, enter-switch bb0ecef6; smaller setup A+sim unless noted)

- Enter-switch build EVERFALL_ENTER_SWITCH (a4-only / a4-90-once / default all) worldd SHA-256
  bb0ecef64b8c97eed36f70f5f3c7560e98b2ca6ea332157c3b7c24c165fadf3e.
- none-T1 | A_leaves_seen=0 | crashed A | offset=0x7cf4f8 | event=2026-12-27T05:56:39.019Z | delay_after_leave_ms=1989 | leave=05:56:37.030 | utc=05:56:44.752
- stop-only-T1 | A_leaves_seen=0 | crashed A | offset=0x69df6c0 | event=2026-12-27T05:59:42.5804825Z | delay_after_leave_ms=1040 | leave=05:59:41.540 | utc=05:59:47.555 (valid: PID 0x4158=16728; script event field fixed)
- enteronly-T1 | crashed A fresh PID15168 | enter=06:21:48.033 (sim remote-actor enter), no leave (sim stays 180s) | last_inbound_before_silence=06:21:48.872/55B | fault_werfault=06:21:48.606 (0.573 s after enter) | event=06:21:51.696 c0000005 offset=0x69e0430 (3.09 s after fault) | dump first 06:21:56.102 -> 155,106,440B 56.814, A gone 56.833 | utc=06:22:00.857
- a4only-T1 | alive_180 s A | enter=06:45:14.896 | leave=none | lastin=06:47:31.653 | werfault_first=none | dump_first=none | utc=06:47:31.676
- a4only-T2 | alive_180 s A | enter=06:51:22.753 | leave=none | lastin=06:53:39.853 | werfault_first=none | dump_first=none | utc=06:53:39.914
- a4only-T3 | alive_180 s A | enter=06:58:06.361 | leave=none | lastin=07:00:22.804 | werfault_first=none | dump_first=none | utc=07:00:22.847
- same-T2 | SAME/ENV= | world_name=Azoth_Dev | enter=07:15:08.824 | leave=none | fault_werfault=07:15:09.338 | fault_delay_enter_ms=514 | event=07:15:12.761 | offset=0x00000000069df5b0 | event_delay_enter_ms=3937 | event_minus_fault_ms=3423 | last_before_silence=07:15:09.747/379B/gap_ms=2900 | dump_first=07:15:16.583/size_now=155051994 | A_gone=07:15:17.190 | crashed A | utc=07:15:20.983
- same-T3 | SAME/ENV= | world_name=Azoth_Dev | enter=07:18:43.308 | leave=none | alive_90 s A | werfault=none | dump=none | lastin=07:20:13.396 | utc=07:20:13.447
- diff-T1 | SAME/ENV=0a3b7422-70d3-439f-838b-90f1e1971e2a | world_name=Azoth_Dev_2 | enter=07:24:27.220 | leave=none | alive_90 s A | werfault=none | dump=none | lastin=07:25:57.326 | utc=07:25:57.343
- diff-T2 | SAME/ENV=0a3b7422-70d3-439f-838b-90f1e1971e2a | world_name=Azoth_Dev_2 | enter=07:29:56.573 | leave=none | alive_90 s A | werfault=none | dump=none | lastin=07:31:26.636 | utc=07:31:26.665
- diff-T3 | SAME/ENV=0a3b7422-70d3-439f-838b-90f1e1971e2a | world_name=Azoth_Dev_2 | enter=07:40:16.981 | leave=none | alive_90 s A | werfault=none | dump=none | lastin=07:41:46.993 | utc=07:41:47.024
- diff-T4 | SAME/ENV=0a3b7422-70d3-439f-838b-90f1e1971e2a | world_name=Azoth_Dev_2 | enter=07:44:12.995 | leave=none | alive_90 s A | werfault=none | dump=none | lastin=07:45:43.043 | utc=07:45:43.098
- diff-T5 | SAME/ENV=0a3b7422-70d3-439f-838b-90f1e1971e2a | world_name=Azoth_Dev_2 | enter=07:50:31.808 | leave=none | alive_90 s A | werfault=none | dump=none | lastin=07:52:01.913 | utc=07:52:01.939
- diff-T6 | SAME/ENV=0a3b7422-70d3-439f-838b-90f1e1971e2a | world_name=Azoth_Dev_2 | enter=07:58:04.484 | leave=none | alive_90 s A | werfault=none | dump=none | lastin=07:59:34.546 | utc=07:59:34.562
- Identity split build: EVERFALL_REMOTE_IDENTITY (uuid-diff-name-same / uuid-same-name-diff, outfit kept as A/step1); worldd SHA-256 2a27c9875d5a588c459dfb2a76a785cd676bd632080049d1eda3da0cc27d22e4.
- splitA-T1 | SAME/ENV=0a3b7422-70d3-439f-838b-90f1e1971e2a | world_name=Azoth_Dev | enter=08:14:02.319 | leave=none | alive_90 s A | werfault=none | dump=none | lastin=08:15:32.378 | utc=08:15:32.408
- splitA-T2 | SAME/ENV=0a3b7422-70d3-439f-838b-90f1e1971e2a | remote_env=uuid-diff-name-same | world_name=Azoth_Dev | enter=08:46:58.001 | leave=none | alive_90 s A | werfault=none | dump=none | lastin=08:48:28.092 | utc=08:48:28.110
- splitA-T3 | SAME/ENV=0a3b7422-70d3-439f-838b-90f1e1971e2a | remote_env=uuid-diff-name-same | world_name=Azoth_Dev | enter=08:49:26.380 | leave=none | alive_90 s A | werfault=none | dump=none | lastin=08:50:56.435 | utc=08:50:56.481
- splitA-T4 | SAME/ENV=0a3b7422-70d3-439f-838b-90f1e1971e2a | remote_env=uuid-diff-name-same | world_name=Azoth_Dev | enter=08:51:47.115 | leave=none | alive_90 s A | werfault=none | dump=none | lastin=08:53:17.191 | utc=08:53:17.214
- splitA-T5 | SAME/ENV=0a3b7422-70d3-439f-838b-90f1e1971e2a | remote_env=uuid-diff-name-same | world_name=Azoth_Dev | enter=08:54:07.019 | leave=none | alive_90 s A | werfault=none | dump=none | lastin=08:55:37.070 | utc=08:55:37.083
- splitA-T6 | SAME/ENV=0a3b7422-70d3-439f-838b-90f1e1971e2a | remote_env=uuid-diff-name-same | world_name=Azoth_Dev | enter=08:56:26.108 | leave=none | alive_90 s A | werfault=none | dump=none | lastin=08:57:56.182 | utc=08:57:56.211
- splitB-T1 | SAME/ENV= | remote_env=uuid-same-name-diff | world_name=Azoth_Dev_2 | enter=08:59:40.036 | leave=none | fault_werfault=08:59:40.590 | fault_delay_enter_ms=554 | event=08:59:43.600 | offset=0x00000000007cf4f8 | event_delay_enter_ms=3564 | event_minus_fault_ms=3010 | last_before_silence=08:59:40.818/55B/gap_ms=2700 | dump_first=08:59:48.693/size_now=155043207 | A_gone=08:59:49.237 | crashed A | utc=08:59:53.103
- realB-T1 | REAL B name=Azoth_Dev_2 actor=0a1b2c3d4e5f60718293a4b5c6d7e8f9 | enter=09:07:32.654 | alive_90 s A+B | werfault=none | dump=none | lastinA=09:09:02.685 | utc=09:09:02.735
- realB-T2 | REAL B name=Azoth_Dev_2 actor=0a1b2c3d4e5f60718293a4b5c6d7e8f9 | enter=09:10:46.732 | alive_90 s A+B | werfault=none | dump=none | lastinA=09:12:16.833 | utc=09:12:16.854
- realB-T3 | REAL B name=Azoth_Dev_2 actor=0a1b2c3d4e5f60718293a4b5c6d7e8f9 | enter=09:14:01.487 | alive_90 s A+B | werfault=none | dump=none | lastinA=09:15:31.540 | utc=09:15:31.588
- realB-T4 | REAL B name=Azoth_Dev_2 actor=0a1b2c3d4e5f60718293a4b5c6d7e8f9 | enter=09:17:14.964 | alive_90 s A+B | werfault=none | dump=none | lastinA=09:18:45.004 | utc=09:18:45.067
- realB-T5 | REAL B name=Azoth_Dev_2 actor=0a1b2c3d4e5f60718293a4b5c6d7e8f9 | enter=09:20:21.548 | alive_90 s A+B | werfault=none | dump=none | lastinA=09:21:51.625 | utc=09:21:51.672
- realB-T6 | REAL B name=Azoth_Dev_2 actor=0a1b2c3d4e5f60718293a4b5c6d7e8f9 | enter=09:23:25.549 | alive_90 s A+B | werfault=none | dump=none | lastinA=09:24:55.624 | utc=09:24:55.668
NEXT: task complete; conclusion above; follow-up live fix validation in run-20261227-leave-crash-fix-validation.
