---
id: run-20261228-weapon-observer-live
date: 2026-12-28
title: What another client sees of casts, shots, aims, reloads, draws and interruptions, both directions
result: refuted
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: c005afac3fbf3118499cfaf8d4c110e20fe39fd01761b8b12fcd12d638161ad1
folder: .azoth/logs/runs/run-20261228-weapon-observer-live
findings: [finding-2026-12-28-observer-cast-clock-restarted]
---

## Question

Does the other client play every cast, shot, aim, reload and draw as the owner's client does, and what explains what the
user saw while watching both clients?

## Setup

Two clients, A and B, the server above (branch `local/weapons`, commit `46f5be25`). `input-timeline` ran on both clients at
once, one sample each 50 ms, so a time below is good to about 50 ms. Who is who was checked with a jump after each entry.
Files are under the folder of the run. The scripts that count are there too: `analyze.js`, `drawn.js`, `cycles.js`,
`presses.js`, `interrupts.js`, `durations.js`. File lines are those of `server/crates/everfall-world/src` at that commit.

Recorded: sessions 1 to 7, which put each magic and ranged weapon in both slots, and the scenes `m-*` of bow and blunderbuss
(aim releases, natural play, the put-away key during an aim or a shot).

## Result

**Uncut casts, chains, heavies, shots from the hip, reloads and first aims match. Aimed shots, interruptions and clicks
during a draw do not.**

### What the user saw, and what the recordings say

These are observations of the user on the screens. The rest of each point is measured or read in the code, unless it says
hypothesis.

1. **Blunderbuss and bow: put away and drawn again when the aim ends.** Captured. The release alone never did it: 0 of 293
   releases (blunderbuss 140, bow 153; before, during and after shots and reloads). The put-away key did. Pressed during an aim
   it gave a wrong picture 33 times of 35. That key also ends the owner's aim, which fits "when A stops aiming"; that this is
   what the user saw is a hypothesis. Two causes:
   - `animation.rs:349`: `take_weapon` keeps the key of a weapon that is already in the hand for `WEAPON_KEY_MS` (2,400 ms,
     line 50). A put-away inside that time is undone one step later by a draw. A put-away 2,350 ms after the key was drawn
     again and one 2,450 ms after was not. It also happened without an aim, 34 times of 34 with such a key waiting.
   - `animation.rs:496`: with the weapon away the kind is `Unarmed`, `guards(Unarmed)` is true, and the right button that is
     still down starts a melee guard (36:4074). `animation.rs:327` then sets `drawn = true`.
   - Sometimes: the put-away lasts one step of 50 ms on the observer, so it is seen or missed, and which cause acts depends on
     the age of the weapon key. Afterwards both sides disagree on drawn or away until the next weapon key.
   - Evidence: `session-6-first/B-1-blunderbuss-m-sheathe-aim`, keys at 13299 (drawn again) and 32600 (guard);
     `session-6/A-2-bow-m-sheathe-aim`, 19032 and 28700; `session-6-first/A-1-blunderbuss-edges`, 23501.
2. **The aim, or the arrow being drawn, is sometimes not seen.** Captured. The first aim was always seen (293 of 293, 3 of
   them more than 400 ms late). After an aimed shot the observer plays the shot from the hip instead, during 48 to 64 % of the
   time the owner's arms are up with the bow and 32 to 34 % with the blunderbuss. Cause: point 3. A click during the draw is
   also lost: the owner shoots at once, from 200 ms into the draw, and the observer showed none of 24 made 100 ms or more
   before its end (`animation.rs:187`, busy hands).
3. **Bow upright and nocked for the owner, lying and empty for the observer.** Captured, in all 159 aimed shots of the `m-*`
   scenes of the bow. The owner plays 35:34 and then the nocking 38:2205. The server has no aimed shot for the bow
   (`action.rs:202`) nor for the blunderbuss (`action.rs:182`, the owner plays 35:93), so `shoot_aimed` (`action.rs:525`)
   falls back to the hip shot, 32:4719 or 32:96. Pictures: `session-6/A-2-bow-m-natural/aim3.png` and `again3.png`.
4. **Fast firing: the reload looks wrong and the shot after it is not seen.** Captured. The owner keeps a press made during a
   reload and shoots when it ends. The server has no such queue (`action.rs:433`, the reload phases): it showed none of 6 with
   the musket and none of 10 with the blunderbuss. The blunderbuss also loses 46 of 186 aimed shots, because the hip shot lasts
   longer than the aimed one and is followed by raising the weapon again. The server then counts fewer shots and reloads at
   another shot than the owner. Evidence: `session-5-first/*-1-musket-shots`, `session-6/A-1-blunderbuss-m-natural`.
5. **A backward roll of A on B when A reloaded.** Captured, 12 times of 12, both directions, musket only. The script pressed
   dodge during the *shot*. The owner's client ignored it and stood still; the server started the roll (`animation.rs:459`
   never asks whether the arms shoot), and the reload that follows the shot came with it. A dodge during the reload itself is
   real: the owner rolls at once. Without a dodge key there was no roll in any plain reload. The ghost roll also leaves the
   player about 2.5 m behind on the observer. Evidence: `session-4/A-2-musket-cut-dodge`, key at 4933. This is another line
   than point 1, but the same kind of mistake: the server takes a key that the owner's client refuses during an action.
6. **No arrow is seen leaving.** Not captured: the probes do not record projectiles, and no still picture was made to show
   one. The server sends nothing for it: no code in `server/crates` names a projectile. The owner's client reports its shot
   as `FireProjectile` (`0x63d`, `research/findings/2026-12-25-input-frame-hit-lists.md`).

### The owner's rules, measured

| Weapon | Dodge during a cast or shot starts | Weapon key during it draws the other |
| --- | --- | --- |
| Fire | light 600 ms, heavy 450 ms | light 950, heavy 900 |
| Life | light 600, heavy 600 | light 950, heavy 900 |
| Ice | light 700, heavy 700 | light 900, heavy 800 |
| Void | light 700, heavy 600; channel at once | light 900, heavy 800 |
| Musket | ignored (pressed 100 to 650 ms in) | 1,250 |
| Blunderbuss | at once until 100, else 600 | 950 |
| Bow | at once until 100, else 1,000 | 1,000 |

- Times are from the start of the clip. A dodge during a windup, a guard, an aim or a reload starts at once. Two
  presses 100 ms into the heavy cast of void also started at once.
- **Put away** is ignored during every cast and shot, light or heavy, up to the last press tried: 800 ms in for magic, 850 to
  900 for ranged. The bow takes it from 1,000 ms. During an aim, guard, channel or reload it works at once, but not while the
  weapon is being raised (35:2224, 35:4224). If the right button is still down 1,000 ms later the owner aims again without a
  draw. The server takes it always (`animation.rs:313`), so observer and owner disagreed in 18 of 18 put-aways during a shot,
  for 3.3 to 4 s, until the next weapon key.
- **Right button during a light cast** is ignored by the owner; the server shows the guard.
- **Aimed shots**: blunderbuss 35:93, 750 ms. Bow 35:34, 450 ms, then 38:2205, 1,150 ms uncut; a press from 300 ms into the
  nocking shoots 700 ms into it. Musket 35:1534, 300 ms, as the server has it.
- **Press during a reload**: musket, 6 of 8 kept (one of two at 100 ms and two of three at 200 ms, all from 300 ms), shot
  1,500 ms after the reload began. Blunderbuss: ignored at 200 ms, 2 of 5 at 300, 8 of 8 at 400.
- **R with one shot left** does nothing: no clip, and the magazine stays as it was.
- **Ammunition stays** when the weapon is put away or changed. A musket that shot and was changed reloads right after the next
  draw. A musket reload cut at 350 ms counted as loaded (2 of 2). A blunderbuss reload cut at 300 ms did once and once did not.
  The server forgets the count when the weapon changes or is put away (`action.rs:346`).
- **Draw and put away**: fire 500 and 950 ms, life 500 and 950, ice 1,000 and 900, void 1,000 and 900, musket and
  blunderbuss 700 and 1,000, bow 550 and 1,000. The server differs for fire in the first slot (1,500) and the second (850), and
  for the bow's put-away (800 and 400).
- **Void**: 118 lasts 1,650 ms by itself, not 1,450. A chain goes 118, 119, 118, 119. Fire, life and ice repeat their clip.
- **Chain press** of a light cast: 200 ms in chains, 134 does not. The server asks for 400.
- **Entering while the other casts, channels or aims** matched, body included (fire, void, musket).

### Also seen

- After a real dodge the observer's copy of the player often stays 1.5 to 4.7 m from where the owner stands, until they move.
  The server's own last position is the wrong one. `body.rs:504` (`follow_camera`) works the place out from the camera; that this
  is the cause is a hypothesis.
- Client A crashed once while entering the world for session 6: `c0000005` at `NewWorld.exe+0x5e7105f`, 12:48:39 local. The
  same offset as in `run-20261226-returns`. The next entry worked. `crash-entering-session-6/`.
- A client that only watched was sent back to the menu after about 22 minutes without input. `session-6-first/B-2-bow-m-natural`
  is good only up to 88 s, and `B-2-bow-m-sheathe-aim` of that session has no observer.

### Do not use

- `misdressed-session-6-greatsword-hatchet`: the scenes are named blunderbuss and bow, but both players wore the greatsword and
  the hatchet. A mistake of the operator: preparing session 8 at the same time changed the clothes files.
- `session-6/A-1-blunderbuss-m-sheathe-aim`: the run was cancelled there and it is empty.
- `spoiled-*` and `cut-short-*` in session 3. Some scenes of sessions 1 and 4 have gaps in their samples (`strict.txt` says so).
- The labels of a picture when B acts: the left half is always the screen of A.

## Not tested

- Melee: the control session (greatsword, hatchet) did not run, so the displacement of melee attacks was not measured.
- The musket in the scenes `m-*`, and the blunderbuss of A with the put-away key in them.
- A musket dodge after 650 ms of the shot, and whether a put-away is taken in the last 50 to 100 ms of a cast.
- A put-away key that the user did not press: a release without that key never failed here, in 293 tries.
- Arrows and bullets in flight.
- Changes of the kit during the run: a retry of the start, the walk back after a dodge, the identity check, the CPU load, and
  the scenes `edges`, `edges-dodge`, `reload-plain` and `m-*`. `kit.original.ps1` is the version before them.

The orchestrator stopped the run and restored the server, SHA-256
`d877d776ebad1629daa999bf8ec5377b8396b11252b45cf8ea74c4e42463f5f2`; checked again afterwards, with no client or probe left.
