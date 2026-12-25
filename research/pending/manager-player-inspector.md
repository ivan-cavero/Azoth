---
id: pending-manager-player-inspector
title: Click a player on the console's map to see what the server knows of it
area: client-manager
priority: normal
state: open
blocked_by:
system: admin
sources: [user request 2026-12-25]
---

On the map of the Everfall Console a click on a player opens a panel, live, with what the server holds:

1. Worn items with icon and name, the weapon in the hand, and the load.
2. The backpack: items, quantities, weight, places used of 500.
3. Position, posture, what its body does, stamina, delay of its connection.
4. Later, when the server has them: health, loaded shots, cooldowns, effects.

How: the server gives one player on request, when a panel is open, and not all of them every second. Reading must never
hold the world tick. Names and icons come from the catalogue the intranet uses.

Only to look, at first. Giving or taking items is another step, with its own permission and a record of who did it.
Local only, as the console is today.
