---
id: run-20261228-weapon-observer-live2
date: 2026-12-28
title: The aim, shot and put-away fixes hold for another client, but its place and its dodges do not
result: refuted
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 72c8a7ecdae4f437575cae8499bebb1b9140abad0397fbf08a72537691629a77
folder: .azoth/logs/runs/run-20261228-weapon-observer-live2
findings: []
---

## Question

Does another client now show what the owner's client does, after `de3959f7` (keys during casts, shots and aims) and
`53e3a7b4` (a dodge straight back with a stopped camera)?

## Setup

- Server: release build of `local/weapons` `53e3a7b4` (`1d4e6c43` then: only a test table differs since the branch was rewritten). The two commits after it touch tests and documents only.
- One pair of clients, no restart, 14 scenes. Clients open 19.6 minutes. A acts with musket, fire staff, void gauntlet and
  great axe; B with bow, blunderbuss, greatsword and spear. The other one watches.
- Both clients sampled every 50 ms: layers, place, height. Pictures of both at the same moment, at most 31 ms apart in those
  that were looked at.
- Kit changes during the run: the bag is clicked at y 262, not 211 (the first change of weapon missed), and void gauntlet and
  great axe are in slot 2 of A.
- The user watched live and reported a blunderbuss dodge, a great axe attack, a jerky spear and a missing shot trail.
- **Replay**: the same input frames, given to `Body` offline with the real terrain, starting at the owner's own place.

## Result

**Aims, shots, reloads and put-aways are fixed when the player stands. Dodges and places are not.** The three things the user
saw share one weakness: the server guesses how far the camera is, and nothing corrects a wrong guess while the player stands.

### 1. The blunderbuss dodge that was not seen, and the player under the ground

Captured. Scene `blunderbuss-dodge`, 14:06:47.96 UTC, dodge key 150 ms after an aimed shot.

- The server rolled **forward** at once. The owner's client waited until 650 ms after the shot and then rolled **back**,
  because the forward key was up by then. The other client showed the early roll and then a player standing still.
- After it the copy was 5.00 m from the owner and 0.80 m too low, for 5.4 s, until the owner moved again. That covers the
  user's screenshot (14:06:51).
- Server and other client agree within 0.02 m, so the error is made in the server.

| Owner's dodges | Blunderbuss | Bow | Musket |
| --- | --- | --- | --- |
| All | 14 | 14 | 12 |
| Rolled at the wrong time, so the real roll is not seen | 2 | 2 | 0 |
| Cut short by the aim that returns | 2 | 0 | 2 |
| Right clip but badly played by the observer | 0 | 0 | 0 |
| Rolls the owner never made (key ignored) | 0 | 0 | 2 |

- **Wrong time**: always a dodge key during an aimed shot, 6 of 6. From the shot, the owner rolls after 650 ms (blunderbuss)
  or 550 ms (bow), in the direction held *then*. The musket ignores the key. The server rolls at once: the shortcut at
  `animation/action.rs:473` says this was never measured.
- **Cut short**: a dodge during a reload with the right button held. The owner rolls 500 ms; the server raises the aim at
  250 ms (`AIM_AFTER_DODGE_MS`, `animation.rs:53`, used at 501). Blunderbuss 499 ms against 233 and 234, musket 499 and 498
  against 300 and 250. The bow really does roll 250 ms.

The kit flagged the wrong clips as `PHANTOM` and `NEVERSHOWN` but did not join them into one lost roll, and did not flag a cut
roll or a wrong height. `pos.js` and `stats.mjs` in the folder now list all three for each dodge.

### 2. The great axe that stayed in the air, crouched

Captured, and the replay gives the same height. Scene `greataxe-melee`, from 14:10:58 UTC until the recording ended 5.5 s later.

- The lunges themselves are followed: the owner's median move is 1.23 m, the copy's 1.24 m. But the copy was already 1.96 m
  off when the scene began, and it stayed so.
- After the put-away key the server compares the camera height with that of each posture. With the place 1.96 m off, that
  height is wrong, and it decided that the player crouches (`body.rs:321`, `check_posture`, taken at 361). It also stops
  counting how far the player is from the ground it believes in, which lifted them to 0.79 m above the owner.
- The owner stood. The crouch was not a leftover swing or a landing. Nothing checks again until a posture or weapon key.
- Replay: with the place right, no crouch and at most 0.20 m of height error. With 1.96 m added, crouch and +0.79 m.
- The speed and teleport check did not act: all 202 of its log lines for the run say 0 violations.

### 3. The jerks of spear and greatsword

Captured, and the replay gives the same jump. Key: a dodge to the left 200 to 300 ms into a swing.

- The owner rolls left at once. The server keeps the key until the swing's 850 ms are over (`stance.rs:235`) and has lost the
  direction by then, so it plays a roll **back** that nobody made.
- The camera does not follow that roll, so the server takes it as held by a wall and moves the player back by itself: up to
  2.67 m in the replay, and up to 0.53 m too high. Then it lets go, and the player jumps forward again.
- All three melee weapons did it, 1 of 1 each. The observer drew steps back of up to 0.86 m (greatsword), 2.57 m (great axe)
  and 2.30 m (spear).
- The jump is in the server's own places. The client draws what it gets.

### Where the wrong place comes from

While a player aims, their camera is 1.0 m away. In a dodge out of an aim the server expects it to fall back to its normal
distance (`body.rs:601`), so it puts the player too far ahead. At rest, "whatever the camera does, the feet stay"
(`body.rs:655`), and the error is kept, also into the next scene.

| Scene | Dodges or swings seen | Apart at rest: median, worst (m) | Largest height error (m) |
| --- | --- | --- | --- |
| Bow dodges | 14 | 1.00, 1.84 | -0.16 |
| Musket dodges | 12 | 1.01, 2.23 | -0.12 |
| Blunderbuss dodges | 14 | 2.03, 5.00 | -0.80, 5.4 s |
| Fire dodges | 4 | 1.54, 2.00 | 0.62, 0.35 s |
| Void dodges | 4 | 1.06, 1.70 | 0.56; 0.41 until the end, 11.4 s |
| Greatsword swings | 15 | 2.95, 3.33 | 0.26 |
| Great axe swings | 15 | 1.97, 2.65 | 0.79 until the end, 5.5 s |
| Spear swings | 12 | 2.99, 3.29 | -0.26 |
| Bow and musket standing (control) | 0 | 0.00 | not over 0.3 |

A copy that is off stays off until the owner moves, and often after that.

### Did `53e3a7b4` cause it?

No. The replay of all 14 scenes, each from the right place:

| Code | At rest more than 0.5 m off | Jumps back over 0.15 m | Worst blunderbuss | Worst height |
| --- | --- | --- | --- | --- |
| Before `53e3a7b4` | 24 % of the time | 2 in 81 moves | 4.90 m | 0.55 m |
| With it | 20 % | 0 in 81 | 3.90 m | 0.53 m |
| With the trial fix below | 7 % | 9 in 81 | 3.00 m | -0.38 m |

It helped a little with the place and did not change the height. It does feed the false roll of point 3 (2.61 m without it,
2.67 m with it). The jumps of the trial fix are its own corrections after the dodge, so it is not ready as it is.

### Recommended fix

1. **Play the dodge the owner plays**: during an aimed shot wait 650 ms (blunderbuss) or 550 ms (bow) and read the direction
   then; ignore the key with the musket; roll at once early in a melee swing; let a roll out of a reload last its 500 ms.
2. **Trust the camera while the player aims**: with the right button held and the camera still for 5 steps, its distance is
   1.0 m, which gives the place. Use 1.0 m, not the normal distance, as the furthest during an aim.
3. **Move dodges by their own path**, in all directions, as `roll.rs` already does straight back. This should remove the jumps
   the trial fix leaves. Not tried.
4. **Do not correct a posture** while the place is in doubt.

What the owner's client sends and can be trusted: the keys, the camera's place and direction, and its distance in a steady
aim. It does not send its feet in these frames. The speed and teleport checks read other data and stay as they are.

The trial had point 2 and the early melee dodge of point 1. It ended all three aim-dodge scenes at 0.00 m and removed the
spear jump (2.67 to 0.62 m). It still leaves a camera held closer than 1.0 m by a wall, as after the forward
blunderbuss dodge (0.47 m).

### What was reported before

Counted as clips of the arms that both clients played, the first run against this one.

| Observation | Before | Now |
| --- | --- | --- |
| Put away, then drawn again | wrong 33 of 35 in an aim, 34 of 34 with a key waiting | **Fixed**: 35 of 36 draws and put-aways in the `cuts` scenes, 0 extra |
| Bow aim not seen | aims soon after a draw or shot lost | **Mostly fixed**: 20 of 23 clips; held shot and one re-aim differ |
| Aimed shots | blunderbuss lost 46 of 186 | **Fixed standing**: 20 of 21 clips of aims and aimed shots; musket 21 of 21. Shots from the hip, three weapons: 41 of 42 |
| Reload and next shot, fast play | musket 0 of 6, blunderbuss 0 of 10 | **Musket fixed** (22 of 22 reloads). **Blunderbuss and bow partly**: 6 of 8 and 2 of 4 |
| Roll when the musket reloads | 12 of 12 | **Not fixed for aimed shots**: 2 of 2. The shot from the hip was not repeated |
| Bow held level or unloaded | open | **Not settled**: clips match, and the pictures show too little of the bow |

The blunderbuss played both missing reloads one shot late.

### New differences

- **Melee, put-away key in a swing**: the owner ignores it, the server puts the weapon away. 3 of 3 weapons.
- **Melee, other weapon's key in a swing**: the owner draws it when the swing ends, the server never does. 3 of 3.
- Casts not seen: void 6 of 33, fire 2 of 23.

### Does a roll end early?

Not in general. Seen minus own length has a median between -16 and +51 ms with every weapon, which is within the 50 ms
sampling and one picture of a 20 fps client. Rolls start 72 to 224 ms late on the observer. The four cut rolls above lose
199 to 266 ms, which neither explains.

### The shot trail

The owner's screen shows a white trail; the other client's shows only the flash (`shot-back.png`, one
moment). No record says how the official server tells others about a shot: `FireProjectile` (0x63d) goes from client to server,
and this client cannot build it. It stays with [server-side shots](../pending/server-side-shots.md).

### Left, by how much a player notices

1. The place drifts and stays wrong: all weapons, up to 5 m.
2. A dodge in a melee swing: false roll and a jump, 3 of 3 weapons.
3. A dodge during an aimed shot: lost, early or invented, 6 of 6.
4. A player who stands is shown crouched in the air: once, great axe.
5. A roll out of a reload is cut at half: blunderbuss and musket, 4 of 4.
6. Put-away and weapon keys during a swing: 3 of 3 each.
7. Blunderbuss reload one shot late, 2 of 5. Void casts, 6 of 33.

### Evidence

- `scenes/<scene>/actor.json` and `watcher.json`: samples. `analysis/remote-actor.log`: places the server sent.
- `bun pos.js KIT SCENE [from to step]`: owner, server and observer on one clock. `stats.mjs` and `counts.mjs`: the tables.
- For a failing test: `analysis/replay/in.txt`, scenes `blunderbuss-dodge` (steps 515 to 560), `greatsword-melee` (503 to 560)
  and `greataxe-melee` (768 to 800). `analysis/replay/` also has the changed sources; `cmp.mjs` prints the comparison.
- In scenes where B acts, the pictures have the titles swapped: the left one is the watcher's screen.

## Not tested

- The trial fix in the game, and dodges moved by their own path sideways and forward.
- What the camera distance is in a steady aim of a weapon other than bow, musket and blunderbuss.
- Fire staff, life staff and ice gauntlet beyond the short fire scene; the hip-shot dodge of the musket.
- Whether the crouch in the air ends by itself after more than the 5.5 s recorded. The user saw it some 12 s after the start.
- The replay does not carry an error from one scene to the next, as the game does, so its times are lower than the real ones.
- A dodge in a melee swing was tried once per weapon, always at about the same moment.
- How the official server shows a shot to others.

After the run both clients and the three services were stopped, the original server was put back
(`d877d776ebad1629daa999bf8ec5377b8396b11252b45cf8ea74c4e42463f5f2`) and Easy Anti-Cheat was not running.