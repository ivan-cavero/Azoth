---
id: run-20261224-movement-set
date: 2026-12-24
title: Which keys, animations and paths does every movement take, and does the other client show them?
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: e0ef3070458f74d39c2fdbbf24f8a853e196c424dca7adb4a6eb84db4d3d3bd5
folder: .azoth/logs/runs/run-20261224-movement-set
findings: [finding-2026-12-24-postures-falls-and-climbs-measured, finding-2026-12-24-paperdoll-public-members]
---

## Question

What does the owner's client do to walk, crouch, lie down, dodge and jump diagonally, leave an attack, change
weapon on the move, fall and climb? With that on the server, does another client show the same?

## Setup

- Two private clients on one PC, 1280x720, all Low, 20 fps cap. Easy Anti-Cheat not running.
- Probe `everfall-probe input-timeline` on both clients. Keys from `efm`, one movement at a time.
- For the comparisons both players stand in the open street and see each other.

## Result

What the owner does, recorded to learn it:

| Recording | What |
| --- | --- |
| mv1 | walk, lie down, diagonal dodges and jumps, sheathed |
| mv2, mv5 | the same with the first weapon |
| mv3 | the same with the second weapon |
| mv4 | lost: the probe wrote no data. mv6 repeats it |
| mv6 | weapon keys on the run, in a jump and in a dodge; dodges out of attacks, guard and crouch |
| mv7 | space held and tapped on the run; what ends lying down |
| mv8 | search for something to climb: nothing found |
| mv9 | crouched and lying, all weapons |

What the other client shows. The error is the mover's own place against the place the watcher draws, after
taking out the delay (moving and turning are matched apart, so there are two delays).

| Recording | Moves, watches | Server | Same animation | Place p50 / p95 | Height p95 | Delay |
| --- | --- | --- | --- | --- | --- | --- |
| sync1 | A, B | `D9DB261B.` | 96.9 % | 0.03 / 0.15 u | not kept | 180 / 90 ms |
| sync2 | B, A | `D9DB261B.` | 95.6 % | 0.12 / 2.53 u | not kept | not kept |
| climb1 | A, B | `E3AFBAF3.` | 97.4 % | not kept | not kept | not kept |
| climb2 | A, B | `E3AFBAF3.` | 92.3 % | not kept / 0.51 u | 0.25 u | 190 / 50 ms |
| sync3 | A, B | `7E683558.` | 96.2 % | 0.03 / 0.14 u | 0.07 u | 180 / 100 ms |
| sync4 | B, A | `7E683558.` | 94.2 % | 0.01 / 0.39 u | 0.13 u | 170 / 120 ms |

- **sync2:** B backed away diagonally against a post and the server moved the body on. Fixed: sync4.
- **climb1:** the player did not climb. It holds landings and checks of the camera.
- **climb2:** the first try had no probe file. The second has real climbs and falls. A fall while backing off
  was noticed 300 ms late and the body went up to 0.9 u away, 0.49 u of it for good. Fixed in `7E683558.`,
  covered by a replay, not seen live.
- **sync3, sync4:** keys let go while landing show a standing landing instead of the end of a run. The place
  p95 of sync4 comes from diagonal dodges, jumps and changing weapon on the run (0.33 to 0.68 u).
- One bad dodge in sync1 was client A drawing nothing for a while.

### The weapon in the hands

Seen by the owner, then confirmed with pictures of the same moment: A held the greatsword, and B showed the
pose of the greatsword with both weapons on the body. The server sent the same captured equipment state all
the time. The comparisons above read place and animation only, so they could not notice it.

An experiment changed only the three maps of the equipment state while A held the greatsword:

| Map sent | What B shows |
| --- | --- |
| `sheatheMap` and `activeMap` in six combinations, no slot attached | both weapons on the body |
| slot 24 attached | the greatsword in the hands |
| slot 25 attached | the greatsword on the back, the musket in the hands |

With that on the server (build `05655ce835cb206241315c5325b0beb6b7329326dbc16394cfcba2b4873b8866`), pictures of both clients at the same moment agree in both
directions: first weapon, second weapon, back to the first (A only), lying down and getting up. They are in the
folder `weapon` of this run.

### Lying down turned over

Pictures of a later session showed A lying for B while A stood, and the reverse. A posture key toggles, so one
key read in another way kept both apart for good. `post1`, `post2` and `post3` record what each key does from
a crouch and lying, with both weapons; the rules are in
[the finding](../findings/2026-12-24-postures-falls-and-climbs-measured.md). The same scene of 31 actions (weapon
keys, dodge, jump, attack and guard from low postures, a run, a dodge, inventory) after the server followed them:

| Recording | Moves, watches | Server | Same animation | Place p50 / p95 | Height p95 | Delay |
| --- | --- | --- | --- | --- | --- | --- |
| sync5 | A, B | `E36C7BC3.` | 98.4 % | 0.02 / 0.10 u | not kept | 140 / 90 ms |
| sync6 | B, A | `E36C7BC3.` | 96.3 % | 0.01 / 0.13 u | not kept | 160 / 80 ms |
| sync7 | A, B | `6CD5AE2E.` | 76.0 % | 0.68 / 0.69 u | 0.83 u | 190 / 90 ms |
| sync8 | B, A | `6CD5AE2E.` | 98.7 % | 0.01 / 0.03 u | 0.06 u | 190 / 110 ms |
| sync9 | A, B | `E0EF3070.` | 99.0 % | 0.01 / 0.02 u | 0.05 u | 160 / 80 ms |
| sync10 | B, A | `E0EF3070.` | 98.7 % | 0.01 / 0.02 u | 0.05 u | 140 / 80 ms |
| sync11 | A, B | `E0EF3070.` | 98.6 % | 0.01 / 0.02 u | 0.03 u | 180 / 80 ms |

- **sync5, sync6** are the older movement scene. They show the landings 910, 1212 and 2398 live.
- **sync7:** the new check of the posture by the camera height was itself wrong once: after an attack from lying
  it took a player who stood for one who crouched, and all that followed was off. Inferred: it judged while the
  camera was still rising past the height of a crouch. Now eight steps in a row must agree. Playing the
  recording back does not repeat the fault, so only a test of the check itself and sync9 to sync11 cover it.
- **Pictures** (`weapon/v1, v2, x1, x2, y1`): weapon and posture agree on both screens on entering, with each
  weapon, lying, weapon keys while lying, on the run, in a dodge and in the inventory with A moving; with B
  moving, the greatsword, lying, a weapon key while lying and on the run. In two of the last four the hand of B
  is partly hidden.
- Twice a client started with 417 MB of video memory and showed `MinSpec Failed`. The laptop was on battery at
  8 %. Plugged in, both started. That Windows gave them the integrated graphics is inferred.

Both clients went back to the menu by themselves after 20 minutes without a key. The server closed them 30 s
after their last message. Not a fault of the server.

## Not tested

- The weapon in the hands: the very moment it is taken (533, 167, 267 and 233 ms come from the game's files), a
  weapon change on the run or in a dodge, and the weapon put away: the key X did nothing in these scenes.
- How long exactly a weapon key is remembered. Lying down 0.7 s after it used it, 2.8 s after it did not.
- Live, the corrected fall while backing off.
- Dodges with a light, a heavy and an overburdened load: the server cannot change worn gear yet.
- Swimming and wading, hard landings, vault and step up, lying down on the run.
- More than 20 frames per second, and more than two players.
