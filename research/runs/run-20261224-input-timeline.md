---
id: run-20261224-input-timeline
date: 2026-12-24
title: Does each client show the other player's place, height and animation as the owner has them?
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 4f899b37c33db9d5226f415c74b2e2d24cf36c98afdc5475e34d65ea5e15a918
folder: .azoth/logs/runs/run-20261224-input-timeline
findings: [finding-2026-12-24-input-frames-carry-the-actions, finding-2026-12-24-others-play-a-player-late, finding-2026-12-24-ground-heights-in-the-game-files]
---

## Question

What does the owner's client send while it plays, and does the other client then show the same
place, height and animation?

## Setup

- Two private clients on one PC, 1280x720, all graphics Low, 20 fps cap. Easy Anti-Cheat not
  running. Keys and mouse from `efm`.
- Probe `everfall-probe input-timeline` on both clients at once. Per input frame it notes the
  actions, the camera, the body's real place, four animation layers, and the place of the other
  bodies in sight. Both clients share the PC clock.
- `t1` to `t8`: one client alone, to learn the action bits and the animation tables. A part is
  the fixture `research/fixtures/input/owner-steps.txt`.
- `before`, `after1` to `after5`: the same 55 s script on A (tiny steps, camera turns, run,
  circles, three attacks, heavy attack, wheel, block, crouch, inventory, sideways runs) with B
  watching. `both`: the two play at once.

## Result

Error between where A is and where B shows A, at the best single delay:

| Recording | Server change | Place p95 / max | Height p95 / max | Same full-body animation |
| --- | --- | --- | --- | --- |
| before | the old server | 0.99 / 1.16 u | 0.93 / 1.06 u | 59 % |
| after1 | actions and feet rule | wrong start, 2 u off | - | 97 % |
| after2 | entry camera distance kept | 0.35 / 1.20 u | 0.29 / 0.39 u | 97 % |
| after3 | 20 states per second also at rest | 0.05 / 0.23 u | 0.28 / 0.37 u | 98 % |
| after4 | ground heights, one row wrong | 0.07 / 0.25 u | 0.22 / 0.47 u | 99 % |
| after5 | ground heights | 0.09 / 0.24 u | 0.09 / 0.45 u | 99 % |

- `after1` failed: the client entered with its camera at 2.2 u, not at a whole wheel step, and
  the server took 2.0. The error stayed for the whole recording.
- `after4` failed on slopes: the row of the height file was off by one.
- With a delay fitted per 1.5 s, the place is within 1 to 3 cm on average. That delay moved
  between 200 and 420 ms before `after3`, and between 160 and 210 ms in `after5`.
- What is left in height, 0.45 u for under half a second, is a run up a step 0.86 u high.
- `both`: A seen by B, place p95 0.20 u and 97 % of the animation. B seen by A, place p95 0.01 u
  and 93 %.
- Pictures from B show A running, attacking, blocking and crouched, each on the ground.
- The world tick took at most 1.4 ms.
- The inventory turns the owner's own body half around on its own screen. Others do not see that.

## Not tested

- Jump and dodge: their keys moved nothing on this server.
- Weapons other than the two of the spawn, more than two players, the stock client.
- Buildings, bridges, cellars and water. Only the start town's gate and slope were walked.
- The cost of 20 states per second for each pair of players with many players.
