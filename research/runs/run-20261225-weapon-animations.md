---
id: run-20261225-weapon-animations
date: 2026-12-25
title: Others see the animations of the weapon a player holds
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 47d9414f56e61f4022f4fad5a931d3b68c6deb6dcc98b83d7b784ae6733e297e
folder: .azoth/logs/runs/run-20261225-weapon-animations
findings: [finding-2026-12-25-weapon-mannequin-fragments-and-tags, finding-2026-12-25-slayer-sequence-id-is-a-table-index, finding-2026-12-25-input-frame-hit-lists]
---

## Question

With any weapon worn, does the other client play the same sequences as the owner's own client?

## Setup

Two private clients, both read at once with `everfall-probe input-timeline`. The same 68 steps each
round: draw, tap, run, back, aside, jump, attack, heavy, block, dodge, crouch, with both weapons.
The first round had no running jump. Easy Anti-Cheat was not running. The server's hash is that of round 5.

| Round | A | B |
| --- | --- | --- |
| r1 | sword and shield, bow | spear, musket |
| r2 | sword and shield, fire staff | war hammer, ice gauntlet |
| r3 | flail and shield, great axe | ice gauntlet, blunderbuss |
| r4 | rapier, life staff | war hammer, void gauntlet |
| r5 | flail and shield, spear | rapier, life staff |

## Result

- Standing, running, going aside, jumping, crouching, melee attacks and melee block: the other client plays the owner's
  sequence for every weapon above, apart from single short steps and the points below.
- Pictures of r5 in both directions show the same weapon, shield and pose (`r5-near-first.png`, `r5-near-second.png`).
- A sword or a flail with a shield has sequences of its own (`..._offhand_..._shield_oh`). Four numbers of
  the flail were read from the owner, because the files lead to others.
- **Failed first, r2**: the server disconnected B 1.5 s after it shot the ice gauntlet. It could not read the
  list of shots, took the camera for the player's place and counted 20 violations. Now an input that cannot be
  read is no claim, and shots are read. No disconnection in r3 to r5, and no unread input in r4 and r5.
- **Failed first, r4**: a player who crouched on a slope was seen crouched after getting up. The camera sinks 0.2 units
  on a slope, and the server took the crouch for lying down. The check now knows how far the camera had sunk. Not
  seen again in r5; a test holds the measured heights.
- One start in r4 stayed at the loading screen for over 5 minutes, and the next start worked. Cause not known.

## Still different

- Dodges: the owner plays `dodge_roll_fast_*`, `dodge_roll_*` or `dodge_roll_slow_*`. A changed between fast and
  slow with its gear, so the load should decide; the server always sends the middle one.
- Aim, shots and reload are not shown: bow 4719, musket 73 and 887 then 1715, blunderbuss 96 and 95, fire staff
  131 and 3949, life staff 933, 139 and 140, ice 3623, 103 and 2617, void 115, 118 and 119. The right button of
  bow, musket and blunderbuss aims, and the others see a block.
- The third attack of the flail and of the spear starts the chain again for the owner in the time of this plan.
- More than 50 units away the server removes the player from the other client. The probe then still
  reads the old body; whether the client removes it from the screen was not looked at.

## Not tested

The hatchet and the greatsword again, a flail or rapier without anything in the other hand, changing a weapon
during a round, and more than two players.
