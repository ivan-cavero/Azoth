---
id: finding-2026-12-24-inventory-turns-the-player
date: 2026-12-24
title: Opening the inventory turns the player 180 degrees, and that is the game's own animation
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

## Measured

Bit 371 opens and closes it. Upper-body state 34 of the `player` script:

| When | Sequence | Turn of the body |
| --- | --- | --- |
| Open, standing | 2773 for 1.5 s, then 648 | faces the camera's heading at once, then +180 degrees from 150 to 750 ms |
| Close, standing | 2954 for 0.75 s | -180 degrees from 15 to 315 ms |
| Open, moving | 1151, then 614 | none |
| Stop with it open | 2773 again, when the stop animation ends | +180 degrees again |
| Walk off with it open | 614 | the body turns to where it goes |
| Close, moving | 3698 for 50 ms | none |

- Both turns follow a smoothstep curve, within 1 degree in every step.
- Closing always takes 180 degrees off. Closed halfway through the opening, the player ends up
  facing another way and stays so.
- Opening puts the weapon away.
- 1151 lasted 800 ms once, when the player stopped, and at least 1500 ms once.

`playeractions_inventory.actionlist` has a `CameraRelativeFacing` and an `AnimationDrivenMotion`
with `RotationMultiplier="1.0"` for it.

## Inferred

It shows the player from the front beside the inventory window, so it is not a fault of this server.
Others on the official server most likely saw the turn too, because the action list runs there. No
capture of it was looked for.

## What the server does

`server/crates/everfall-world/src/animation.rs` turns the body for others in the same way.
