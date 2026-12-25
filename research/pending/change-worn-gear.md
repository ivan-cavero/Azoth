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
2. Entering again from the menu stays loading: [menu-reenter-stuck](menu-reenter-stuck.md).
3. The server works out both weights and the load class ([rule](../findings/2026-12-24-worn-weight-rule.md)), for the
   dodges by load ([movement-set](movement-set.md)).
4. Moving a stack inside the bag, dropping, 0x4e5 (all off). Drag to a slot, rings and a full bag work
   ([run](../runs/run-20261225-shield-and-bag.md)).

Ammunition is endless, as in the original since its Season of Opportunity (owner, 2026-12-25); the server keeps the
loaded shots ([server-side-shots](server-side-shots.md)).

Not now (owner, 2026-12-24): keeping it. A player's items live in the server's memory and start again from
`.azoth/wardrobe/`. One central database comes later, for characters, items and progress together. After that the
effect of perks, and weapon abilities.
