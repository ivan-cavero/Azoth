---
id: pending-world-tick
title: Make the tick simulate the world and not only check movement
area: server-core
priority: later
state: dropped
blocked_by:
system:
sources: [docs/archive/logs/status.md:33]
---

Finished when a tick changes state other than position, and a client shows it.

## Notes

- At F3, `world_tick` only validated and logged movement, with no world or other-entity replication. State when collected: F5 and remote actors added per-peer state and record-90 replication, but no wider world simulation is recorded. (`docs/archive/logs/status.md:33`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
