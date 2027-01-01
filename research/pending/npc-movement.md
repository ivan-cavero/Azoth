---
id: pending-npc-movement
title: Move an NPC from the server and see it move
area: replication
priority: later
state: done
blocked_by:
system:
sources: [docs/archive/logs/roadmap.md:491, .azoth/NIGHT-PLAN.md:33]
---

Finished when a client shows it following the server's position.

## Notes

- Step 2 of the entity story: move the second entity from the server and confirm the client follows it, giving a synced NPC. State when collected: Needs a remote body that renders without the client-side shim; the real render route is still missing (docs/archive/logs/status.md:57). (`docs/archive/logs/roadmap.md:491`)
- F3: NPCs were visible in the lab. Check that their replicated state keeps updating. State when collected: No proof found; the Rust server does not replicate NPCs yet. (`.azoth/NIGHT-PLAN.md:33`)

- 2026-12-26: pending-remote-render-route is done. What is missing now is an entity the server owns.
- 2026-12-31: the server-owned test creature moves along its fixed route and both live clients follow its positions (probes agree within ~0.1 m) ([run](../runs/run-20261231-creature-live.md)). Body is the remote-player slice placeholder; a real NPC/creature slice is still open.


## Closed

- 2026-12-31: the server-owned Test Creature walks its route and both live clients follow its
  positions within ~0.1 m ([run](../runs/run-20261231-creature-live.md)). Body is a placeholder
  remote-player slice; real NPC/creature slices remain open.
