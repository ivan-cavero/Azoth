---
id: run-20261227-three-players
date: 2026-12-27
title: Three players, two real clients and one simulated player over real DTLS
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: bbe75d21e40c4b41d0ef721b99c78f3b4debe982d739809f5c82435d3ea7c339
folder: .azoth/logs/runs/run-20261227-three-players
findings: []
---

## Question

With A and B real clients in the world and a simulated player (everfall-sim-client) using a
variant third actor GUID, does the simulated player enter, stand, walk, leave cleanly, return
and go silent as A and B see it: visible, one copy, smooth, gone about 2 s after clean leave
and about 10 s after silence; do A and B stay healthy; and how does its traffic compare with a
real client's (input rate, ACK rhythm, bytes per second, time to enter)?

## Setup

- Worktree at origin/main ef7fbf07baacecdc827f89ff8caa5d875390aa8b (includes
  bf203702 simulated player; the local musket commit e0d8c631 is not in origin/main) at
  `<TEMP>\opencode\everfall-three-players-bf203702`, own target. Built worldd
  bbe75d21e40c4b41d0ef721b99c78f3b4debe982d739809f5c82435d3ea7c339 and everfall-sim-client
d283cb45bc31767d573bbd0a8d283b2890c4e267813b680d41303c3580dda296.
- EVERFALL_PEER_ACTORS = 00112233445566778899aabbccddeeff,0a1b2c3d4e5f60718293a4b5c6d7e8f9,
  00112233445576778899aabbccddeeff (V1, a round-3 actor variant, not 1b2c...). Trust anchor:
  worldd writes its public certificate PEM to EVERFALL_PUBLIC_CERT_FILE; sim gets that path via
  --cert (never a private key).
- Client private-patched 97f17df3...; EAC absent; all times UTC. Gateway/worldd/caddy started
  with the env vars in the shell running efm services start.

## Result

### Simulated player sequence (variant actor 00112233445576778899aabbccddeeff)

- Third actor V1 entered in every sim run: world session actor=00112233445576778899aabbccddeeff
  (peer 127.0.0.1:56286 / 53548 / 63273 / 52494), never 1b2c.
- Stand session (sim-stand1, --path stand --seconds 2 --leave clean): remote-actor enter
  to A and B at 04:25:54.354 (and earlier 04:18:06.711); picture sim-stand1-enter.png shows the
  extra player at the spawn point among A/B (same name Azoth_Dev, overlapping). Clean leave
  close_notify 04:25:56.343, remote-actor leave 04:25:56.354, gone from B by +2 s. World reported
  one actor; no duplicate enter.
- Walk session (sim-walk1, --path walk --seconds 3 --leave clean): enter 04:37:51.598;
  enter sheet sim-walk1-enter.png; server logged 80 remote-actor move lines to A/B, y
  increasing about 0.4-0.5 u per 50 ms (+Y, 5.11 u/s), smooth and monotonic; walk mid picture
  B sim-walk1-mid-B.png; clean leave close_notify 04:37:54.595, leave 04:37:54.598; B at +2 s
  shows spawn without the sim (one copy before, none after) in sim-walk1-after2-B.png. A
  crashed (below).
- Return + silence (sim-silence1, --path walk --seconds 2 --leave silence): returned
  and entered 04:45:35.480 (sim-silence1-enter-A.png / -B.png); walked mid pictures at
  +0.9 s and +1.7 s (sim-silence1-mid1-A/B.png, mid2-A/B.png; position moves logged); stopped
  sending after run_for; world Closed: silent for 10 s (peer 127.0.0.1:52494) at
  04:45:47.479 and remote-actor leave at 04:45:47.481 (10.0 s after last datagram); B at
  +2.08 s after leave (sim-silence1-after2-B.png) shows no sim; A after-fast picture at
  +0.24 s exists; A crashed before +2 s.
- A and B health: B stayed healthy all through (in_world, no warnings/FATAL). A crashed four
  times, every time after the simulated player left, with local Game.log warning 0.09-0.78 s
  before. This origin/main build has no musket commit, so the musket commit is not required
  for the crash:
  1. 04:18:20.134 (stand1 aborted, silent leave 04:18:17.190): A PID 21312 c0000005 offset
     0x1439c7a, 2.94 s after leave (crash-stand1-*, dump 154628931).
  2. 04:25:57.236 (stand1 clean leave 04:25:56.354): A PID 20496 c0000005 offset 0x7e9578,
     0.88 s after leave (crash-stand1b-*, dump 155028944).
  3. 04:37:54.666 (walk1 clean leave 04:37:54.598): A PID 11120 c0000005 offset 0x69df5b0,
     0.068 s after leave (crash-walk1-*, dump 154714950).
  4. 04:45:50.585 (silence1 leave 04:45:47.481): A PID 13396 c0000005 offset 0x1439c7a,
     3.10 s after leave (crash-silence1-*, dump 154517021).
  All four dumps, Game.logs, WER folders and world slices kept before restarting A; no B crash.

### Traffic comparison (same server log parser; real A peer 27000 5 s idle window 04:45:40-45; sim 52494 2 s active 04:45:35.5-37.5)

| Measure | Real client A | Simulated player | Sim report |
| --- | --- | --- | --- |
| inbound datagrams | 126 / 5 s = 25.2/s | 80 / 2 s = 40/s | 84-125 sent over run |
| inbound bytes | 34,946 / 5 s = 6,990 B/s | 15,178 / 2 s = 7,589 B/s | 13,684-23,688 B sent |
| outbound datagrams | 350 / 5 s = 70/s | 154 / 2 s = 77/s | 176-224 received |
| outbound bytes | 240,180 / 5 s = 48,036 B/s | 124,505 / 2 s = 62,252 B/s | 138,612-182,189 B recv |
| 0x635 input log lines | 200 / 5 s = 40/s* | 50 / 2 s = 25/s* | 50 ms period, 20 Hz source |
| ACK sys 0x06 lines | 125 / 5 s = 25/s | 40 / 2 s = 20/s | 38-59 ACKs per run |
| time to enter | 37.4-43.6 s after launch (efm) | 0.481-0.493 s | 0.481-0.493 s |

*Log line counts include server echo/duplicates; sim source period is 50 ms (20 Hz), same as
the measured real input rate. Sim totals per run: stand 84 sent/13684 B, 38 ACKs, enter 0.488 s;
walk 125/23688 B, 59 ACKs, enter 0.481 s; silence 95/16677 B, 50 ACKs, enter 0.493 s; resends
seen 0. Simulator trusted the server's public PEM written by worldd from
EVERFALL_PUBLIC_CERT_FILE (977 bytes; no private key copied/printed).

## Not tested

- A surviving a simulated leave (A crashed 4/4; cause not analysed; offsets include 0x1439c7a
  twice, 0x7e9578, 0x69df5b0; dumps preserved). Same-name/spawn overlap limited still-picture
  separation of sim from A; one copy rests on pictures plus one remote actor GUID in logs.
- Stock client; >3 players; gateway traffic of sim (sim connects directly to 9000).
