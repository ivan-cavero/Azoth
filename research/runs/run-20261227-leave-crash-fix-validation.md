---
id: run-20261227-leave-crash-fix-validation
date: 2026-12-27
title: Validate the published shared-character fix and login race fix live
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: dd5c7eae5f43fc18139febf47225e7b07e43badb30c1b1c2452decd0b397e59d
folder: .azoth/logs/runs/run-20261227-leave-crash-fix-validation
findings: []
---

## Question

Validate the published fix (origin/main ba7a91cf, includes 08d88527 one live session per character
+ never show a player to itself, and login race fix): (a) simulated forced to A's character in
front of fresh A (3 trials), (c) simulated own character 5 rounds with same A, (3) six fresh
real A+B pairs started together, (4) two real + simulated own character 10 minutes.

## Setup

- New detached worktree %TEMP%\opencode\everfall-fix-validation-08d88527
  at ba7a91cf12db10075919ecad9615ff8f1fff2ac0 (origin/main, includes 08d88527 and login race
  fix(gateway): give each announced client its own login when two arrive together), own target.
- Built: worldd SHA-256 dd5c7eae5f43fc18139febf47225e7b07e43badb30c1b1c2452decd0b397e59d;
  gateway 1d2f38c02a3e9acee514e679721adc708b940c0ee52d98ee29501e93834b3290; sim-client
  d17f02cb425c953cb7cc077410d21aa3aa4379adc8bdd9feb57059fecf85fa71. No throwaway switches.
- Originals backed up in run folder: worldd 9c0699b1..., gateway 8f837ca5.... Public cert
  written by worldd to EVERFALL_PUBLIC_CERT_FILE; sim uses --cert. EAC absent; times UTC.

## Result

- Step 1 split: already done on isolation build ([isolation](../runs/run-20261227-leave-crash-isolation.md)):
  different UUID, same name (and A outfit) 6/6 survivals (splitA-T1..T6); same UUID different name
  crashed (splitB-T1, offset 0x7cf4f8, fault 0.554 s after enter). Guard compares UUID.

### Setup note: gateway repo and world id

- The worktree-built gateway resolves its mock discovery dir from its compile-time
  CARGO_MANIFEST_DIR (worktree/.azoth), while old main efm writes announcements to main
  .azoth. A directory junction worktree/.azoth -> main/.azoth aligned both; stale
  next-logins cleared before each login.
- Default live login binds A and B to world 002 (windsward) or 005 depending on region
  host, while sim-client hardcodes WORLD_ID 00000000-0000-4000-8000-000000000001. The
  duplicate rule keys (world_id, character_id); with A on 002/005 and sim forced to A's
  character no duplicate close fired (kick1/kick3: 0 closes, own-character lines only).
  For steps 2-4 a temporary untracked gateway override
  .azoth/gateway/mock_discovery/worlds.json (only world 001 ACTIVE) put both real clients
  and sim on world 001. No code switch was added.

### Step 2a — sim forced to A's character in front of fresh A (3 valid trials)

- Invalid pre-trials: kick-T1/kick-valid-1 (gateway announcement mismatch gave A instance 2
  while sim forced instance 1/char B); kick1 and kick3 (A world 002/005 vs sim world 001:
  no close, both hid each other as own-character). Kept in trial lines below.
- Valid trials kick2, kick4 (sim --reconnects 3), kick5, all fresh A, A char 11111111,
  world 001, sim --character 11111111:

| Trial | Duplicate closes | Timing | What real A did |
| --- | --- | --- | --- |
| kick2 | 2 | sim closes A at 10:24:54.107; A re-registers 10:24:56.232 (2.125 s) and closes sim | popup event Popup_OnConnectionFail_InWorld (@mm_csdkerr_disconnect 2), state InGame->Disconnected->QueryGameUpdateCheck->QueueGameLogin->...->InGame; not menu; auto retry count 0; reloaded NewWorld_VitaeEterna; no crash |
| kick4 | 8 | closes 15.889, 17.959, 18.024, 20.159, 20.224, 22.306, 22.371, 24.509; periods ms 2070,66,2135,65,2082,65,2137 | A auto-reconnect 2.07-2.14 s; sim --reconnects reconnects in 65-66 ms and kicks A again: loop repeats ~2.20 s per full cycle; A ended InGame 25.791, alive |
| kick5 | 2 | closes 17.209, 19.349; A reconnect 2.140 s | same auto retry, InGame 20.781, alive |

- No duplicate close means sim's registration closed A first (latest wins); A's auto
  reconnect closed sim. A never went back to the menu and never crashed; one copy only
  because duplicate rule leaves one live session. Step 2b: with same world the own-character
  guard is not what closes the pair (own_character_lines=0); rely on its unit tests.
- Screenshots t1/t3/t10/t25/t45 and Game.log copies saved per trial.

### Step 2c — simulated own character, 5 rounds with the same A

- A pid 23316 (char 11111111, world 001) stayed in world through all rounds; sim default
  character e2ce394d-0923-4337-8c1f-5c1345cbc034 (name Azoth_Dev_3), distinct from A.
- Each round: (1) sim enters, walks and leaves clean after 5 s; (2) sim returns, walks 3 s
  then goes silent -> server silence close 10 s later (13.0 s enter->leave). Both waits:
  A alive/in_world, to A exactly 1 sim enter, 1 leave, 60-100 move lines per session, no
  duplicate copy, own-character 0; no crash.
- Rounds2-r1..r5 (same A), end alive/in_world +5 s after round 5:
  clean live_ms 5001,5000,5000,5000,5000; silence live_ms 13001,13001,13001,13000,13001.
- First rounds attempt r1..r3 also passed with same A, but tool timeout cut it before r4
  (harness waited full 16 s after leave because leave lines have no name=); rerun
  rounds2-r1..r5 fixed. Screenshots trial-rounds2-r*-clean-A.png and world logs saved.

### Step 3 — login race, 6 fresh real A+B pairs

- Each pair fresh services + fresh A/B (efm start A B back-to-back, launchAandB ~5.0-5.6 s),
  then enter A, enter B, both in_world; both walk (one 700 ms W each, world log move line
  seen for each); record registrations from world log; B closed (leave seen) and returned
  (efm start B; efm enter B), then observed 30 s. A/B alive, no crash all 6. Same build
  dd5c7eae / gateway 1d2f38c0; world override 001.

| Pair | A registered (peer) | B registered (peer) | Differ | Swapped | B return char | Result |
| --- | --- | --- | --- | --- | --- | --- |
| race1b | 0a3b7422 (27000) | 11111111 (27001) | yes | yes | 0a3b7422 (same as A) | duplicate loop, no crash, both alive |
| race2 | 0a3b7422 (27000) | 11111111 (27001) | yes | yes | 0a3b7422 (log) | duplicate loop, no crash, both alive |
| race3 | 0a3b7422 (27000) | 11111111 (27001) | yes | yes | 0a3b7422 | duplicate loop 8 closes, no crash |
| race4 | 11111111 (27000) | 0a3b7422 (27001) | yes | no | 0a3b7422 | no loop, A/B in_world, no crash |
| race5 | 0a3b7422 (27000) | 11111111 (27001) | yes | yes | 0a3b7422 | duplicate loop 8 closes, no crash |
| race6 | 11111111 (27000) | 0a3b7422 (27001) | yes | no | 0a3b7422 | no loop, A/B in_world, no crash |

- Characters differed 6/6; swapped 4/6 (A got B's instance2 char, B got A's instance1 char).
  On swapped pairs B returned announcing slot 2 -> same char 0a3b7422 that A held, so the
  duplicate rule kicked A/B in a ~2.2 s loop (no crash, both alive); non-swapped B kept its
  own distinct char and both stayed in_world. race2 B-return line fields were '?' due to a
  harness regex quoting bug; its world log shows B returned 0a3b7422 at 11:11:36 and
  duplicate closes at 11:11:36..11:12:05. race1-interrupted (11:00) cut at 145 s timeout
  before save; race1b repeated pair 1.

### Step 4 — two real clients + simulated own character, 10 minutes

- Same build (worldd dd5c7eae, gateway 1d2f38c0, sim d17f02cb), world 001.
  A pid 18300 char 11111111 actor 00112233445566778899aabbccddeeff (peer 27000);
  B pid 3360 char 0a3b7422 actor 0a1b2c3d4e5f60718293a4b5c6d7e8f9 (peer 27001);
  sim pid 9544 own char e2ce394d-0923-4337-8c1f-5c1345cbc034 actor
  00112233445576778899aabbccddeeff (peer 53914). All in world 11:42:11.266.
- 600.3 s in world, A/B/sim alive, A/B in_world, crash=none; sim left clean at ~610 s
  (exit 0), report remote actors: entered 2, left 0.
- Everybody saw everybody (world log, full period): seen_by_A = Azoth_Dev_2 + Azoth_Dev_3;
  seen_by_B = Azoth_Dev + Azoth_Dev_3; seen_by_sim = Azoth_Dev + Azoth_Dev_2. Log
  remote_enters=6, leaves=0, duplicate_closes=0, own_character=0; no duplicate copy.
- Pictures from both: three-spawn/arranged/mid/end-A.png and -B.png plus compare sheets;
  full-size arranged B shows A + B + sim; at the 10-min A angle the sim was occluded by A's
  body, so a short same-build follow-up arrangement (A s 250 ms, B d 250 ms, sim stand)
  saved three-picfix-1-A.png and three-picfix-1-B.png showing all three labels and outfits
  from both clients; sign-in/out clean, services stopped after.
- Conclusion: published fixes validated live; no crash in steps 2a (kick closes/loop only),
  2c (5 rounds), 3 (6 fresh pairs), 4 (10 min 3 players). client-rejoin-crash pending can
  be marked done; known follow-ups are the swapped-pair B-return kick loop and world/sim
  world-id mismatch.

## Not tested

- Ticket-identity enforce mode (own-character guard exercised only by unit tests).
- Stock client, >3 players, sim height/record-90 comparison (not needed after UUID answer).
- Swapped pairs were observed 30 s after B return; the kick loop continued without crash.
- Extra picfix session was short (not part of the 10-min timer; same binaries).

## Trials log

- kick-T1 | sim_forced_A_char start=09:38:58.111 | A_pid_alive=True A_stage=in_world sim_alive=False | duplicate_closes=0 first=none deltas_ms= | events=4 | gl= | utc=09:39:48.505
- kick-valid-1 | sim_forced_A_char=0a3b7422-70d3-439f-838b-90f1e1971e2a start=09:49:14.111 | A_pid_alive=True A_stage=in_world sim_alive=True | duplicate_closes=0 first=none deltas_ms= | events=4 | gl= | utc=09:50:10.109
- kick1 | sim_forced_A_char=11111111-1111-1111-1111-111111111111 sim_start=10:15:09.111 | a_world=00000000-0000-4000-8000-000000000002 all_regs=[10:14:59.012/11111111/p27000;10:15:09.935/11111111/p63551] dup_closes=0 dup_times=[] dup_periods_ms=[] own_character_lines=5958 enters=0 leaves=0 A_pid_alive=True A_stage=in_world sim_alive=True shots=4 | gl_last=<2026-12-27 10:14:59.020>: [Info] (AZCore): [GameConnection] Update state WaitingForREPConnection to new state WaitingForActorGameConnection || <2026-12-27 10:14:59.168>: [Info] (AZCore): [GameConnection] Update state WaitingForActorGameConnection to new state WaitingForSpawnPoint || <2026-12-27 10:14:59.222>: [Info] (AZCore): [GameConnection] Update state WaitingForSpawnPoint to new state WaitingForPlayerSpawn || <2026-12-27 10:14:59.534>: [Info] (AZCore): [AsyncMapUnload] Lumberyard Connection State: "WaitingForPlayerSpawn" || <2026-12-27 10:14:59.993>: [Info]: [ERROR] RMIDispatch: The facet target ID couldn't be found when trying to dispatch the RMI message. {"targetLocalId":17927683702927333620,"messageType":"Gr || <2026-12-27 10:15:00.314>: [Info] (AZCore): [GameConnection] Update state WaitingForPlayerSpawn to new state InGame | utc=10:16:10.702
- kick2 | sim_forced_A_char=11111111-1111-1111-1111-111111111111 sim_start=10:24:54.111 | a_world=00000000-0000-4000-8000-000000000001 all_regs=[10:24:43.135/11111111/p27000;10:24:54.107/11111111/p63379;10:24:56.232/11111111/p27001] dup_closes=2 dup_times=[10:24:54.107,10:24:56.232] dup_periods_ms=[2125] own_character_lines=0 enters=0 leaves=0 A_pid_alive=True A_stage=in_world sim_alive=False shots=4 | gl_last=<2026-12-27 10:24:56.244>: [Info] (AZCore): [GameConnection] Update state WaitingForREPConnection to new state WaitingForActorGameConnection || <2026-12-27 10:24:56.394>: [Info] (AZCore): [GameConnection] Update state WaitingForActorGameConnection to new state WaitingForSpawnPoint || <2026-12-27 10:24:56.444>: [Info] (AZCore): [GameConnection] Update state WaitingForSpawnPoint to new state WaitingForPlayerSpawn || <2026-12-27 10:24:56.922>: [Info] (AZCore): [AsyncMapUnload] Lumberyard Connection State: "WaitingForPlayerSpawn" || <2026-12-27 10:24:57.101>: [Info]: [ERROR] RMIDispatch: The facet target ID couldn't be found when trying to dispatch the RMI message. {"targetLocalId":17927683702927333620,"messageType":"Gr || <2026-12-27 10:24:57.534>: [Info] (AZCore): [GameConnection] Update state WaitingForPlayerSpawn to new state InGame | utc=10:25:54.483
- kick3 | sim_forced_A_char=11111111-1111-1111-1111-111111111111 sim_start=10:29:20.111 | a_world=00000000-0000-4000-8000-000000000005 all_regs=[10:29:09.095/11111111/p27000;10:29:20.360/11111111/p60155] dup_closes=0 dup_times=[] dup_periods_ms=[] own_character_lines=2472 enters=0 leaves=0 A_pid_alive=True A_stage=in_world sim_alive=True shots=4 | gl_last=<2026-12-27 10:29:09.101>: [Info] (AZCore): [GameConnection] Update state WaitingForREPConnection to new state WaitingForActorGameConnection || <2026-12-27 10:29:09.251>: [Info] (AZCore): [GameConnection] Update state WaitingForActorGameConnection to new state WaitingForSpawnPoint || <2026-12-27 10:29:09.301>: [Info] (AZCore): [GameConnection] Update state WaitingForSpawnPoint to new state WaitingForPlayerSpawn || <2026-12-27 10:29:09.618>: [Info] (AZCore): [AsyncMapUnload] Lumberyard Connection State: "WaitingForPlayerSpawn" || <2026-12-27 10:29:10.094>: [Info]: [ERROR] RMIDispatch: The facet target ID couldn't be found when trying to dispatch the RMI message. {"targetLocalId":17927683702927333620,"messageType":"Gr || <2026-12-27 10:29:10.421>: [Info] (AZCore): [GameConnection] Update state WaitingForPlayerSpawn to new state InGame | utc=10:29:45.896
- kick4-interrupted | started 10:31:17 (worldd-public.pem) then provider restart cut it before any registration; repeat as kick4
- kick4 | sim_forced_A_char=11111111-1111-1111-1111-111111111111 sim_start=10:35:15.111 | a_world=00000000-0000-4000-8000-000000000001 all_regs=[10:35:04.625/11111111/p27000;10:35:15.889/11111111/p55818;10:35:17.959/11111111/p27001;10:35:18.024/11111111/p63124;10:35:20.159/11111111/p27002;10:35:20.224/11111111/p63125;10:35:22.306/11111111/p27003;10:35:22.371/11111111/p49304;10:35:24.509/11111111/p27004] dup_closes=8 dup_times=[10:35:15.889,10:35:17.959,10:35:18.024,10:35:20.159,10:35:20.224,10:35:22.306,10:35:22.371,10:35:24.509] dup_periods_ms=[2070,66,2135,65,2082,65,2137] own_character_lines=0 enters=0 leaves=0 A_pid_alive=True A_stage=loading_world sim_alive=False shots=4 | gl_last=<2026-12-27 10:35:24.517>: [Info] (AZCore): [GameConnection] Update state WaitingForREPConnection to new state WaitingForActorGameConnection || <2026-12-27 10:35:24.667>: [Info] (AZCore): [GameConnection] Update state WaitingForActorGameConnection to new state WaitingForSpawnPoint || <2026-12-27 10:35:24.717>: [Info] (AZCore): [GameConnection] Update state WaitingForSpawnPoint to new state WaitingForPlayerSpawn || <2026-12-27 10:35:25.197>: [Info] (AZCore): [AsyncMapUnload] Lumberyard Connection State: "WaitingForPlayerSpawn" || <2026-12-27 10:35:25.379>: [Info]: [ERROR] RMIDispatch: The facet target ID couldn't be found when trying to dispatch the RMI message. {"targetLocalId":17927683702927333620,"messageType":"Gr || <2026-12-27 10:35:25.791>: [Info] (AZCore): [GameConnection] Update state WaitingForPlayerSpawn to new state InGame | utc=10:35:46.166
- kick5 | sim_forced_A_char=11111111-1111-1111-1111-111111111111 sim_start=10:37:17.111 | a_world=00000000-0000-4000-8000-000000000001 all_regs=[10:37:05.921/11111111/p27000;10:37:17.209/11111111/p62738;10:37:19.349/11111111/p27001] dup_closes=2 dup_times=[10:37:17.209,10:37:19.349] dup_periods_ms=[2140] own_character_lines=0 enters=0 leaves=0 A_pid_alive=True A_stage=loading_world sim_alive=False shots=3 | gl_last=<2026-12-27 10:37:19.355>: [Info] (AZCore): [GameConnection] Update state WaitingForREPConnection to new state WaitingForActorGameConnection || <2026-12-27 10:37:19.506>: [Info] (AZCore): [GameConnection] Update state WaitingForActorGameConnection to new state WaitingForSpawnPoint || <2026-12-27 10:37:19.555>: [Info] (AZCore): [GameConnection] Update state WaitingForSpawnPoint to new state WaitingForPlayerSpawn || <2026-12-27 10:37:20.052>: [Info] (AZCore): [AsyncMapUnload] Lumberyard Connection State: "WaitingForPlayerSpawn" || <2026-12-27 10:37:20.275>: [Info]: [ERROR] RMIDispatch: The facet target ID couldn't be found when trying to dispatch the RMI message. {"targetLocalId":17927683702927333620,"messageType":"Gr || <2026-12-27 10:37:20.781>: [Info] (AZCore): [GameConnection] Update state WaitingForPlayerSpawn to new state InGame | utc=10:37:32.443
- rounds-r1 | A_pid=19768 A_alive_after=True A_stage=in_world | clean: simChar=e2ce394d-0923-4337-8c1f-5c1345cbc034 name=Azoth_Dev_3,Azoth_Dev regs=1 enters=2 moves=99 leaves=1 enter=10:42:23.568 leave=10:42:28.568 live_ms=5000 | return_silence: regs=1 enters=2 moves=60 leaves=1 enter=10:42:30.889 leave=10:42:43.889 live_ms=13000 | shots=1 | utc=10:42:59.074
- rounds-r2 | A_pid=19768 A_alive_after=True A_stage=in_world | clean: simChar=e2ce394d-0923-4337-8c1f-5c1345cbc034 name=Azoth_Dev_3,Azoth_Dev regs=1 enters=2 moves=99 leaves=1 enter=10:42:59.670 leave=10:43:04.670 live_ms=5001 | return_silence: regs=1 enters=2 moves=60 leaves=1 enter=10:43:06.870 leave=10:43:19.871 live_ms=13001 | shots=1 | utc=10:43:35.028
- rounds-r3 | A_pid=19768 A_alive_after=True A_stage=in_world | clean: simChar=e2ce394d-0923-4337-8c1f-5c1345cbc034 name=Azoth_Dev_3,Azoth_Dev regs=1 enters=2 moves=99 leaves=1 enter=10:43:35.572 leave=10:43:40.571 live_ms=5000 | return_silence: regs=1 enters=2 moves=60 leaves=1 enter=10:43:42.811 leave=10:43:55.812 live_ms=13001 | shots=1 | utc=10:44:10.985
- rounds2-r1 | A_pid=23316 A_alive_after=True A_stage=in_world | clean: simChar=e2ce394d-0923-4337-8c1f-5c1345cbc034 regs=1 sim_enters_to_A=1 moves_to_A=99 leaves_to_A=1 enter=10:49:27.712 leave=10:49:32.713 live_ms=5001 | return_silence: regs=1 sim_enters_to_A=1 moves_to_A=60 leaves_to_A=1 enter=10:49:33.712 leave=10:49:46.713 live_ms=13001 | shots=1 | utc=10:49:47.087
- rounds2-r2 | A_pid=23316 A_alive_after=True A_stage=in_world | clean: simChar=e2ce394d-0923-4337-8c1f-5c1345cbc034 regs=1 sim_enters_to_A=1 moves_to_A=100 leaves_to_A=1 enter=10:49:47.693 leave=10:49:52.693 live_ms=5000 | return_silence: regs=1 sim_enters_to_A=1 moves_to_A=60 leaves_to_A=1 enter=10:49:53.673 leave=10:50:06.674 live_ms=13001 | shots=1 | utc=10:50:07.092
- rounds2-r3 | A_pid=23316 A_alive_after=True A_stage=in_world | clean: simChar=e2ce394d-0923-4337-8c1f-5c1345cbc034 regs=1 sim_enters_to_A=1 moves_to_A=100 leaves_to_A=1 enter=10:50:07.634 leave=10:50:12.634 live_ms=5000 | return_silence: regs=1 sim_enters_to_A=1 moves_to_A=60 leaves_to_A=1 enter=10:50:13.514 leave=10:50:26.515 live_ms=13001 | shots=1 | utc=10:50:26.906
- rounds2-r4 | A_pid=23316 A_alive_after=True A_stage=in_world | clean: simChar=e2ce394d-0923-4337-8c1f-5c1345cbc034 regs=1 sim_enters_to_A=1 moves_to_A=99 leaves_to_A=1 enter=10:50:27.454 leave=10:50:32.454 live_ms=5000 | return_silence: regs=1 sim_enters_to_A=1 moves_to_A=60 leaves_to_A=1 enter=10:50:33.295 leave=10:50:46.295 live_ms=13000 | shots=1 | utc=10:50:46.749
- rounds2-r5 | A_pid=23316 A_alive_after=True A_stage=in_world | clean: simChar=e2ce394d-0923-4337-8c1f-5c1345cbc034 regs=1 sim_enters_to_A=1 moves_to_A=100 leaves_to_A=1 enter=10:50:47.295 leave=10:50:52.295 live_ms=5000 | return_silence: regs=1 sim_enters_to_A=1 moves_to_A=60 leaves_to_A=1 enter=10:50:53.175 leave=10:51:06.176 live_ms=13001 | shots=1 | utc=10:51:06.593
- rounds2-end | A_pid=23316 A_alive=True A_stage=in_world after_5s_final_round | utc=10:51:11.677
- race1-interrupted | pair 1 started 10:58:30, both entered char 11111111/0a3b7422, B closed and returned 11:00:14, tool timeout hit at ~11:00:46 during observe before save; repeat race1b
- pair-race1b | idx=1 | worldHash=dd5c7eae5f43fc18139febf47225e7b07e43badb30c1b1c2452decd0b397e59d gwHash=1d2f38c02a3e9acee514e679721adc708b940c0ee52d98ee29501e93834b3290 | launchAandB_ms=5060 | A_actor=00112233445566778899aabbccddeeff A_peer=27000 A_char=0a3b7422-70d3-439f-838b-90f1e1971e2a | B_actor=0a1b2c3d4e5f60718293a4b5c6d7e8f9 B_peer=27001 B_char=11111111-1111-1111-1111-111111111111 | differ=True swapped=True | walk_moves_A=1 walk_moves_B=1 key_out=[{"posted":["key","A","w","700"]}|{"posted":["key","B","w","700"]}] | B_closed=leave_seen A_left=False | B_return_actor= peer=? char=? in_ms=32478 | observe_30s A_alive=True B_alive=True A_stage=loading_world B_stage=disconnected crash=none at= werfault=none | utc=11:06:43.388
- pair-race2 | idx=2 | worldHash=dd5c7eae5f43fc18139febf47225e7b07e43badb30c1b1c2452decd0b397e59d gwHash=1d2f38c02a3e9acee514e679721adc708b940c0ee52d98ee29501e93834b3290 | launchAandB_ms=5515 | A_actor=00112233445566778899aabbccddeeff A_peer=27000 A_char=0a3b7422-70d3-439f-838b-90f1e1971e2a | B_actor=0a1b2c3d4e5f60718293a4b5c6d7e8f9 B_peer=27001 B_char=11111111-1111-1111-1111-111111111111 | differ=True swapped=True | walk_moves_A=1 walk_moves_B=1 | B_closed=leave_seen A_left=False | B_return_actor= peer= char= in_ms=32183 return_regs=[] return_dup_closes=[11:11:36.227,11:11:38.358,11:11:48.454,11:11:50.568,11:11:55.817,11:11:57.934,11:12:03.158,11:12:05.322] | observe_30s A_alive=True B_alive=True A_stage=loading_world B_stage=disconnected crash=none at= werfault=none | utc=11:12:10.124
- pair-race3 | idx=3 | worldHash=dd5c7eae5f43fc18139febf47225e7b07e43badb30c1b1c2452decd0b397e59d gwHash=1d2f38c02a3e9acee514e679721adc708b940c0ee52d98ee29501e93834b3290 | launchAandB_ms=5632 | A_actor=00112233445566778899aabbccddeeff A_peer=27000 A_char=0a3b7422-70d3-439f-838b-90f1e1971e2a | B_actor=0a1b2c3d4e5f60718293a4b5c6d7e8f9 B_peer=27001 B_char=11111111-1111-1111-1111-111111111111 | differ=True swapped=True | walk_moves_A=1 walk_moves_B=1 | B_closed=leave_seen A_left=False | B_return_actor=00112233445576778899aabbccddeeff peer=27001 char=0a3b7422-70d3-439f-838b-90f1e1971e2a in_ms=32610 return_regs=[2026-12-27T1/0a3b7422/p27001;2026-12-27T1/0a3b7422/p27002] return_dup_closes=[11:15:42.140,11:15:44.272,11:15:54.382,11:15:56.562,11:16:02.212,11:16:04.471,11:16:10.177,11:16:12.411] | observe_30s A_alive=True B_alive=True A_stage=loading_world B_stage=disconnected crash=none at= werfault=none | utc=11:16:15.847
- pair-race4 | idx=4 | worldHash=dd5c7eae5f43fc18139febf47225e7b07e43badb30c1b1c2452decd0b397e59d gwHash=1d2f38c02a3e9acee514e679721adc708b940c0ee52d98ee29501e93834b3290 | launchAandB_ms=5427 | A_actor=00112233445566778899aabbccddeeff A_peer=27000 A_char=11111111-1111-1111-1111-111111111111 | B_actor=0a1b2c3d4e5f60718293a4b5c6d7e8f9 B_peer=27001 B_char=0a3b7422-70d3-439f-838b-90f1e1971e2a | differ=True swapped=False | walk_moves_A=1 walk_moves_B=1 | B_closed=leave_seen A_left=False | B_return_actor=00112233445576778899aabbccddeeff peer=27001 char=0a3b7422-70d3-439f-838b-90f1e1971e2a in_ms=49477 return_regs=[2026-12-27T1/0a3b7422/p27001] return_dup_closes=[] | observe_30s A_alive=True B_alive=True A_stage=in_world B_stage=in_world crash=none at= werfault=none | utc=11:19:27.222
- pair-race5 | idx=5 | worldHash=dd5c7eae5f43fc18139febf47225e7b07e43badb30c1b1c2452decd0b397e59d gwHash=1d2f38c02a3e9acee514e679721adc708b940c0ee52d98ee29501e93834b3290 | launchAandB_ms=5571 | A_actor=00112233445566778899aabbccddeeff A_peer=27000 A_char=0a3b7422-70d3-439f-838b-90f1e1971e2a | B_actor=0a1b2c3d4e5f60718293a4b5c6d7e8f9 B_peer=27001 B_char=11111111-1111-1111-1111-111111111111 | differ=True swapped=True | walk_moves_A=1 walk_moves_B=1 | B_closed=leave_seen A_left=False | B_return_actor=00112233445576778899aabbccddeeff peer=27001 char=0a3b7422-70d3-439f-838b-90f1e1971e2a in_ms=32943 return_regs=[2026-12-27T1/0a3b7422/p27001;2026-12-27T1/0a3b7422/p27002] return_dup_closes=[11:22:09.910,11:22:12.042,11:22:22.996,11:22:25.163,11:22:30.353,11:22:32.593,11:22:37.797,11:22:40.055] | observe_30s A_alive=True B_alive=True A_stage=loading_world B_stage=disconnected crash=none at= werfault=none | utc=11:22:43.571
- pair-race6 | idx=6 | worldHash=dd5c7eae5f43fc18139febf47225e7b07e43badb30c1b1c2452decd0b397e59d gwHash=1d2f38c02a3e9acee514e679721adc708b940c0ee52d98ee29501e93834b3290 | launchAandB_ms=5565 | A_actor=00112233445566778899aabbccddeeff A_peer=27000 A_char=11111111-1111-1111-1111-111111111111 | B_actor=0a1b2c3d4e5f60718293a4b5c6d7e8f9 B_peer=27001 B_char=0a3b7422-70d3-439f-838b-90f1e1971e2a | differ=True swapped=False | walk_moves_A=1 walk_moves_B=1 | B_closed=leave_seen A_left=False | B_return_actor=00112233445576778899aabbccddeeff peer=27001 char=0a3b7422-70d3-439f-838b-90f1e1971e2a in_ms=45446 return_regs=[2026-12-27T1/0a3b7422/p27001] return_dup_closes=[] | observe_30s A_alive=True B_alive=True A_stage=in_world B_stage=in_world crash=none at= werfault=none | utc=11:26:15.514
- three-start | worldHash=dd5c7eae5f43fc18139febf47225e7b07e43badb30c1b1c2452decd0b397e59d gwHash=1d2f38c02a3e9acee514e679721adc708b940c0ee52d98ee29501e93834b3290 simHash=d17f02cb425c953cb7cc077410d21aa3aa4379adc8bdd9feb57059fecf85fa71 | A_pid=18300 actor=00112233445566778899aabbccddeeff peer=27000 char=11111111-1111-1111-1111-111111111111 | B_pid=3360 actor=0a1b2c3d4e5f60718293a4b5c6d7e8f9 peer=27001 char=0a3b7422-70d3-439f-838b-90f1e1971e2a | sim_pid=9544 actor=00112233445576778899aabbccddeeff peer=53914 char=e2ce394d-0923-4337-8c1f-5c1345cbc034 | all_in_world_at=11:42:11.266 | seen_by_A=[Azoth_Dev_2:0a1b2c3d,Azoth_Dev_3:00112233] seen_by_B=[Azoth_Dev:00112233,Azoth_Dev_3:00112233] seen_by_sim=[Azoth_Dev:00112233,Azoth_Dev_2:0a1b2c3d] | pictures spawn/arranged A=True/True B=True/True compare=True/True | utc=11:42:15.437
- three-mid | elapsed_s=301 A_alive=True B_alive=True sim_alive=True stages=in_world/in_world pictures=True/True cmp=True | utc=11:47:12.317
- three-end | elapsed_s=600.3 A_alive=True B_alive=True sim_alive=True stages=in_world/in_world crash=none at= | seen_by_A=[Azoth_Dev_2:0a1b2c3d,Azoth_Dev_3:00112233] seen_by_B=[Azoth_Dev:00112233,Azoth_Dev_3:00112233] seen_by_sim=[Azoth_Dev:00112233,Azoth_Dev_2:0a1b2c3d] | log remote_enters=6 leaves=0 dup_closes=0 own_character=0 | pictures=True/True compare=True | utc=11:52:25.354
- three-sim-end | sim_exit=0 report=[remote actors: entered 2, left 0] A_alive=True B_alive=True sim_out=[udp: sent 24487 datagrams / 3920879 bytes; received 44797 datagrams / 35914087 bytes | carrier: sent 24484 datagrams / 3014589 bytes; received 44790 datagrams / 34255301 bytes | records received: 44792 | acks sent: 12281 | time to enter: 0.491 s | resends seen: 0 | remote actors: entered 2, left 0] sim_err=[] | utc=11:52:25.388
- three-picfix | same build dd5c7eae/1d2f38c0; A+B+sim arranged (A s 250 ms, B d 250 ms), caps 0/1 A=True/True B=True/True, all three visible from both; services stopped | utc=12:00:58.921
- restored binaries: worldd 9c0699b19858df50c6d2bef0136e6e923eec7fe675a15b1d33095ce1c466f4a8, gateway 8f837ca56b0d5a94b7a2be651a561d2c5681305e051efc6ca3d2e04de12c5200; services stopped; checks ok.
NEXT: validation complete; client-rejoin-crash done; report delivered.
