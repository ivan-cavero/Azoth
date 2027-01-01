---
id: pending-mobs
title: Show creatures that live in the world
area: world-content
priority: later
state: open
blocked_by:
system:
sources: [user request 2026-12-22]
---

Finished when two clients see the same creature appear, walk, react, die and come back, and its state comes from the server.

## Notes

- NPC presence and movement have their own items: pending-world-entities and pending-npc-movement. This one is about behaviour and combat.
- Spawn places and creature rules come from the game data (pending-content-data).

- 2027-01-01 analysis ([finding](../findings/2027-01-01-mob-body-slice-and-state.md)): the asset
  catalog (`Engine.pak/assetcatalog.catalog`, 1,577,115 entries) maps slice GUIDs to paths;
  unique creature slices have sub `:2`, e.g. `slices/characters/turkey.dynamicslice`
  `AC1BA460-B4D7-53A3-AD65-2CA0CDE85624`. Replacing the test creature's GDE GUID with turkey
  and keeping the player state crashes the client (full record 90 and GDE+ALC); GDE only enters
  the world with no visible turkey. A real mob needs the creature's own replicated component
  state record and position source, not just the slice GUID;
  next: capture/decode a real creature state bundle or hook its slice.

- 2027-01-01 live ([run](../runs/run-20270101-turkey-test9.md)): the spawn test creature now uses
  the real `slices/characters/turkey.dynamicslice` body and is visible on both clients, walks
  and resets. A custom slice's state record uses that slice's component keys: the turkey
  ActionList/ALC component is key 2 (record-90 ALC is key 16), and its PositionInTheWorld state
  is not present; sending record-90 keys crashes the client. Next for this item: more creature
  slices and their keys, then damage, death and respawn.
