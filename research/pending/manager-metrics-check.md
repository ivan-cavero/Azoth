---
id: pending-manager-metrics-check
title: Compare the manager's metrics with the Windows tools
area: client-manager
priority: later
state: dropped
blocked_by:
system:
sources: [docs/plans/client-manager.md:82]
---

Finished when idle, one-client and three-client intervals are recorded beside Windows' own numbers.

## Notes

- Compare idle, one-client and three-client intervals with Performance Monitor, Task Manager and Resource Monitor. Also measure the manager's own cost with previews on and off. State when collected: metrics.rs collects the counters, but no validation record was found. (`docs/plans/client-manager.md:82`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
