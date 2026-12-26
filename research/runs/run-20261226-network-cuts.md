---
id: run-20261226-network-cuts
date: 2026-12-26
title: Real UDP cuts of one client for about 5 s, about 10 s and a full 30 s
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: e9ed8cf26b33cdd74160c7cbbfdfa32ab14d98be3ac432f5ca3c64c10703c2a6
folder: .azoth/logs/runs/run-20261226-network-cuts
findings: []
---

## Question

With a client process alive, what do the client, server and other player show when only that
client's packets are cut in both directions for <10 s and for >10 s?

## Setup

- Private-patched 1.460 SHA-256 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c;
  worldd SHA-256 e9ed8cf26b33cdd74160c7cbbfdfa32ab14d98be3ac432f5ca3c64c10703c2a6; EAC absent.
- Temporary Bun UDP relay 127.0.0.1:9100 -> 127.0.0.1:9000 (`.azoth/tmp/live-reentry-relay.ts`,
  removed at end; logs relay-part1.log and relay-part2.log). Control JSON drops B's downstream
  port or all ports except A's. The server logs every datagram; relay logs cut start/end and
  drop counts. A walked during cuts and stayed in world.
- Short and about-10 s cut: clean two-actor run, A PID 3052 (downstream 27000, world peer
  55322/54520) and B PID 26024 (world peer 55778, downstream 27002). Real 30 s cut: fresh
  clean two-actor run 19:15 after relay restart, A PID 7584 (downstream 27000 -> upstream 54520,
  actor 0011), B PID 11452 (downstream 27001 -> upstream 57287, actor 0a1b).
- Gateway on 8081 via temp Caddyfile because user's GRW.exe held 8080; Caddy 443.

## Result

1. **5 s cut, B down and up, 19:05:54.643Z to 19:05:59.666Z** (relay control port 27002):
   relay `dropsDown=101 dropsUp=939`. World B datagrams 19:05:54.598Z -> 19:05:59.698Z
   (5.10 s gap). No `Closed`, no leave to A, no warning in B's Game.log. B stayed `in_world`,
   resumed without reconnecting; server got 0x635 from B at 19:06:08.895Z; A saw B's
   `remote-actor move actor=0a1b...` at 19:06:01.848Z. A alive.
2. **About 10 s without traffic, then automatic reconnect** (cut port 27002 planned 30 s,
   19:08:52.110Z-19:09:23.201Z, relay dropsDown=201 dropsUp=2899): B's last datagram 19:08:52.072Z;
   B Game.log `19:09:02.070Z GameConnectionWrapper: disconnected from REP`, [WARNING] ClientSDK
   `Unexpected client disconnect! {"transportError":4}`, `CGame::ActorContainerDisconnect`,
   `shouldRetryConnect=true`, `19:09:02.327Z CGame::ActorContainerConnect`; server
   `19:09:02.079Z Closed: silent for 10 s (peer 127.0.0.1:55778)`, `remote-actor leave actor=0a1b...
   (peer 127.0.0.1:55322)`. B reconnected from a NEW downstream port 27003 -> upstream 55189
   at 19:09:04.168Z, so the planned cut did not cover the new socket: world
   `19:09:04.174Z Connected (peer 127.0.0.1:55189)`, `session actor=0a1b...`, and A saw
   `19:09:13.559Z remote-actor rejoin + enter`. B resumed in the same process, never at menu.
3. **Real 30 s cut, all B traffic dropped (all downstream ports except A's 27000), 19:18:25.352Z
   to 19:18:56.933Z (31.6 s)**: relay `dropsDown=206 dropsUp=2858`; B opened new downstream
   27002 -> upstream 49287 at 19:18:37.424Z but it was dropped too; world had NO `Connected`
   for B during the cut. Server: `19:18:35.329Z Closed: silent for 10 s (peer 127.0.0.1:57287)`,
   `19:18:35.330Z remote-actor leave actor=0a1b... (peer 127.0.0.1:54520)`.
   B Game.log: `19:18:35.334Z disconnected from REP` / transportError 4; one automatic retry
   `19:18:35.624Z CGame::ActorContainerConnect`; start REP 19:18:37.385Z; then
   `19:18:52.921Z State(WaitingForREPConnection) is timeout ... connection_rep_registration_timeout`,
   `CGame::ActorContainerDisconnect`, `shouldRetryConnect=false`, popup in-game error 55.
   Screenshots: 05 (8 s, still in world), 06 (21 s, world behind "ERROR DE CONEXIÓN ...
   Reconectando... (4)" popup), 07 (3 s after restore), 08 (11 s after restore: "No se puede
   conectar con el servidor" popup). After restore B did not recover by itself; status stayed
   `disconnected`. Click OK (19:21:11.392Z) -> `19:21:11.647Z CGame exiting to main menu`,
   title, space -> character select, click JUGAR 19:25:43.932Z -> same PID 11452 re-entered:
   world `19:25:46.066Z session actor=0a1b...` (peer 51042), B Game.log `19:25:46.410Z LevelInfoChanged ... changing`,
   `19:25:46.590Z Calling clientContext->Initialize`, `19:25:48.109Z GDERenderManager Init()`,
   `19:25:51.248Z player spawn succeeds, in game`; A saw `19:26:08.438Z remote-actor rejoin + enter`.
   A was alive in world throughout; A walked at 19:18:38.661Z during the cut.
   Note: `efm status B` stuck on stage `disconnected` while B was visibly at title/character
   select, so `efm enter B` refused; the Play click above was done with `efm click B 1098 598`.

## Not tested

- Cuts longer than 30 s and cuts on A.
- A cut applied before the client's own 10 s transport timeout so no retry happens.
- Whether the position is kept after returning (it is not: B reappears at spawn
  9343.642, 2786.733; pending-reentry-position-not-kept.md).
