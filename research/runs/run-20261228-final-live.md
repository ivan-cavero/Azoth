---
id: run-20261228-final-live
date: 2026-12-28
title: Final movement check — ramp, wall and put-away cases
result: refuted
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 7a07e244e57ae47fe1f22922678db15afe0c8a64cd6d18327d780f038db4ad76
folder: .azoth/logs/runs/run-20261228-final-live
findings: []
---

## Question

Does the final kit pass: each roll and put-away ends within 0.5 m on both clients, with the same roll direction and the same drawn state; and what are the ramp height error, wall contact, backward jumps and speed violations?

## Setup

- Server: release build of `local/weapons` `107c47d02ca7417df5f29d4dd6777c24d40ef1a0`, SHA-256 `7a07e244e57ae47fe1f22922678db15afe0c8a64cd6d18327d780f038db4ad76`.
- Client SHA-256 `97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`; no restart, one pair of clients, all scenes run once.
- Kit: `run-20261228-final-live/kit.ps1`, `setup`, `prepare`, the seven scenes and three `wear` changes.
- Clients were open from `prepare` at 19:04:57 UTC to `stop` at 19:17:09 UTC (12.2 min). The first A launch hit `login_timeout` at 45 s; it was relaunched and both entered. Easy Anti-Cheat was not running.
- `prepare` placement picture `scenes/place.png`: each client sees the other. `wear` pictures show A with the greataxe and B with the spear and greatsword on the upper weapon slot.
- Times below are probe milliseconds from the start of `actor.json` in each scene; end places are at the scene's rest picture. Height difference is observer minus owner z at rest. Directions are in metres relative to the owner's camera yaw at the dodge.
- No user report arrived during the session.

## Result

### Roll and put-away cases

Rule: over 0.5 m off while standing, a wrong roll direction, or a different drawn state is a FAIL.

| Case | Owner end (x, y, z) | Observer end (x, y, z) | Distance | Height diff | Direction: owner / observer | Drawn: owner / observer | Verdict |
| --- | --- | --- | ---: | ---: | --- | --- | --- |
| ramp roll 1 | 9335.56, 2779.01, 89.23 | 9335.83, 2779.13, 89.19 | 0.297 m | -0.043 m | forward 4.06 / forward 3.81, 1.5° | both unarmed (30:1080) | PASS |
| ramp roll 2 | 9332.25, 2775.99, 89.16 | 9332.47, 2776.17, 89.24 | 0.280 m | +0.081 m | forward 4.33 / forward 4.48, 1.1° | both unarmed (30:1080) | PASS |
| wall roll 1 | 9336.86, 2776.36, 89.14 | 9335.88, 2776.51, 89.02 | 0.995 m | -0.118 m | back 3.13 / back 4.66, 5.9° | both unarmed (30:1080) | FAIL: 0.995 m |
| greataxe roll 1 (a, 100 ms) | 9337.58, 2779.83, 89.31 | 9337.57, 2779.85, 89.31 | 0.014 m | +0.004 m | left 2.91 / left 2.89, 2.9° | both drawn (30:4041) | PASS |
| greataxe roll 2 (d, 250 ms) | 9336.77, 2782.66, 87.39 | 9336.78, 2782.59, 87.42 | 0.063 m | +0.029 m | back 4.05 / back 3.17, 1.5° | owner 11:3686 (armed landing) / observer 30:4041 | PASS: both same way, 0.063 m |
| greataxe roll 3 (w, 450 ms) | 9335.61, 2782.09, 87.47 | 9335.60, 2782.09, 87.38 | 0.011 m | -0.092 m | right 0.93 / right 1.05, 0.0° | both drawn (30:4041) | PASS: both same way, 0.011 m |
| spear roll 1 (a, 100 ms) | 9344.61, 2784.48, 87.55 | 9344.60, 2784.47, 87.48 | 0.010 m | -0.069 m | left 4.03 / left 4.03, 0.2° | both drawn (30:4035) | PASS |
| spear roll 2 (d, 250 ms) | 9343.78, 2788.23, 87.59 | 9343.77, 2788.22, 87.53 | 0.018 m | -0.059 m | right 3.85 / right 3.84, 0.1° | both drawn (30:4035) | PASS |
| spear roll 3 (w, 450 ms) | 9338.25, 2787.02, 87.57 | 9338.57, 2787.08, 87.63 | 0.328 m | +0.062 m | forward 4.66 / forward 5.33, 0.0° | both drawn (30:4035) | PASS |
| turn-roll 1 (no key) | 9347.42, 2789.03, 87.62 | 9347.22, 2789.11, 87.55 | 0.213 m | -0.069 m | 2.83 fwd, -2.83 right / 2.62 fwd, -2.80 right, 1.8° | owner 30:3175 (armed recovery) / observer 30:4035 | PASS |
| turn-roll 2 (no key) | 9351.31, 2789.77, 87.64 | 9351.17, 2789.60, 87.58 | 0.219 m | -0.061 m | 2.71 fwd, 2.89 right / 2.50 fwd, 2.86 right, 2.1° | owner 30:3175 (armed recovery) / observer 30:4035 | PASS |
| put-away greataxe, 700 ms | 9335.61, 2782.09, 87.47 | 9335.60, 2782.09, 87.38 | 0.012 m | -0.092 m | — | both away (30:1080) | PASS |
| put-away greataxe, 1200 ms | 9335.61, 2782.09, 87.47 | 9335.60, 2782.09, 87.38 | 0.011 m | -0.091 m | — | both away (30:1080) | PASS |
| put-away greatsword, 700 ms | 9342.62, 2787.84, 87.52 | 9343.14, 2787.95, 87.46 | 0.539 m | -0.054 m | — | owner away (30:1080) / observer drawn (30:1135) | FAIL: 0.539 m, drawn state; sheathe 43:2010 missing |
| put-away greatsword, 1200 ms | 9340.93, 2787.47, 87.52 | 9341.54, 2787.59, 87.60 | 0.620 m | +0.087 m | — | both away (30:1080) | FAIL: 0.620 m |
| put-away greatsword, 2200 ms | 9338.49, 2786.92, 87.57 | 9339.11, 2787.05, 87.70 | 0.627 m | +0.130 m | — | owner away (30:1080) / observer drawn (30:1135) | FAIL: 0.627 m, drawn state; sheathe 43:2010 missing |

- Great axe rolls 2 and 3 PASS for "the other sees what the owner does": they went the same way on both screens and ended 0.063 / 0.011 m apart; the script's intended direction was wrong, not the server.
- The greatsword put-away fix (`PUT_AWAY_KEY_MS` 650 and `HEAVY_LEAVE_MS` 1_450, after this run) is not seen live.
- `place.txt`: ramp worst at rest 0.30 m, final 0.03; wall worst at rest 2.55 m, final 0.47; greataxe final 0.01, worst at rest 0.03; put-away greataxe final 0.01, worst 0.00; spear final 0.17, worst 0.44; turn-roll final 0.10, worst 0.10; put-away greatsword final 0.63, worst 0.63.
- `check.ps1`: greataxe-roll PASS (43:3189, 140 ms later); put-away greataxe PASS (43:1573 140/139 ms, 43:3189 139 ms); spear-roll PASS (43:3180, 92 ms); put-away greatsword FAIL 3 differences (missing 43:2010 at 1798485369229 and 1798485383079, missing 43:2466 at 1798485372079). Ramp, wall and turn-roll report `FAIL: 0 sequences` because no draw sequence was played (A unarmed; B's spear was already drawn), and their strict layers match the rolls.
- Greataxe roll 2 fell about 1.9 m in height (89.31 to 87.39) during the roll; owner 11:3686 is the landing clip, observer had arrived at 30:4041. Put-away greataxe strict reports the owner's first 66 ms swing (9:5055 at 9834) never shown; put-away sequences matched.

### Ramp

- The scene climbed from z 87.49 to 89.16 (up a structure slope); the observer was **up to 0.75 m low for about 1 s while climbing** and **0.08 m at rest**.
- The scene did not walk down the recorded entrance ramp: after the turn the camera yaw was 2.31 rad (the recorded track goes toward z 82.7). Structures have no height in our data.

### Wall

- **Outside wall not tested.** The user reported (after seeing the scene): A ended inside a small house, not at an outside wall. Outside, the other client's copy was 1-12 cm off; indoors with the camera pressed in, standing, it was 1.8-2.6 m. Tight indoor places are a known limit.
- Against the recorded wall at 9349.76, 2784.24 the scene started at 9330.46, 2777.92 (13.3 m from A's prepared place after `ramp`), ran 4.47 m to 9335.75, 2775.85 and hit the house; 16.33 m from the recorded wall.
- A did stop advancing while `w` was held: it reached 9335.93, 2775.94 at 6334, 467 ms before `w` was released at 6801, then slid back 0.20 m to 9335.75, 2775.85.

### Backward jumps the owner did not make

- Ramp, greataxe-roll, spear-roll, turn-roll and both put-away scenes: none. The 0.20 m (greataxe, 7339) and 0.17 m (spear, 7074) observer reversals are the delayed starts of the owner's own roll reversals.
- Wall: observer copy moved backward 0.66 m over 3329-3380 while the owner walked forward; 1.73 m over 6529-6879 (largest single step 0.35 m) while the owner slid only 0.20 m after stopping; and 2.07 m over 9180-9529 including a 2.16 m jump at 9229 while the owner stood still. A 0.09 m oscillation repeated at 15930-16380 while standing.

### Speed and teleport violations in world.log

- `movement-decision`: 2 per run log (first sample each peer), all `action=accept violations=0`; no `movement-held`.
- `movement-simulation-summary`: all `violations=0`; no teleport line. `world-before.log` belongs to the previous run and had its two speed holds (13.411 and 12.376 u/s).

## Not tested

- The recorded entrance ramp (the scene walked up a different slope) and an outside wall (wall not tested; A ended inside a small house).
- Tight indoor places, beyond the user's 1.8-2.6 m observation at rest.
- Cause of the 1.9 m fall in greataxe roll 2 (the great axe roll directions themselves were the script, not the server).
- Large height error while climbing a structure (structures have no height in our data).
- Other dodge timings, stairs, slow client, load, and any restart.
