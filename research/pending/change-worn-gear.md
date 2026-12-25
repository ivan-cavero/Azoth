---
id: pending-change-worn-gear
title: Change what a player wears while it plays
area: inventory
priority: next
state: open
blocked_by:
system: inventory-equipment
sources: [user request 2026-12-24, run-20261224-own-outfits, run-20261225-change-gear, run-20261225-shield-and-bag]
---

A player puts on and takes off items from the menu, and both clients show it
([run](../runs/run-20261225-change-gear.md)). Finished when the points below are done.

1. **Animations by weapon.** The server draws every first weapon as a greatsword and every second one as a musket.
   The numbers of the others on the wire are not known.
2. Entering again from the menu, after the client left by itself, stays loading.
3. The server works out both weights and the load class ([rule](../findings/2026-12-24-worn-weight-rule.md)), for the
   dodges by load ([movement-set](movement-set.md)).
4. Moving a stack inside the bag, dropping, 0x4e5 (all off). Drag to a slot, rings and a full bag work
   ([run](../runs/run-20261225-shield-and-bag.md)).
5. The armour panel counts one worn piece and not the sum.
6. Ammunition: this client seems to shoot without it. The owner decides if ours should use it up.

Not now (owner, 2026-12-24): keeping it. A player's items live in the server's memory and start again from
`.azoth/wardrobe/`. One central database comes later, for characters, items and progress together. After that the
effect of perks, and weapon abilities.
