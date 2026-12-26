---
id: pending-server-zones-layers
title: Split one world into a coordinator, zones and layers
area: server-core
priority: later
state: blocked
blocked_by: pending-server-capacity
system: scale-soak
sources: [user request 2026-12-24]
---

Finished when players of one world run on several cores or machines, cross between zones without noticing,
and a run shows it.

## Notes

- 2026-12-24, decided by the owner: this is for later. Now there is one complete server.
- The idea: a main server owns accounts, the world and who is where. Under it, zones each run a part of the
  map, and layers are copies of a zone that is too full.
- What keeps it possible until then: game rules stay in `everfall-sim` without sockets, and a player's state
  does not depend on which process runs it.
- Open: how a player changes zone without a loading screen, and whether friends share a layer.
- 2026-12-26: [Original New World evidence](../docs/new-world-zones.md). Investigate authority and visibility now. Partition one simulation only after capacity measurements justify it. Optional future copies address crowding in the same area, not ordinary zone crossings. Do not require a client LayerId without wire evidence.
