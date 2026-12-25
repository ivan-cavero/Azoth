---
id: pending-change-worn-gear
title: Change what a player wears while it plays
area: inventory
priority: next
state: open
blocked_by:
system: inventory-equipment
sources: [user request 2026-12-24, run-20261224-own-outfits, run-20261225-change-gear]
---

A player puts on and takes off items from the menu, and both clients show it
([run](../runs/run-20261225-change-gear.md)). Finished when the points below are done.

1. **The shield.** With a one-handed weapon in the hand, others see it on the back: it needs its bit (27) in
   `item_slots_attachment_status`. The server does not know yet which weapon a slot holds, so poses and attacks
   are still those of the two old weapons.
2. The owner's lists go out with the captured weapon maps. See what a change does with the weapon drawn.
3. The server works out both weights and the load class ([rule](../findings/2026-12-24-worn-weight-rule.md)), for the
   dodges by load ([movement-set](movement-set.md)).
4. Drag and drop, double click, moving inside the bag, a full bag, rings, ammunition, 0x4e5 (all off).
5. B's panel shows 0 armour with plate on. Find out why.

Not now (owner, 2026-12-24): keeping it. A player's items live in the server's memory and start again from
`.azoth/wardrobe/`. One central database comes later, for characters, items and progress together. After that the
effect of perks, and weapon abilities.
