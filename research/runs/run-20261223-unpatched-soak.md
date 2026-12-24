---
id: run-20261223-unpatched-soak
date: 2026-12-23
title: Does the client stay in the world for 26 minutes without any memory patch?
result: refuted
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server:
folder: .azoth/logs/runs/run-20261223-unpatched-soak
findings: []
---

## Question

Are the old memory patches for the in-game watchdog (about 58 s) and for the exit to the main
menu (20 minutes) still needed with the Rust server?

## Setup

One client started by `efm`, standing still. `everfall-worldd` (debug build, its hash was not
written down), `everfall-gateway` and Caddy. The only change to the client was the DTLS patch
on disk; nothing was changed in memory.

## Result

| Time (UTC) | Event in `Game.log` |
| --- | --- |
| 22:43:36.371 | `InGame` |
| 23:03:36.379 | `CGame::ActorContainerDisconnect`, then `Disconnected from REP` |
| 23:03:37.485 | `CGame exiting to main menu` |

- The 58 s watchdog did not fire.
- The client left by itself 20 min 0.008 s after `InGame` and ended at the character menu.

The world server's log shows that chunks of one message left 15.4 ms apart (median of 23,387
gaps), not the 4 ms the code asks for. Windows rounds a socket timeout up to its timer. On
build 1.400 a gap of 20 ms led to this same exit and a gap of 4 ms did not
(`research/atlas/client-functions.json`, October 2026). That makes the gap a suspect, not a
proven cause.

## Not tested

- The same session with a real 4 ms gap.
- A client that moves or acts during the 20 minutes.
