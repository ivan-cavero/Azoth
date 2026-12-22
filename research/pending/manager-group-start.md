---
id: pending-manager-group-start
title: Start several clients with one action
area: client-manager
priority: normal
state: open
blocked_by:
system:
sources: [docs/plans/client-manager.md:116]
---

Finished when a preset starts its clients, and one failure can be retried without touching the others.

## Notes

- One click starts a batch with limited concurrency, deduplicated clicks, partial failure and retry of only the failed client. State when collected: The Action enum has per-slot Start only; no group action was found. (`docs/plans/client-manager.md:116`)
