---
id: finding-2026-12-28-owner-action-rules
date: 2026-12-28
title: What the owner's client does with a key during a cast, a shot, an aim, a reload or a draw, for each weapon
status: current
replaced_by:
evidence: [live, inference]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x635, 0x8]
functions: []
cards: [codec.alc-replicated-state, msg.action-list-receive-input-from-client]
runs: [run-20261228-weapon-observer-live, run-20261225-weapon-animations, run-20261227-weapon-parade-live]
source: offline replay of 259 recorded scenes on 2026-12-28; no client or server ran
---

## Question

Which keys does the owner's client take at once, keep for later or ignore while the arms are busy, so that the server shows
others the same?

## Setup

The recorded keys of each scene went through the server's `Animator`, and what it played was compared with the owner's
own layers (`animation/replay.rs`). 50 ms per sample. Times are from the start of the clip. **No live client has shown the
result.** The scenes of the misdressed session and the empty one are not in it.

## Result

### A key during a cast or a shot

"Waits" means the key is kept and acts at that time.

| Weapon | Dodge at once until | Later dodge waits for: light, heavy | Other weapon waits for: light, heavy | Put away |
| --- | --- | --- | --- | --- |
| fire | 50, light only | 600, 450 | 950, 900 | ignored |
| life | never seen | 600, 600 | 950, 900 | ignored |
| ice | 50, light only | 700, 700 | 900, 800 | ignored |
| void | 50, heavy 150 | 700, 600 | 900, 800 | ignored |
| musket, hip shot | never | ignored | 1,250 | ignored |
| blunderbuss, hip shot | 150 | 600 | 950 | ignored |
| bow, hip shot | 150 | 1,000 | 1,000 | from 1,000 |

- These are the server's times, one sample later than the recorded clock in places.
- A shot that a dodge ends in its first moment did not leave: the weapon is still loaded.
- During an aim, channel, windup or reload all three act at once. A put-away is ignored while the weapon is being raised.
- **Right button during a light cast** counts from 950 (fire, life), 900 (ice) and 750 (void).

### Dodge while aiming

Measured from a steady aim, straight back, with the right button still down: musket 5, blunderbuss 4, bow 4, all alike.

- The dodge starts at once. The musket ignores a dodge only during its shot from the hip, not while it aims.
- The arms and the aim pose drop when it starts.
- 250 ms later the weapon is raised again by itself, without a new press, and is aimed at 500 ms (musket), 400
  (blunderbuss) and 650 (bow). The bow does not nock again, so its arrow stays.

| Case | What the server does | Base |
| --- | --- | --- |
| Steady aim, back | as above | measured |
| Steady aim, forward or sideways | the same | reported by the user, not measured |
| Aimed shot, bow nocking, reload with the aim held | dodges at once | not measured |
| Weapon being raised or lowered | dodges at once | not measured |
| Aim pressed during the dodge | raised at 250 ms, or at once if later | not measured |

### Aim, shots, reload and magazine

- Aimed shots: musket 35:1534 300 ms, blunderbuss 35:93 750, bow 35:34 450 and then 38:2205 1,150. The aim comes back while
  the right button is down. With the left button held, the bow draws (35:28) and shoots when it is let go.
- **A press during a reload is kept only while the aim is held.** Without the aim it is lost.
  Counted from the start of the reload, the server keeps it from 200 ms (musket) and 350 (blunderbuss).
- R with a partly used magazine does nothing.
- The magazine stays through a change of weapon and a put-away. A gun that was away for 1,800 ms or more came back loaded;
  1,350 ms did not. The server uses 1,750.
- A put-away weapon that is aimed or fired comes to the hands without a draw, once the arms are free. It is no melee guard.
- A put-away drops a weapon key that was still waiting.

### Draw and chains

- A click or an aim ends a draw from 150 ms on, the earliest tried.
- A light cast chains from a press 200 ms in; 134 does not.
- Void alternates 118 and 119, each 1,650 or 1,700 ms by itself.

### Place after a dodge

The camera is behind the player, so a wall stops it before it stops them, and a dodge straight back then looked short to a server
that follows the camera. A dodge back is 4.01 m with a fast load and 3.46 m with a normal one, always at the same speed. Once
the camera is proven held, the server follows that path. Speed and teleport checks are as they were. Since then every dodge, run and
measured attack follows its path: [owner's path](2026-12-28-owner-path-in-moves.md), which replaces the numbers below.

| Apart 1 s after a dodge, 115 dodges | Median | 9 of 10 under | Worst | Over 0.5 m |
| --- | ---: | ---: | ---: | ---: |
| before | 1.40 m | 2.60 | 4.80 | 98 |
| after | 0.14 m | 0.38 | 1.00 | 9 |

The nine that are left are mostly dodges out of an aim or a channel, whose camera sits to one side.

## Replay

Sequences that differ from the owner's, of those played:

| Weapon | Before | After | Played |
| --- | ---: | ---: | ---: |
| fire staff | 273 | 31 | 489 |
| life staff | 152 | 19 | 349 |
| ice gauntlet | 194 | 27 | 420 |
| void gauntlet | 234 | 36 | 446 |
| musket | 413 | 0 | 918 |
| blunderbuss | 1,516 | 4 | 1,951 |
| bow | 1,843 | 23 | 2,042 |
| **all of 2026-12-28** | **4,625** | **140** | **6,615** |

The 17 older scenes, melee in part, did not change. In CI the small excerpts of `research/fixtures/weapons/` stand for them.
All scenes: `cargo test -p everfall-world every_recording -- --ignored` with `EVERFALL_REPLAY`, `EVERFALL_REPLAY_SEQUENCES` and
`EVERFALL_REPLAY_OUT`.

## Not measured

- A dodge or another weapon during an aimed shot, the nocking, and while the weapon goes up or down.
- A put-away during an aimed shot of musket or blunderbuss, and in the windup.
- A dodge back with a slow load; sideways and diagonal dodges with the camera held.
- The camera to one side while aiming: up to 0.7 m apart.
- A click before 150 ms of a draw, and in a crouched one.
- When exactly between 1,350 and 1,800 ms a gun that is away becomes loaded.
- **Known difference:** a cast with the right button already down, and taps of the right button under about 300 ms. The owner keeps
  the guard or channel for a minimum time; the server does not. Most of what is left for the magic weapons is this.