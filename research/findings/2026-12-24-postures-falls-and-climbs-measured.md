---
id: finding-2026-12-24-postures-falls-and-climbs-measured
date: 2026-12-24
title: How a player walks, lies down, falls and climbs, and which keys and animations it takes
status: current
replaced_by:
evidence: [live, static-data, inference]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x635]
functions: []
cards: [msg.action-list-receive-input-from-client]
runs: [run-20261224-movement-set]
source: run-20261224-movement-set
---

Read from the owner's own client, one row per 50 ms input step. Sequences are written as sheathed, first
weapon, second weapon.

## Keys

| Bit | Key | Meaning |
| --- | --- | --- |
| 313 | left Ctrl | walk, set while it is held |
| 182 | Z | lie down or get up, set in the step of the press |
| 56 | C | crouch or get up, set in the step of the press |

There is no sprint of its own. The run is state 25, which the script calls Sprint. Space held with W jumps
once and the player runs on as before.

## Speeds, in u per 50 ms step

| | Ahead and aside | Back |
| --- | --- | --- |
| Run | 0.27 | 0.20 |
| Walk key | 0.10 | 0.10 |
| Crouched | 0.07 | 0.06 |
| Lying | 0.063 | 0.027 |

The older recordings show 0.08 backwards. That player carried too much. Such a player also comes to a halt
as after a walk.

## Postures (state 30, moves in 25 and 26)

| | Crouched | Lying |
| --- | --- | --- |
| Down from standing | 1224, 3927, 3009 (550 ms) | 3518 (550 ms) |
| Up to standing | not seen, 3925, 2914 (550 ms) | 3871 (550 ms) |
| Rest | 3997, 1398, 4073 | 3835 |
| Ahead and aside | 1845, 1581, 2255 | 1814 |
| Back, or walk key | 1092, 1431, 1721 | 2304 back |
| Stop | 3115, 1901, 3466 (350 ms) | 1355 (350 ms) |
| From crouched to lying, and back | 3024 (900 ms) | 3896 (900 ms) |

- **Keys while lying** (`post1` to `post3`, and the scripts `playeractions_sheathe` and
  `playeractions_postureinput`): a weapon key gets the player up into a crouch with that weapon, also the one
  they held; a dodge ends in a crouch; C rises into a crouch; a jump or an attack ends standing; the guard does
  nothing. From a crouch, a dodge, a jump, an attack and the guard all end standing.
- **A weapon key is remembered** for `BackTicks="20"`. Pressed for the weapon already in the hand it does
  nothing, but a player who then lies down gets up again by themselves for it. The server takes 2.4 s; the
  length of a tick was not measured.
- By the script, Z is ignored while a weapon is being drawn, and Z and C while the posture changes.
- Lying down puts the weapon away. Getting up draws it again, 300 ms after the start to stand and 600 ms to
  crouch. In a crouch the draw is 3187 for the first weapon and 1610 for the second.
- The camera turns around a point 1.66 u above the feet standing, 0.98 crouched and 0.72 lying.
- A dodge, a jump and an attack leave both postures.

## Leaving one thing for another

- A dodge asked for during a light attack starts 850 ms into it with the first weapon and 450 ms with the
  second. Asked for later, it starts at once.
- With the guard up a dodge takes 450 ms instead of 500, and the guard comes back after it.
- A weapon key in a jump works on landing. In a dodge the new weapon is there at once, without the draw.
- On the run, draw and change play over the run, which goes on where it was.

## Diagonals

A dodge ahead or back plays the straight one, with the body turned 45 degrees to the way it goes (to the
left ahead and to the right back: +45 degrees; the others: -45). Jumps have their own sequences:

| | Jump | Landing on the run |
| --- | --- | --- |
| Ahead left | 935, 819, 789 | not seen, 4380, 2657 |
| Ahead right | 1134, 1809, 3251 | 4349, 4372, 4390 |
| Back left | 3427, 809, 775 | 4360, 2398, 2962 |
| Back right | not seen, 3130, 3601 | not seen, 1212, 1027 |

The keys held at the landing choose the landing, not the way of the jump. To the right with the first weapon
it is 910. Without a key it is the landing to stand.

## Falls (state 12, then 11)

- The game starts one 0.60 u above the ground (`playeractions_fall.actionlist`). From a run off a ledge the
  body goes 0.10, 0.12, 0.14, 0.18, 0.19, 0.22, 0.25, 0.27, 0.29, 0.32, 0.34 u down per step: 9.8 m/s².
- Sequences 2582 sheathed, 4585 ahead and 4586 back with the first weapon, 3868 back with the second.
  Landing on the run 2668 sheathed, 4422 ahead and 3789 back with the first, 4463 back with the second, all
  100 ms. Landing to stand 2375 sheathed for 850 ms.

## Climbs (state 10)

- A jump against something of the right height becomes a climb. Files: `Vault` 0.20 to 1.50 u, `Mantle` 1.0
  to 3.0 u, `StepUp` 0.15 to 1.25 u.
- Sequence 2901 for 1000 ms, sheathed and with both weapons, onto something about 3.0 u above the ground. The body
  rises 0.55 and 0.60 u in the first two steps, then 0.13 per step.
- The body faces the thing, not the camera. The camera moves the same way, so its path tells the heading
  within 0.03 rad from the fourth step on.

## What the server does

`animation.rs` and its modules follow the keys. `body/support.rs` tells a fall and a climb from how the
camera rises and sinks, because buildings have no height data here: a climb is a rise of more than 0.15 u in a
step without going ahead; a fall is a camera that sinks 0.125 u or more, faster each step, 0.6 u above the
ground. A fall is noticed about 200 ms late, and was 300 ms late backing off before the last correction. From then on the height follows gravity and not the camera.

A player who backs away diagonally while the camera stays still is held by something. Before, the server took
it for a wall behind the camera and moved the player on, up to 2.8 u.
