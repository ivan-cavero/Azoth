---
id: pending-remote-motion-actions-gaps
title: Show another player's jumps, dodges and the attacks of every weapon
area: replication
priority: next
state: open
blocked_by:
system:
sources: [finding-2026-12-24-slayer-state-chooses-the-motion, finding-2026-12-25-slayer-sequence-id-is-a-table-index, pending-camera-distance, pending-players-see-each-other]
---

Finished when, with two clients side by side and the camera normal, every player's body matches its
local animation and stays on the ground for standing, slow walk, run, strafe, stop, jump, dodge and
attack, with no visible flicker or vertical drift, measured by a recorded run and pictures.

## Reported by the user, 2026-12-24 (live two clients)

- Attacks are not synchronised. The other client keeps the old pose; the server sees an attack as
  movement and emits steps/run.
- Moving slowly: the remote body runs instead of walking.
- Small steps: the remote body plays a run start/stop or hops without the local player really
  moving that way.
- Fast movement around: the remote body is not glued to the ground; it goes up and down, and with
  continued movement can climb upwards.
- Position flickers: the remote body sometimes recalculates/jumps position.
- Dodge/rolls are not reproduced.

## Done, 2026-12-24 (`run-20261224-input-timeline`)

- Attacks, heavy attacks, block, crouch, drawing, inventory, small steps, runs and backing away come
  from the player's own actions. 93 to 99 % of the time others see the owner's sequence.
- The body stays on the ground: height error 0.09 units in 95 % of the steps, was 0.93.
- No more jumps back and forth: place error 0.09 units in 95 % of the steps, was 0.99, at a steady
  delay of about 0.2 s.

## Done, 2026-12-24 (`run-20261224-jump-dodge`)

- Jump and dodge: the backpack was too heavy. Both work now, and the other client shows them.
- The inventory turns the player for others as it does on their own screen.
- A client that draws 5 times per second no longer looks left behind, and a player who falls off
  something comes down.

## Done, 2026-12-25 (`run-20261225-weapon-animations`)

- Every weapon has its own sequences, also a sword or a flail with a shield. `everfall-pak weapon-anims` writes them
  from the game's files and a dump of the live table (`reverse\client-map\read-sequences.ps1`).
- A shot no longer disconnects the player, and a crouch on a slope is no longer taken for lying down.

## Left

- Falls and climbing over things. Both were seen (states 12 and 10), and others see the player stand.
  A jump that lands on something ends too late for others.
- The first weapon's dodge to the right, most of its landings, diagonal dodges, and how fast stamina
  comes back.
- Ranged and magic weapons: others see no aim, shot or reload, and the right button of bow, musket and blunderbuss
  shows a block. Their numbers were measured
  ([run](../runs/run-20261225-weapon-animations.md)); the server needs the loaded shots first
  ([server-side-shots](server-side-shots.md)).
- 2026-12-25 static: the reload and aim actionlists are mapped (reload 1.0 s default, 0.66 s 1H_Ranged;
  aim uses the aim tag), and the shot body is the 192-byte list 2 of 0x635
  ([shot record](../findings/2026-12-25-shot-record-and-ammo.md)). The shot fields are partly named
  ([field meanings](../findings/2026-12-25-shot-field-meanings.md)). Which input bit is reload and whether aim is bit 126 remain unverified.
- When the attacks of a flail and a spear start their chain again.
- Slow walk: no key for it was found.
- A run up a high step shows up to 0.45 units too low for under half a second.
