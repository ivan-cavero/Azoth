---
id: pending-mobs
title: Show creatures that live in the world
area: world-content
priority: later
state: blocked
blocked_by: pending-world-entities and pending-npc-movement
system:
sources: [user request 2026-12-22]
---

Finished when two clients see the same creature appear, walk, react, die and come back, and its state comes from the server.

## Notes

- NPC presence and movement have their own items: pending-world-entities and pending-npc-movement. This one is about behaviour and combat.
- Spawn places and creature rules come from the game data (pending-content-data).
