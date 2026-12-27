---
id: run-20261227-actor-guid-parity
date: 2026-12-27
title: Live one-bit actor GUID parity test and six generated actors
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: d877d776ebad1629daa999bf8ec5377b8396b11252b45cf8ea74c4e42463f5f2
folder: .azoth/logs/runs/run-20261227-actor-guid-parity
findings: []
---

## Question

Does changing only the lowest bit of the first byte of the actor GUID flip the client loading
stall (odd stalls, even enters)? Then with worktree actor-guid worldd and no
EVERFALL_PEER_ACTORS, do six generated GUIDs let A, B and four simulated players all enter
with no stall?

## Setup

- origin/main 8a261293; worldd d877d776ebut... no parity check yet. Private-patched
  97f17df3...; EAC absent; times UTC.
- One real client A per entry; fresh services with EVERFALL_PEER_ACTORS holding exactly one
  GUID. Stalled counted at 120 s after WaitingForPlayerSpawn with no GDERenderManager
  Init/player spawn. Any unexpected result repeated twice.
- Worktree %USERPROFILE%/.local/share/opencode/worktree/b4c77a/actor-guid copied to a
  throwaway folder; its worldd built; EVERFALL_PEER_ACTORS empty; A, B + 4 sims each own
  --character.

## Result

### Single-GUID lowest-bit test on current main worldd d877d776 (no check)
Each case: fresh services with EVERFALL_PEER_ACTORS holding exactly one GUID; fresh A; enter; stalled counted at 120 s after WaitingForPlayerSpawn with no GDERenderManager Init/player spawn. All four matched expectation; no repeats needed.

| Case | GUID (only lowest bit first byte differs) | Expected | Result | Evidence |
| --- | --- | --- | --- | --- |
| 1 | 1a2c3d4e5f60718293a4b5c6d7e8f90a (even 0x1a) | enter | entered 40.4 s | GDERenderManager Init 17:50:32.231, Player Actor 1A2C..., player spawn succeeds InGame |
| 2 | 01112233445566778899aabbccddeeff (odd 0x01) | stall | stalled 120 s | WaitingForPlayerSpawn 17:51:47.627; timeout 17:53:48.145; no GDERenderManager Init/Player Actor; stage disconnected |
| 3 | 0b1b2c3d4e5f60718293a4b5c6d7e8f9 (odd 0x0b) | stall | stalled 120 s | WaitingForPlayerSpawn 17:56:38.482; timeout 17:58:39.041; no GDERenderManager Init/Player Actor; stage disconnected |
| 4 | 2e112233445566778899aabbccddeeff (even 0x2e, new) | enter | entered 40.7 s | GDERenderManager Init 17:59:34.702, Player Actor 2E11..., player spawn succeeds InGame |

- Every world log session actor matched the configured GUID. The 1a2c (even) entered while its odd twin 1b2c is known bad; 0111 (odd) and 0b1b (odd) stalled while their known even twins 0011 and 0a1b are good; a new even 2e11 entered. First-byte low bit is the separator in 4/4 live cases.
- Case logs: bit1..bit4-A-Game.log, -A-entered/-stalled.png, bit*-world.log in run folder.

### Six generated actors with empty EVERFALL_PEER_ACTORS
- Copied worktree %USERPROFILE%/.local/share/opencode/worktree/b4c77a/actor-guid to
  %TEMP%/opencode/actor-guid-throwaway and built its worldd:
  SHA-256 4bb5eed921c0504c41592ca649fc62cadff06da2889c23ad4d5ff35a86037184.
- Ran with main binary temporarily replaced, EVERFALL_PEER_ACTORS='' (empty).
- 6 sessions, 6 unique generated actors, all first bytes even nonzero:
  - 26d38c51 (0x26), 4c0223df (0x4c), 58e5cfc0 (0x58),
    a473e342 (0xa4), d2120ae6 (0xd2), e01bc723 (0xe0).
- Characters registered: 11111111 (A Azoth_Dev), 0a3b7422 (B Azoth_Dev_2),
  e2ce394d, 04a344b8, c20356df, 23061862 (four sims).
- A and B both in_world, Game.log GDERenderManager Init + player spawn succeeds:
  A 18:07:46.511, B 18:08:02.625. Four sims: time to enter 0.498, 0.504, 0.505, 0.502 s;
  exit 0; each reported remote actors: entered 5, left 0. All six in, no stall.
- Pictures six-A.png and six-B.png saved. Main worldd restored to d877d776 after the run.

## Not tested

- No unexpected single-GUID result, so no repeat triples needed.
- Client internal first-byte check still not decompiled; only live bit test and generated GUIDs.
- Other actor counts >6 not tested live.

## Trials log

- bit1 | guid=1a2c3d4e5f60718293a4b5c6d7e8f90a expected=enter | worldHash=d877d776ebad1629daa999bf8ec5377b8396b11252b45cf8ea74c4e42463f5f2 world_pid=18912 A_pid=21800 | actor_line=[[2026-12-27T17:50:30.9431733Z] session actor=1a2c3d4e5f60718293a4b5c6d7e8f90a (peer 127.0.0.1:27000)] | entered=True stalled=False stage=in_world character=Azoth_Dev | time_to_world_s=40.4 | stalled_at=120 s | keylines=[<2026-12-27 17:50:12.182>: [Info] (AZCore): [streamingGDEManager] Initialize() || <2026-12-27 17:50:31.159>: [Info] (AZCore): [GameConnection] Update state WaitingForSpawnPoint to new state WaitingForPlayerSpawn || <2026-12-27 17:50:31.460>: [Info] (AZCore): [streamingGDEManager] Initialize() || <2026-12-27 17:50:31.471>: [Info] (AZCore): [AsyncMapUnload] Lumberyard Connection State: "WaitingForPlayerSpawn" || <2026-12-27 17:50:32.231>: [Info] (AZCore): [GDERenderManager] Init() || <2026-12-27 17:50:32.249>: [Info] (AZCore): [Game] LogEnvironmentString: Player Actor: 1A2C3D4E5F60718293A4B5C6D7E8F90A || <2026-12-27 17:50:32.278>: [Info] (AZCore): [GameConnection] GameConnectionWrapper: player spawn succeeds, in game || <2026-12-27 17:50:32.278>: [Info] (AZCore): [GameConnection] Update state WaitingForPlayerSpawn to new state InGame || <2026-12-27 17:50:32.278>: [Info] (AZCore): [Game] JavelinGame::OnConnectionSucceed] | utc=17:50:39.565
- bit2 | guid=01112233445566778899aabbccddeeff expected=stall | worldHash=d877d776ebad1629daa999bf8ec5377b8396b11252b45cf8ea74c4e42463f5f2 world_pid=13120 26684 A_pid=11932 | actor_line=[[2026-12-27T17:51:47.4190852Z] session actor=01112233445566778899aabbccddeeff (peer 127.0.0.1:27000)] | entered=False stalled=True stage=disconnected character= | time_to_world_s= | stalled_at=120 s | keylines=[<2026-12-27 17:51:28.210>: [Info] (AZCore): [streamingGDEManager] Initialize() || <2026-12-27 17:51:47.627>: [Info] (AZCore): [GameConnection] Update state WaitingForSpawnPoint to new state WaitingForPlayerSpawn || <2026-12-27 17:51:47.934>: [Info] (AZCore): [streamingGDEManager] Initialize() || <2026-12-27 17:51:47.946>: [Info] (AZCore): [AsyncMapUnload] Lumberyard Connection State: "WaitingForPlayerSpawn" || <2026-12-27 17:53:48.145>: [Info] (AZCore): [GameConnection] State(WaitingForPlayerSpawn) is timeout : frames 10, currentTimeoutIntervalCount 2 || <2026-12-27 17:53:48.145>: [Info]: [ERROR] GameConnection: Report Error: Reason: Errors::connection_player_timeout BannedUntilEpochMS: 0 {} || <2026-12-27 17:53:48.145>: [Info]: [ERROR] Game: JavelinGame::OnConnectionFail: Reason: Errors::connection_player_timeout {} || <2026-12-27 17:53:49.260>: [Info] (AZCore): [GameConnection] Update state WaitingForPlayerSpawn to new state Disconnected || <2026-12-27 17:53:49.260>: [Info]: [WARNING] Game: shouldRetryConnect=false, isErrorRetryable=false, currentRetryCount=0, error=Errors::connection_player_timeout {} || <2026-12-27 17:53:49.306>: [Info] (AZCore): [streamingGDEManager] Initialize()] | utc=17:53:49.523
- bit3 | guid=0b1b2c3d4e5f60718293a4b5c6d7e8f9 expected=stall | worldHash=d877d776ebad1629daa999bf8ec5377b8396b11252b45cf8ea74c4e42463f5f2 world_pid=15060 A_pid=14004 | actor_line=[[2026-12-27T17:56:38.275631Z] session actor=0b1b2c3d4e5f60718293a4b5c6d7e8f9 (peer 127.0.0.1:27000)] | entered=False stalled=True stage=disconnected character= | time_to_world_s= | stalled_at=120 s | keylines=[<2026-12-27 17:56:19.989>: [Info] (AZCore): [streamingGDEManager] Initialize() || <2026-12-27 17:56:38.482>: [Info] (AZCore): [GameConnection] Update state WaitingForSpawnPoint to new state WaitingForPlayerSpawn || <2026-12-27 17:56:38.794>: [Info] (AZCore): [streamingGDEManager] Initialize() || <2026-12-27 17:56:38.806>: [Info] (AZCore): [AsyncMapUnload] Lumberyard Connection State: "WaitingForPlayerSpawn" || <2026-12-27 17:58:39.041>: [Info] (AZCore): [GameConnection] State(WaitingForPlayerSpawn) is timeout : frames 10, currentTimeoutIntervalCount 2 || <2026-12-27 17:58:39.041>: [Info]: [ERROR] GameConnection: Report Error: Reason: Errors::connection_player_timeout BannedUntilEpochMS: 0 {} || <2026-12-27 17:58:39.041>: [Info]: [ERROR] Game: JavelinGame::OnConnectionFail: Reason: Errors::connection_player_timeout {} || <2026-12-27 17:58:40.157>: [Info] (AZCore): [GameConnection] Update state WaitingForPlayerSpawn to new state Disconnected || <2026-12-27 17:58:40.157>: [Info]: [WARNING] Game: shouldRetryConnect=false, isErrorRetryable=false, currentRetryCount=0, error=Errors::connection_player_timeout {} || <2026-12-27 17:58:40.202>: [Info] (AZCore): [streamingGDEManager] Initialize()] | utc=17:58:42.781
- bit4 | guid=2e112233445566778899aabbccddeeff expected=enter | worldHash=d877d776ebad1629daa999bf8ec5377b8396b11252b45cf8ea74c4e42463f5f2 world_pid=25576 A_pid=6112 | actor_line=[[2026-12-27T17:59:33.3997948Z] session actor=2e112233445566778899aabbccddeeff (peer 127.0.0.1:27000)] | entered=True stalled=False stage=in_world character=Azoth_Dev | time_to_world_s=40.7 | stalled_at=120 s | keylines=[<2026-12-27 17:59:14.008>: [Info] (AZCore): [streamingGDEManager] Initialize() || <2026-12-27 17:59:33.607>: [Info] (AZCore): [GameConnection] Update state WaitingForSpawnPoint to new state WaitingForPlayerSpawn || <2026-12-27 17:59:33.913>: [Info] (AZCore): [streamingGDEManager] Initialize() || <2026-12-27 17:59:33.923>: [Info] (AZCore): [AsyncMapUnload] Lumberyard Connection State: "WaitingForPlayerSpawn" || <2026-12-27 17:59:34.702>: [Info] (AZCore): [GDERenderManager] Init() || <2026-12-27 17:59:34.723>: [Info] (AZCore): [Game] LogEnvironmentString: Player Actor: 2E112233445566778899AABBCCDDEEFF || <2026-12-27 17:59:34.759>: [Info] (AZCore): [GameConnection] GameConnectionWrapper: player spawn succeeds, in game || <2026-12-27 17:59:34.759>: [Info] (AZCore): [GameConnection] Update state WaitingForPlayerSpawn to new state InGame || <2026-12-27 17:59:34.759>: [Info] (AZCore): [Game] JavelinGame::OnConnectionSucceed] | utc=17:59:42.082
- six-generated | worldd_hash=4bb5eed921c0504c41592ca649fc62cadff06da2889c23ad4d5ff35a86037184 world_pid=25436 EVERFALL_PEER_ACTORS='' | sessions=6 unique_actors=6 even_nonzero=True actor_by0=[26d38c51:b0=0x26:even=True:nonzero=True;4c0223df:b0=0x4c:even=True:nonzero=True;58e5cfc0:b0=0x58:even=True:nonzero=True;a473e342:b0=0xa4:even=True:nonzero=True;d2120ae6:b0=0xd2:even=True:nonzero=True;e01bc723:b0=0xe0:even=True:nonzero=True] | chars_registered=[11111111,0a3b7422,e2ce394d,04a344b8,c20356df,23061862] | efm_A=Azoth_Dev efm_B=Azoth_Dev_2 A_gl=[<2026-12-27 18:07:46.511>: [Info] (AZCore): [GameConnection] GameConnectionWrapper: player spawn suc] B_gl=[<2026-12-27 18:08:02.625>: [Info] (AZCore): [GameConnection] GameConnectionWrapper: player spawn suc] | sims_alive_at3s=4 sims=[1:e2ce394d:exit=0:time to enter: 0.498 s:remote actors: entered 5, left 0:err= | 2:04a344b8:exit=0:time to enter: 0.504 s:remote actors: entered 5, left 0:err= | 3:c20356df:exit=0:time to enter: 0.505 s:remote actors: entered 5, left 0:err= | 4:23061862:exit=0:time to enter: 0.502 s:remote actors: entered 5, left 0:err=] | final A=in_world/Azoth_Dev B=in_world/Azoth_Dev_2 pics=True/True | utc=18:08:21.960
NEXT: final state: clients/services closed, variables cleared, checks run
