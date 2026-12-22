---
id: pending-objective-state-beyond-tracked
title: Update more objective state than the tracked list
area: objectives
priority: normal
state: open
blocked_by:
system:
sources: [STATUS.md:63]
---

Finished when the server sends an update that changes the number of entries, and the client shows it.

## Notes

- The trial replaces only `trackedObjectives`, the entry snapshot is fixed, and `emit` refuses count-based corrections. State when collected: Stated as a current limitation in STATUS Next. (`STATUS.md:63`)
