---
id: pending-world-entities
title: Send the entities around the player
area: replication
priority: normal
state: done
blocked_by:
system:
sources: [research/docs/state-application.md:153, research/docs/AFTER-INGAME.md:78]
---

Finished when the server owns nearby entities and sends them as the player moves.

## Notes

- The server sends only the local player's bundle and remote-actor records. World entities, missing extents and layouts are still needed under interest management. State when collected: 384c3eeb adds remote actors only; I found no world-entity replication. (`research/docs/state-application.md:153`)
- Order-of-work step 5: the server owns nearby entities under interest management. State when collected: Only remote players within a 50-unit trial radius are tracked and sent. (`research/docs/AFTER-INGAME.md:78`)
- 2026-12-31: one server-owned entity (the spawn-zone test creature) is advanced by the world tick and sent to live observers inside a 20 u zone through the remote-actor record; both clients see it stand, move, leave and rejoin with one actor GUID ([run](../runs/run-20261231-creature-live.md), [finding](../findings/2026-12-31-test-creature-zone.md)). World objects and real entity extents/layouts remain later work.


## Closed

- 2026-12-31: one server-owned test creature is advanced by the world tick and replicated into its
  spawn zone for live observers (stands, walks its fixed route, leaves and rejoins with one actor
  GUID); the world server owns nearby entity presence ([run](../runs/run-20261231-creature-live.md)).
  World objects, extents and layouts remain later work.
