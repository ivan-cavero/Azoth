---
id: finding-2026-12-28-draw-and-sheathe-times
date: 2026-12-28
title: Each weapon draws and sheathes in its own time, and a longer draw on the server lost the click after it
status: current
replaced_by:
evidence: [live, inference]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x635, 0x8]
functions: []
cards: [codec.alc-replicated-state, msg.action-list-receive-input-from-client]
runs: [run-20261224-input-timeline, run-20261224-movement-set, run-20261225-weapon-animations, run-20261226-ranged-live, run-20261227-weapon-parade-live]
source: offline reading of 151 existing input-timeline probes on 2026-12-28; no client or server ran
---

## Question

How long do the arms of the owner's client draw and put away each weapon, and does the server agree?

## Setup

Every probe was searched for layer 1 in state 43 that began within 150 ms after one of that client's own keys: first
weapon, second weapon or sheathe. One sample each 50 ms, so a duration is good to one sample. The posture is that
of the idle on layer 0 in the same frames.

## Result

Milliseconds. The server used the time of the slot: 1500 or 850 to draw, 800 or 400 to sheathe.

### Draw, standing still

| Weapon | Sequence | Owner | Slot and times seen | Server before: slot 1, slot 2 |
| --- | --- | ---: | --- | --- |
| life staff | 3125 | 500 | 2 ×2 | 1500, 850 |
| bow | 2309 | 550 | 2 ×1 | 1500, 850 |
| musket | 3172 | 700 | 2 ×4 | 1500, 850 |
| blunderbuss | 1863 | 700 | 2 ×1 | 1500, 850 |
| ice gauntlet | 3133 | 1000 | 1 ×1, 2 ×1 | 1500, 850 |
| void gauntlet | 2363 | 1000 | 2 ×1 | 1500, 850 |
| spear | 3180 | 700 | 2 ×1 | 1500, 850 |
| sword and shield | 3081 | 850 | 1 ×1 | 1500, 850 |
| flail and shield | 3098 | 900 | 1 ×2 | 1500, 850 |
| rapier | 3224 | 1000 | 1 ×2 | 1500, 850 |
| war hammer | 2102 | 1000 | 1 ×2 | 1500, 850 |
| great axe | 3189 | 1000 | 2 ×1 | 1500, 850 |
| greatsword | 2466 | 1500 | 1, over 30 | 1500, 850 |
| hatchet | 3249 | 850 | 2, over 25 | 1500, 850 |

- The ice gauntlet took the same time in both slots, the only weapon seen in both. That the slot does not matter for
  the others is inferred from it. Slot 1 was drawn with nothing in the hands and slot 2 mostly from the first weapon.
- Greatsword and hatchet took the same time from standing and on the run.

### Draw in a crouch

Greatsword 3187: 1500. Hatchet 3233: 1050. **Fire staff 3128: 1250 ×1** (slot 2, `r2-A`). The body played
`idle_magicstaff_crouch` all through it, so this is not the standing draw 2573, which no probe holds.

### Sheathe, standing still

| Weapon | Sequence | Owner | Slot | Server before |
| --- | --- | ---: | --- | ---: |
| fire staff | 2146 | 950 ×1 | 1 | 800 |
| life staff | 2030 | 950 ×1 | 2 | 400 |
| ice gauntlet | 1590 | 900 ×1 | 1 | 800 |
| void gauntlet | 1957 | 900 ×1 | 2 | 400 |
| musket | 3331 | 1000 ×1 | 1 | 800 |
| blunderbuss | 2842 | 1000 ×1 | 2 | 400 |
| flail | 3338 | 600 ×1 | 1 | 800 |
| greatsword | 2010 | 800 ×3 | 1 | 800 |
| hatchet | 2698 | 400 ×1 | 2 | 400 |

## What it means for the server

A caster or a shooter needs free arms, so a click after the owner's draw but inside the server's was lost: others saw
nothing for up to 1000 ms (life staff in slot 1). `animation/arms.rs` now takes these times by weapon. A melee swing takes the
whole body and ends a draw at once, so melee lost no click; only the end of its draw was seen too late or too early.

## Not measured

These keep the time of the slot:

- draw standing: fire staff, sword and flail without a shield;
- draw in a crouch: all but greatsword, hatchet and fire staff; rising from lying down: all but greatsword and hatchet;
- sheathe: sword, rapier, sword or flail with a shield, spear, war hammer, great axe, bow.

Also not known:

- **Whether the owner can cast or shoot during a draw.** No probe has a click in one. The game's files mark
  `CanTransition_UpperBody` earlier than the measured end (0.367 s for the staffs, 0.667 s for ice and void, 0.433 s for the blunderbuss),
  so it may. The server still drops that click.
- When the weapon reaches the hands: the server keeps 533 ms in slot 1 and 167 ms in slot 2, and the files give each weapon its own.
- The owner drew a sword with a shield with 3081 and a flail with a shield with 3098; the server's table has 3217 and 2084.
- No live client has shown this change.
