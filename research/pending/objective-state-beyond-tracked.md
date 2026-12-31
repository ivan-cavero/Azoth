---
id: pending-objective-state-beyond-tracked
title: Update more objective state than the tracked list
area: objectives
priority: later
state: dropped
blocked_by:
system:
sources: [docs/archive/logs/status.md:63, research/findings/2026-11-02-type-3857-body-parses.md, research/findings/2026-11-03-tracked-completed-objective-layouts.md]
---

Finished when the server sends an update that changes the number of entries, and the client shows it.

## Notes

- The trial replaces only `trackedObjectives`, the entry snapshot is fixed, and `emit` refuses count-based corrections. State when collected: Stated as a current limitation in STATUS Next. (`docs/archive/logs/status.md:63`)
- Open question from `finding-2026-11-02-type-3857-body-parses`: What do the active-objective and task-state element fields, including the four zero-or-one bytes per element, mean?
- Open question from `finding-2026-11-03-tracked-completed-objective-layouts`: What sets the reconciliation/readiness state around `+0x5b8` (the enabling write remains unknown)?
- Open question from `finding-2026-11-03-tracked-completed-objective-layouts`: How does the optional member counter progress during tracked full replacement?
- Open question from `finding-2026-11-03-tracked-completed-objective-layouts`: Whether the readiness check and rendered result hold on stock (unverified on stock)?
- Open question from `finding-2026-11-03-tracked-completed-objective-layouts`: What maps completed objectives, if anything (no completed-objective mapping is implied)?

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
