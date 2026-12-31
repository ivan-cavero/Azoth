---
id: pending-fragment-application
title: Prove how the client applies an update to something that already exists
area: replication
priority: later
state: dropped
blocked_by:
system:
sources: [docs/archive/logs/roadmap.md:198, docs/archive/logs/status.md:63, research/docs/state-application.md:109]
---

Finished when one server update is followed to a changed client field, and remove-then-insert has been tried.

## Notes

- Component maps FUN_1415e5140 and FUN_1415e68b0 are first-write-wins. Try removing then reinserting the key (AOI registry has `replica_portrayal_remove`) or a delta/update message, not another payload shape. State when collected: Player position was later closed, but no run of this experiment is recorded; first-write-wins remains open in docs/archive/logs/status.md:63. (`docs/archive/logs/roadmap.md:198`)
- Directly measure how the client applies streamed fragments, given the first-write-wins component maps. State when collected: Listed as still open in STATUS Next. (`docs/archive/logs/status.md:63`)
- No evidence links a stream record or fragment to a client field change. First-write-wins behaviour of direct fragment application is unresolved. State when collected: STATUS still lists direct stream/fragment application (first-write-wins). (`research/docs/state-application.md:109`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
