---
id: run-20261225-change-gear
date: 2026-12-25
title: Can a player change its gear while it plays, and does the other see it?
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: c36ed5f043b2f874b13e7c1642fe2cc538beff30c0fc936d9afad7b325f132f8
folder: .azoth/logs/runs/run-20261225-change-gear
findings: [finding-2026-12-25-live-gear-change, finding-2026-12-24-worn-weight-rule, finding-2026-12-24-backpack-and-equip-request]
---

## Question

With a small backpack of our own, can a player put on and take off items while it plays, and does the other player
see each change?

## Setup

- Two private clients on one PC, 1280x720, all Low. Easy Anti-Cheat not running.
- The backpack of `.azoth/wardrobe/default.txt`: 21 items, one plate chest with four perks we chose.
- Three builds of the server, each fixing what the one before showed: `fcb43ff2`, `9ddf66e1`, `c36ed5f0`.

## Result

- The bag shows the 21 items and 86.3 instead of 860.2. The four chosen perks are in the tooltip.
- Plate chest on: accepted, the old chest is back in the bag, the load goes from `Ligero` 12.7 to `Media` 20.2.
- Greatsword for the bow in the first weapon slot: accepted, the other player sees it on the back.
- First build: the other player went on seeing the old chest. The lists for others kept change number 6. With the
  number of the inventory they see it at once (second build).
- Second build: an item taken off went to the bag but stayed on the body, on both screens. With an empty item in
  that slot it goes (third build). A: 12.7 to 11.2. B: 31.4 to 26.7.
- Both directions seen: `sheet.png`, `sheet-2.png`. The lamp on A's head is one behind it.

## Not tested

- Drag and drop, a full backpack, a refused request, rings and ammunition, a third player who enters after a change.
- An item changed with the weapon drawn: the owner's paperdoll goes out with the captured weapon maps.
- B's panel shows 0 for physical and elemental armour although it wears plate. A's went up by 456 with one piece.
