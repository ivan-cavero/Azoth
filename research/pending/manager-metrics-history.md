---
id: pending-manager-metrics-history
title: Keep the history of the metrics
area: client-manager
priority: later
state: dropped
blocked_by:
system:
sources: [docs/plans/client-manager.md:81]
---

Finished when a past run can be opened and its peaks read.

## Notes

- Store series with source, unit and validity; add efm metrics --follow, per-process and per-engine breakdown, p95, peaks, disk latency and network. State when collected: The window keeps 90 s of graphs in memory; no stored series was found. (`docs/plans/client-manager.md:81`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
