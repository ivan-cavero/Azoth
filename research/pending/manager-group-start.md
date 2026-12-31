---
id: pending-manager-group-start
title: Start several clients with one action
area: client-manager
priority: later
state: dropped
blocked_by:
system:
sources: [docs/plans/client-manager.md:116]
---

Finished when a preset starts its clients, and one failure can be retried without touching the others.

## Notes

- One click starts a batch with limited concurrency, deduplicated clicks, partial failure and retry of only the failed client. State when collected: The Action enum has per-slot Start only; no group action was found. (`docs/plans/client-manager.md:116`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
