---
id: pending-intranet-stability-fields
title: Record a crash marker and dates for pending state changes
area: docs
priority: later
state: dropped
blocked_by:
system:
sources: [platform/intranet/README.md]
---

The intranet stability page counts runs and lists blockers and crashes cleanly, but two record
gaps limit it: findings have no crash field, so crashes are found only by the word "crash" in a
finding title, and pending items have no date, so open blockers cannot be drawn over time.

Finished when a finding or run can mark a crash explicitly, and a pending item records when it
became blocked or closed, validated by `tools\blood.ps1 records check` and read by
`platform/intranet/src/stability.rs`.

## Notes

- Today the title filter catches two findings: `finding-2026-12-24-rejoin-crash` (crashes) and
  `finding-2026-10-25-world-entry-ladder-order` (crashed). A crash named only in body text is missed.
- A minimal record change could add an optional `crash: true` to findings or runs and optional
  dated entries in pending; both readers and the records tool would have to change together.
- Do not add a parallel structured file: keep one fact in one record (KNOWLEDGE.md).

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
