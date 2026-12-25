---
id: finding-2026-12-24-client-delay-follows-the-longest-gap
date: 2026-12-24
title: A client shows others as late as the longest recent gap between their states
status: current
replaced_by:
evidence: [live, decompile, inference]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c, 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x144872440, 0x144872840, 0x141026150]
cards: [codec.alc-replicated-state]
runs: [run-20261224-jump-dodge]
source: run-20261224-jump-dodge
---

## Read in the code (stock build)

Each remote player has its own delay, in milliseconds:

| Offset | What |
| --- | --- |
| +0x1d7c | delay it wants |
| +0x1d7e | delay it uses, which moves slowly towards the other |
| +0x1d92 | longest gap between two states in this window |
| +0x1d8c, +0x1d8e, +0x1d90 | states counted, those that came late, those that came early |

- `0x144872840` measures the gap for each new state. `0x144872440` raises the wanted delay to the longest
  gap when enough states are late, and lowers it to that gap when a window ends with enough early ones.
- Limits, window and shares come from the object of `0x141026150`. Its values were not read.

## Measured on client B at 20 frames per second

| Server | Wanted delay | Input of A to the send to B, p50 / p95 |
| --- | --- | --- |
| sends in the 20 ms tick | wanders from 50 to 140 ms | 12.1 / 27.8 ms |
| sends each step as it arrives | 101 to 103 ms, p10 to p90 | 0.6 / 18.2 ms |

- The gaps B measures are 50 or 100 ms, almost nothing between. The server sent every 50 ms.
- The delay seen from A's screen to B's did not change by more than the measurement can tell: 90 to 180 ms
  before, 100 to 190 ms after.

## Inferred, not tested

B sees gaps in whole frames: at 20 frames per second a state that just misses a frame counts as 100 ms. So
the frame cap of the test clients now sets most of the delay, and a client at 60 frames per second should
want about 50 to 70 ms.

## What the server does

`Sessions::share_step` in `server/crates/everfall-worldd/src/sessions/remote.rs` passes a step on when it
arrives. The world tick still decides who sees whom and who has to go.
