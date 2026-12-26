---
id: run-20261226-idle-reentry
date: 2026-12-26
title: Idle expulsion and Play again in the same process, with the fresh 0x663 level_context_key
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: e9ed8cf26b33cdd74160c7cbbfdfa32ab14d98be3ac432f5ca3c64c10703c2a6
folder: .azoth/logs/runs/run-20261226-idle-reentry
findings: [finding-2026-12-25-level-context-key-per-connection]
---

## Question

After a client is expelled to the menu by its 20-minute idle timer, can the SAME process press
Play and enter, move, and be seen by another client when the server gives each connection a
fresh `0x663` `level_context_key`?

## Setup

- Client: private-patched 1.460, SHA-256 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c.
- Server: `server/target/debug/everfall-worldd.exe` SHA-256
  e9ed8cf26b33cdd74160c7cbbfdfa32ab14d98be3ac432f5ca3c64c10703c2a6, unchanged since
  02:38 (contains commit 7ea9a194; HEAD 1aecab9a). The uncommitted abilities work in
  `input_action.rs`, `everfall-world/src/lib.rs` and `abilities.rs` (edited 02:55) was not
  compiled into this binary. EAC absent. EFM_AGENT=live-reentry.
- Local UDP relay 127.0.0.1:9100 -> 127.0.0.1:9000, one upstream socket per client port.
  Gateway ran on 8081 under a temporary Caddyfile (`AZOTH_REP_ADDRESS=127.0.0.1:9100`)
  because the user's own GRW.exe held TCP 8080; Caddy on 443.
- Passing run (two default actors): EFM_PEER_ACTORS default list of two. A PID 3052 entered
  alone (InGame 18:41:00Z area) and stayed active (walked every 3 min); B PID 26024 entered
  at 18:41:35.661Z. B was left untouched for the real idle timer.
- Earlier 3-actor runs (`EVERFALL_PEER_ACTORS` with a third actor
  1b2c3d4e5f60718293a4b5c6d7e8f90a) showed A's own re-entry passing and B's re-entry failing
  when rotation gave B the third actor.
- Logs: Game.log files, relay-part1.log, world-clean-2actor-run.log, world-3actor-run.log
  excerpt, pictures 03/04 in the folder.

## Result

- **Pass with B's own actor and A in the world**: B's Game.log `19:01:35.640Z CGame::ActorContainerDisconnect`,
  `19:01:36.747Z CGame exiting to main menu`. World: `19:01:46.070Z Closed: silent for 10 s (peer 127.0.0.1:51128)`
  and `remote-actor leave actor=0a1b2c3d4e5f60718293a4b5c6d7e8f9 (peer 127.0.0.1:55322)` (A's peer).
  Play again same PID 26024 at 19:02:46.717Z. World assigned B's own actor:
  `19:02:48.869Z session actor=0a1b2c3d4e5f60718293a4b5c6d7e8f9 (peer 127.0.0.1:55778)`.
  B Game.log: `19:02:49.241Z LevelInfoChanged m_clientContextInstanceId 1 changing to levelInfo.m_clientContextInstanceId 1`,
  `19:02:49.377Z Calling clientContext->Initialize`, `19:02:51.676Z [GDERenderManager] Init()`,
  `19:02:54.685Z player spawn succeeds, in game` -> `Update state WaitingForPlayerSpawn to new state InGame`.
  A saw it: world `19:03:15.051Z remote-actor rejoin actor=0a1b...` then
  `19:03:15.051Z remote-actor enter actor=0a1b... name=Azoth_Dev_2 (peer 127.0.0.1:55322)`.
  Server got input: `19:03:24.763Z input: verbose ... type=0x635 ... (peer 127.0.0.1:55778)`.
  B walked after re-entry; A saw `19:04:18.018Z remote-actor move actor=0a1b... x=9346.142 y=2781.566 ... (peer 127.0.0.1:55322)`.
  Sheet `04-B-reentered-moved-A-sees.png`; A also walked and B saw A (19:04:20.449Z).
- **Also passed alone with its own actor**: A PID 16220 idle exit at `17:54:38.401Z ActorContainerDisconnect`
  / `17:54:39.513Z CGame exiting to main menu` (it was meant to stay active; a gap in A's
  walks let its own 20-minute timer run). Play again same PID at 18:06:10Z; world
  `18:06:12.732Z session actor=00112233445566778899aabbccddeeff`; Game.log
  `18:06:13.099Z LevelInfoChanged ... changing`, `18:06:13.256Z Calling clientContext->Initialize`,
  `18:06:15.560Z GDERenderManager Init()`, `18:06:20.967Z player spawn succeeds, in game`;
  world `18:06:20.974Z input: verbose ... type=0x635 ...`. No other client was in world then.
- **Failed twice with the third actor 1b2c3d4e...** (A in world, 3 actors configured):
  B PID 28908 at 17:39:33.599Z `LevelInfoChanged ... changing`, `Initialize`, spawn point found,
  then stuck and `17:41:34.384Z State(WaitingForPlayerSpawn) is timeout ... connection_player_timeout`
  (120 s); world assigned `session actor=1b2c3d4e5f60718293a4b5c6d7e8f90a`.
  B PID 5872 at 18:32:08.987/09.085Z `LevelInfoChanged ... changing` / `Calling clientContext->Initialize`,
  then `18:34:09.272Z State(WaitingForPlayerSpawn) is timeout ... connection_player_timeout`;
  world again `session actor=1b2c3d4e5f60718293a4b5c6d7e8f90a`. In both the client reached
  `ProcessPendingReliableMsgQueue processing 2 messages` and never logged `GDERenderManager Init()`.
  See pending-third-actor-entry-stuck.md.
- Setup bugs noted, not server faults: first process A PID 26052 crashed at 17:05:36Z
  (offset 0x5e7105f; see returns run); the 3-actor env was added only to test a third slot, and
  gave B a different actor than the one it had built its client cache on.

## Not tested

- A client already open across a server restart whose first session replays the captured key.
- A third actor's ladder cause (see pending-third-actor-entry-stuck.md).
- Stock client (private-patched only); position after re-entry is not kept
  (pending-reentry-position-not-kept.md).
