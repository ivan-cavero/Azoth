---
id: finding-2026-12-24-jump-and-dodge-measured
date: 2026-12-24
title: Jump and dodge have fixed bits, sequences, lengths and paths, and stamina limits the dodge
status: current
replaced_by:
evidence: [live, static-data, inference]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x635]
functions: []
cards: [msg.action-list-receive-input-from-client]
runs: [run-20261224-jump-dodge]
source: run-20261224-jump-dodge
---

## Bits

Jump is bit 184 and dodge bit 322, both for one step. The body changes its animation in the next step.

## States and sequences of the `player` script

| Motion | State | Sheathed | First weapon | Second weapon |
| --- | --- | --- | --- | --- |
| Dodge ahead, back, left, right | 6 | 4840, 4876, 4037, 1549 | 1789, 4886, 1309, not seen | 2654, 1396, 3262, 4895 |
| Jump standing | 13 | 685 | 1586 | 1842 |
| Jump ahead, back, left, right | 13 | 1207, 1040, 862, 963 | 1560, 813, 829, 2715 | 3674, 776, 792, 793 |
| Land moving: ahead, back, left, right | 11 | 788, 4359, 4348, 4338 | 2487, not seen | left 4389 |
| Land to stand | 11 | not seen | 4541 | 1769 |
| Idle without stamina | 30 | 1296 | not seen | 4075 |

## Paths

- Dodge: 500 ms. 0.36 u per 50 ms ahead and back, 0.31 u to the side, the first step two thirds of it.
  Without a direction key it goes back. One asked for during another starts 450 ms after it.
- Jump on the move: 900 ms in the air, 0.98 u high, 0.27 u per step (0.21 u backwards), then 150 ms of
  landing with the key held or 850 ms without.
- Jump from standing: 1750 ms, 1.17 u high, nothing in the first 250 ms.
- The camera follows a jump about 15 % per step, so it cannot tell the height of the player in the air.

## Stamina

- Game data: a dodge costs 45, needs more than 0, and stamina comes back 1 s after it.
- Measured: the fourth dodge in a row fails, and the client **sends the same bits** as for a real one.
  The player looks out of breath until 2.2 s after the third began.
- Inferred: 100 in all. What comes back per second is not known: 17.5 or more explains every dodge.

## What the server does

`animation.rs` plays these, `body.rs` runs the height of the jump by itself until the player meets the
ground, and `stamina.rs` counts along to know which dodges fail.
