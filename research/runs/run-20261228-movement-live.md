---
id: run-20261228-movement-live
date: 2026-12-28
title: Others now see runs, aims and most rolls where the owner is, but three rules still leave a player metres away or armed
result: refuted
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: fdfdb84092aee86f3ac40b6483363070c4ba00f538bc4479d434f90d22ab5033
folder: .azoth/logs/runs/run-20261228-movement-live
findings: []
---

## Question

Does another client see a player within 0.5 m of their own place, at the latest a second after each move ends?

## Setup

- Server: release build of `local/weapons` `e3619e5d`; the final commit `9d3ad8a7` has the same `server/`.
- One pair of clients, no restart, 21.0 minutes from setup to stop. All 10 scenes, and `fire-wall` twice.
- A acts with fire staff, musket and great axe and draws 30 pictures a second; B with bow, blunderbuss, greatsword and spear and
  draws 20 (the clients' own overlay). Both were sampled every 50 ms.
- Changes to the kit: no walk back after `fire-wall` (it assumes the first view), and the great axe in slot 1 of A.
- **`fire-wall` never met a wall.** Behind the start of A is an open gate, not a wall. A was turned towards the gate leaf and missed it, then
  towards a stone hut and rolled elsewhere (point 2 says why). Both times A went down or up the ramp of the entrance instead.
- **Replay**: the same frames through `Body` offline. It ends within 0.02 m of the live run in 10 of 11 scenes, and 0.16 m off in the other.

## Result

### What the user saw

Message read at 17:54:30 UTC, after stop. *A rolled down the ramp at the entrance and B saw A below the ground. Walking down, A sinks a little.
Everything else looks very good and very fluid.*

**It is not the terrain. The server had A in another place, 3.7 m aside, where the ground has another height.**

- The ramp is terrain, and our data has it: under the owner's own feet it is 1 to 6 cm off, all the way from 87.5 to 82.7 m. So resolution,
  interpolation and offset are fine.
- The place went wrong at the first roll (point 2), at the top. The server took the ground of that place, and the camera then moved the height towards
  the owner's within half a second (`body.rs:562`, `take_height`). Rolls and walking use the same code. Nothing is flat or frozen in a roll.
- What B drew follows what the server sent, some 50 ms later. The client adds nothing.

| Stretch, B's picture of A | Height error | How long |
| --- | --- | --- |
| Roll down the ramp | -0.40 and -0.44 m, once each | about 0.6 s |
| Run down | -0.06 to -0.37 m | all the 1.5 s |
| Run up | -0.07 to +0.05 m | 1.5 s |
| Standing, right after the camera turns half round | +2.02, -1.44 and -0.85 m | 1.5, 1.5 and 1.2 s, until the next step |
| Onto and off a rock | -0.51, then +0.82 m | up to 1 s |

With the place right (replay with the fix of point 2) only this is left:

| | Server minus owner: middle, 5 to 95 % | Slope |
| --- | --- | ---: |
| Run down | +0.03, -0.13 to +0.10 m | 0.30 |
| Run up | -0.01, -0.04 to +0.03 m | 0.25 |
| Roll down | +0.01, -0.04 to +0.39 m (the top value is the rock) | 0.25 |
| Run and roll on flat ground | -0.03, -0.06 to +0.04 m | 0.02 |

- So the small sinking has two parts: most of it was the wrong place, and 3 to 8 cm is paving that lies on top of the terrain and that our data lacks.
- The rock is an object: the owner stands 1.35 m over the terrain there. The server follows such things only by the camera, up to 0.56 m late.
- Earlier recordings could not show this well: the ground there is nearly flat, so a place 3 m off changes the height by centimetres. The one exception
  was the blunderbuss, 0.80 m too low.
- `main` does the same with the same frames: 3.70 m aside, +2.03 and -1.43 m. It is not new.

### 1. Great axe and spear: a roll during a swing leaves the player 2.6 to 3.7 m away (new, blocks the merge)

- **Great axe**, dodge 150 ms into the swing: the owner rolled left at once. The server waited until 550 ms, had lost the direction and rolled back.
  3.70 m off for the last 30 s of the scene. `stance.rs:249` has no early dodge for this weapon (`None`).
- **Spear**, dodge 300 ms into the swing: the owner rolled back at 550 ms, the server at 850 (`stance.rs:250`), after more of the swing. 2.79 m
  off for the last 27 s.
- `main` ends these two scenes at 0.00 and 0.01 m. It rolls wrongly too, but then believes the camera again. The new code believes its path, so
  **one wrong move is never corrected** while the player goes on normally.
- Fix: `Some(150)` for the great axe and 550 for the spear. Each value comes from one press.

### 2. A dodge without a direction key goes the wrong way (old, what the user saw)

- The owner rolls away from where their **body** faces. The server turns the body to the camera first (`animation.rs:287`) and rolls it away from the
  camera (`pace.rs:54`). Whoever looks around while standing and presses dodge ends 3.7 m off. 2 of 2, and both next rolls went the
  right way only because the camera showed it.
- The other client also turns the body: 2.41 rad where the owner's was -2.40.
- Fix: with no direction key, keep the body's direction and go back from it. The server already knows it.

### 3. The put-away key at the end of a melee attack is lost (new, blocks the merge)

- Greatsword and great axe, 4 of 4 presses, 1,250 to 2,100 ms after the attack began: the owner puts the weapon away, the server ignores the key while it still counts
  an attack (`animation.rs:391`). Others see the weapon in the hand until the next key, 5 s and more. In the second `fire-wall` all 7 rolls of A
  were shown with the armed clip.
- The spear is right, 2 of 2, because its attack had ended.
- `main` takes the key at any time, which was wrong in the middle of a swing. This turned one fault into the opposite one.
- Fix: take the key from the moment walking may end the attack (`walk` in `stance.rs`), about 1,200 ms. The exact start is not measured.

### 4. Smaller

- **A roll ahead from standing ends 0.46 m short**, 4 of 4 with the bow in `bow-rolls` and `bow-armed`. The server loses one step at the start. Only
  seen with B, the client that draws less.
- **False speed violations**: 2, both when the kit turned the camera half round in one go (13.4 and 12.4 u/s, limit 12). The check reads the
  camera's place. The next step was accepted. Rolls, runs and the ramp gave none. Known:
  [movement check](../pending/movement-check-uses-camera.md).
- After short taps of the walk key the copy was up to 0.69 m off, 8 s, until the next roll. Seen once, before `bow-aim`.

### The trial of the fixes

Points 1 and 2 changed in a copy, same frames:

| Code | At rest over 0.5 m off | Worst at rest |
| --- | ---: | ---: |
| `main` `5c61d359` | 43 % | 3.70 m |
| Tested here | 20 % | 3.71 m |
| With points 1 and 2 fixed | 0 % | 0.46 m |

Two jumps back of 0.21 m stay in the replay with and without the fixes. Point 3 was not tried. The values of point 1 come from these same scenes, so this is
no independent check of them.

### Every scene, live

"Off" is over 0.5 m while the owner stands. Rolls: the same clip on both sides, of all the owner made.

| Scene | Off | Worst at rest | Moving, 95 % under | Height at rest | Jumps back | Rolls |
| --- | ---: | ---: | ---: | ---: | --- | ---: |
| bow run | 0 % | 0.02 m | 0.36 m | -0.08 m | 0 | - |
| bow rolls, away | 0 % | 0.46 | 0.90 | -0.07 | 1 (0.19 m) | 8 of 8 |
| bow rolls, drawn | 0 % | 0.46 | 0.72 | -0.05 | 0 | 8 of 8 |
| bow aim | 18 % | 0.69 | 0.63 | -0.03 | 0 | 10 of 10 |
| musket aim | 0 % | 0.02 | 0.21 | -0.09 | 0 | 6 of 6 |
| blunderbuss aim | 0 % | 0.09 | 0.29 | -0.03 | 0 | 10 of 10 |
| greatsword | 0 % | 0.38 | 0.29 | -0.07 | 0 | 6 of 6 |
| great axe | 65 % | 3.70 | 3.73 | 0.39 | 0 | 5 of 6, 1 extra |
| spear | 59 % | 2.79 | 2.68 | -0.11 | 1 (0.18 m) | 5 of 6, 1 extra |
| ramp, first | 60 % | 3.70 | 3.80 | 2.02 | 0 | 7 of 7 |
| ramp, second | 46 % | 3.72 | 3.88 | -1.44 | 0 | 0 of 7 (armed clip) |

"Moving" includes the delay of the copy, so it is never zero. The musket ignored the dodge in an aimed shot, and nobody saw a roll. A roll starts 50 to 196 ms
late on the other client.

### What the user reported before

| Report | Then | Now |
| --- | --- | --- |
| Blunderbuss roll not seen, player underground | 2 of 14 lost, 5.00 m off, 0.80 m low | **Fixed**: 10 of 10, 0.09 m, 0.03 m low |
| Great axe halfway, in the air, crouched | 1.96 m off, 0.79 m up, crouched | **Not fixed**: lunges are right and no crouch, but 3.70 m off after a roll in a swing |
| Spear in jerks | back up to 2.30 m | **Jerks gone**: one of 0.18 m. The place is wrong after a late roll in a swing |
| Rolls end early | 4 cut by 199 to 266 ms | **Fixed**: none. Lengths differ by 66 ms at most, one sample |

### Evidence

- `scenes/`: samples and pictures. `analysis/moves.txt`: the table above. `moves.mjs`, `height.mjs`, `dodges.mjs`, `facing.mjs` make them.
- For failing tests: `analysis/replay/in.txt`. Great axe `greataxe-lunge` from step 573, spear `spear-lunge` from 633, facing and ramp `fire-wall-no-wall` from 34
  (the first line's last number is where the body faces), put-away `greatsword-lunge` 791 and 997. The changed sources are beside it.
- `efm players` works out a place from the camera at a fixed distance. It is 1 m off for A and must not be used as the server's place.
- In scenes where B acts, the pictures have their titles swapped.

## Not tested

- A roll or a run into a wall: the question of `fire-wall` is still open.
- Walking (not running) down the ramp, stairs, and a slow client. The walk home of A was not recorded.
- The fixes in the game, and the put-away fix at all.
- Great axe, spear and greatsword dodges at other moments of the swing: two presses per weapon.
- Dodges with a normal or heavy load.

After the run both clients, the probes and the three services were gone, the original server was back
(`d877d776ebad1629daa999bf8ec5377b8396b11252b45cf8ea74c4e42463f5f2`) and Easy Anti-Cheat was not running.