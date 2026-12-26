---
id: run-20261224-own-outfits
date: 2026-12-24
title: Can two players wear different gear, and does each see the other's?
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 6269e47c416fa7f5777cd50cb6cca914f91e354d7aca6d279ea7caaa8705b10e
folder: .azoth/logs/runs/run-20261224-own-outfits
findings: [finding-2026-12-24-paperdoll-private-group-and-worn-items]
---

## Question

Which item is each number of the paperdoll state? With that, can the server dress each player, for the player
itself and for others?

## Setup

- Two private clients on one PC, 1280x720, all Low. Easy Anti-Cheat not running.
- First client A alone on the old server, the pointer over each worn item, to read its name.
- Then the new server: A with the captured outfit under our numbers, B with `.azoth/wardrobe/Azoth_Dev_2.txt`
  (five pieces of `Heavy*_PlateDropT5`, a Legion greatsword, a hatchet, no shield).

## Result

- Before, the numbers of the capture named other items in our client: a musket in the chest slot, gloves in the
  amulet's, a chest piece in the ring's. This is why the player had a bare chest.
- An item's number is its row, from 1, in all item tables one after another. The captured numbers are 5 lower
  than ours. That the capture is of another game version is inferred.
- With 5 added, every item of A is in a slot of its kind. The client calls A's load `Ligero`, 12.7, and B's
  `Pesado`, 31.4; before it was `Media`, 19.8, for both. Gear score 658 and 620.
- Each player sees its own outfit, and the other's camera shows the same clothes and weapons, in both
  directions (`close.png`, `both.png`).
- The bow and the sword are in A's hand on both screens (`weapons.png`).
- **Wrong**: with the sword in the hand A carries the shield on the arm, and B sees it on A's back.

## Not tested

- A change while both are in the world: an outfit is read when a player connects.
- Dodges with the new loads. Perks of a new item: they are sent empty. Items of the tables after `named`.
- Attacks and guard with the bow and the sword; others may see the animations of the old weapons.
