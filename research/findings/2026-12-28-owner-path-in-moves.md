---
id: finding-2026-12-28-owner-path-in-moves
date: 2026-12-28
title: How far runs, dodges and melee attacks take the owner per step, and how the server keeps others' view on that path
status: current
replaced_by:
evidence: [live, static-data, inference]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x635, 0x8]
functions: []
cards: [field.input.velocity, msg.action-list-receive-input-from-client, codec.alc-replicated-state]
runs: [run-20261228-weapon-observer-live, run-20261228-weapon-observer-live2, run-20261228-movement-live]
source: offline replay of 253 recorded scenes on 2026-12-28 (2 clients, 2 runs) and the movement run, plus offline tests; no client or server ran for these changes
---

## Question

The input tells the camera's place, not the player's. How can the server keep the player where their own client has them during
runs, dodges and melee attacks, also when a wall or an aim moves the camera?

## Answer

Move the player along the path their client takes for the motion, and take the camera's distance from that. The camera still
tells what a path cannot: that something is in the way, and where a run goes aside. **No live client has shown the result.**

## What each part comes from

| Part | Source |
| --- | --- |
| What is left of a run when an attack begins | client field, `field.input.velocity` |
| When walking may end an attack of great axe and spear | game data, `CanTransition` of each clip |
| Dodge paths, attack paths, run-up, chain times, dodge waits | measured, the owner's own feet every 50 ms |

The game's data did not give the dodge paths: the distance in the clip times the factor of its action list (fast 1.15, normal
1.28 or 1.1) is not what the owner moves. Measured ones are used instead. Whole curves of the clips were not read.

### Dodges, metres in the first step and in each other one

| Load | Back | Ahead | Left | Right |
| --- | --- | --- | --- | --- |
| fast | 0.276, 0.415 | 0.298, 0.442 | 0.273, 0.416 | 0.265, 0.398 |
| normal | 0.24, 0.36 | 0.24, 0.36 | same, not measured | same, not measured |
| slow | the camera tells it | | | |

### Attacks

Greatsword, great axe and spear, light and charged: `server/crates/everfall-world/src/body/lunge.rs` has the path of each per step.
Two to seven plays of one attack agree within 17 mm. A run adds what is left of it, 5.05 m/s falling to 0.55. All 27 frames
with a velocity fit "path of the clip plus velocity times 0.05 s" within 2 mm.

**Every other weapon still follows the camera** (hatchet, sword, rapier, hammer, flail, gauntlets in melee, and so on).
The hatchet is up to 0.21 m off for a few steps.

## Limits on what a client can claim

- The velocity counts only during a measured attack, only the way the player faces, and never more than their run less 0.02 m
  per step. A forged 60,000 m/s, ahead or back, adds nothing beyond that.
- A camera that runs ahead takes a swing at most to the end of its measured path.
- Speed and teleport checks were not changed. A forged run (30 m/s) and a forged leap (60 m) are still refused.

## Obstacles

The server has no walls. It sees one only because the camera stops, so:

- A dodge whose camera stops ends there, and an attack that hits something stops within a step.
- A run into something is shown up to four steps too far, 0.28 m each and 1.12 m in all at full speed, and then comes back in one.
- **A dodge straight back with the camera held by a wall is not checked**: nothing in the input tells whether the player hits it.

## Replay, before and after

Before is `0c50ddde`. Each scene from the right place, then in brackets one scene after another as in the game. "Off" is over
0.5 m from the owner while the owner stands. Height is the worst while the owner stands.

| Recording | Off before | Off now | Worst now | Height now | Jumps back before, now |
| --- | ---: | ---: | ---: | ---: | ---: |
| run 1, client A | 1.6 % (6.0) | 0.4 % (0.4) | 0.65 m | 0.11 m | 1, 0 |
| run 1, client B | 2.0 % | 0.0 % (0.0) | 0.33 m | 0.12 m | 0, 0 |
| run 2, client A | 25.6 % (56.6) | 0.0 % (0.0) | 0.46 m | 0.12 m | 1 chained, 0 |
| run 2, client B | 15.1 % (57.2) | 0.2 % (0.2) | 0.54 m | 0.11 m | 0, 0 |

Client B was held back from the choice of thresholds. **That does not hold for its melee scenes**: the attack paths and the chain times
of greatsword and spear, and the wait of a dodge in an aimed shot of bow and blunderbuss, were measured there, so they are no independent check. **The paths of the spear
and the great axe have none at all**: every play of them that was recorded went into the tables.

In the 32 recorded swings the server ends within 0.05 m of the owner in 27 and within 0.16 m in 31. The other is a spear swing cut short,
0.35 m, gone in the next one.

### Every case that is left over 0.5 m at rest

| Scene | Steps | Off | Why |
| --- | --- | ---: | --- |
| `session-2/A-2-ice-edges-dodge` | 502-532, 570-687 | 0.60, 0.63 | a wall held the camera at 0.2 m, and to one side |
| `session-3/A-1-ice-edges-dodge` | 505-535, 573-688 | 0.63, 0.65 | the same |
| `live2/blunderbuss-dodge` | 781-791 | 0.54 | camera held at 0.8 m |

In an older recording of a player who crouches and lies down (`set-low`) the place is now 0.20 to 0.31 m off for most of the scene.

One step of a great axe swing is 0.18 m longer than any of the owner's: it catches up with a camera that came late.

### Sequences that differ from the owner's, second run

| Scene | Now | Played |
| --- | ---: | ---: |
| musket dodges | 23 | 144 |
| fire casts | 9 | 44 |
| bow play | 7 | 47 |
| void casts | 4 | 44 |
| great axe | 3 | 30 |
| blunderbuss dodges | 2 | 127 |
| spear | 1 | 32 |
| bow cuts and dodges, musket play and cuts, blunderbuss play and cuts, greatsword | 0 | 359 |

First run: 226 of 7,295, was 237.

## Server consequence

`body.rs` with `body/pace.rs` and `body/lunge.rs`. In CI `body/replay.rs` plays `research/fixtures/weapons/owner-moves.txt`. All scenes:
`cargo test -p everfall-world every_recorded_step -- --ignored` with `EVERFALL_REPLAY_BODIES`, `EVERFALL_REPLAY_GROUND` and
`EVERFALL_REPLAY_OUT`; the scenes are in `.azoth/logs/runs/run-20261228-weapon-observer-live2/replay2/`.

## Changes from the movement run (offline only)

Three faults recorded in [the movement run](../runs/run-20261228-movement-live.md) were fixed in the server:
all tests pass offline, and **none of these changes has been seen live** yet.

- **A roll during a great axe or spear swing** now leaves the swing at the owner's time (`animation/stance.rs`,
  `strike_leaves`): the great axe takes a dodge from 150 ms into the swing (was none), and the spear waits 500 ms
  (was 850). The recording replays in `body/replay.rs` force it: scenes `live3/greataxe-lunge@560` and
  `live3/spear-lunge@620` fail when either timing is put back. The same table now has the greatsword's 250 ms
  early dodge, its second swing, and the other light melee weapon at the owner's measured times.
- **A dodge with no direction key** goes back from where the body faces, not the camera, and keeps the body facing
  (`animation.rs`, `animation/motion.rs` `Way::rolls`, `body.rs`, `body/pace.rs`). Scene
  `live3/fire-wall-no-wall@25` fails when either the facing rule or the body-relative distance is put back.
- **Putting the weapon away late in a greatsword or great axe attack** now counts: a sheathe pressed during an
  attack is remembered for 500 ms, and a charged attack gives way from 2,100 ms when leaving the weapon
  (`animation.rs`, `PUT_AWAY_KEY_MS`, `HEAVY_LEAVE_MS`). `a_weapon_is_put_away_once_an_attack_lets_go_of_it`
  fails when the key is not kept or the charged attack does not yield.

Fixtures grew for these rules: `owner-moves.txt` now carries the owner's body facing in its last column and adds
the three movement scenes above; `owner-actions.txt` adds the greatsword, great axe and `session-6-misdressed`
scenes; `sequences.tsv` adds great axe `strike_1`, `heavy_0` and `sheathe`.

## Not measured

- Anything of this in the game.
- The bytes of a velocity that is not zero: the values are from the client's memory, the layout from its code.
- Dodges with a slow load per step, and sideways with a normal one.
- A dodge back into a wall. Attacks of the other melee weapons.
- An older recording at 5 pictures per second is worse at its worst (1.33 m, was 1.01) and better in 95 % of the steps (0.55 m, was 0.67).