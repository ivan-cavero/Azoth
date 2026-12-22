---
id: pending-world-entities
title: Send the entities around the player
area: replication
priority: normal
state: open
blocked_by:
system:
sources: [research/docs/state-application.md:153, research/docs/AFTER-INGAME.md:78]
---

Finished when the server owns nearby entities and sends them as the player moves.

## Notes

- The server sends only the local player's bundle and remote-actor records. World entities, missing extents and layouts are still needed under interest management. State when collected: 384c3eeb adds remote actors only; I found no world-entity replication. (`research/docs/state-application.md:153`)
- Order-of-work step 5: the server owns nearby entities under interest management. State when collected: Only remote players within a 50-unit trial radius are tracked and sent. (`research/docs/AFTER-INGAME.md:78`)
