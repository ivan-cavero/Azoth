---
id: run-20261224-afk-activity
date: 2026-12-24
title: Does a client that walks for a second every 5 minutes stay past the 20-minute exit?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: a6d760c5ffdcaec63512aeb9764d432fe24819071829fc6f9455717c2dcfab55
folder: .azoth/logs/runs/run-20261224-afk-activity
findings: [finding-2026-12-24-afk-idle-disconnect]
---

## Question

Two idle clients left the world 20 minutes after `InGame`. The client's code has an idle
limit of 1200 s. Does a little movement avoid the exit?

## Setup

The same server binary as `run-20261224-chunk-gap-soak`, one client started by `efm`, no
memory patch. The change: `efm key A 0x11 1000` (W for one second) about every 300 s. A
second, small difference: `EVERFALL_INPUT_VERBOSE` was `1` instead of `0`.

## Result

| Run | Player | Outcome |
| --- | --- | --- |
| `run-20261223-unpatched-soak` | Still | Left at 20 min 0.008 s |
| `run-20261224-chunk-gap-soak` | Still | Left at 20 min 0.069 s |
| This run | Walked at 302, 603, 903 and 1204 s | Still in the world after 25 min, closed by hand |

Each walk moved the character about 5.6 u. `Game.log` has `InGame` at 03:52:26.676 UTC, goes
on until 04:17:34 and has no `ActorContainerDisconnect` and no exit to the main menu.

## Not tested

- Which input resets the timer: only the W key was tried.
- An active session longer than 25 minutes.
- The warning that the code shows from 900 s of idle time.
- Whether the server can raise or reset the limit.
