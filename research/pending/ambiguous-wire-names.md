---
id: pending-ambiguous-wire-names
title: Settle the wire names that share a GUID with another entry
area: reverse
priority: later
state: dropped
blocked_by:
system:
sources: [research/findings/2026-10-26-row-reader-ambiguity-fix.md, research/findings/2026-10-29-territory-families-enumeration.md]
---

Finished when each ambiguous row has one proven name or is marked as unresolvable.

## Notes

- Open question from `finding-2026-10-26-row-reader-ambiguity-fix`: Whether a Trait-named row (85 rows, 21 previously ambiguous) owns the GUID or whether the slot-scan message does is not established.
- Open question from `finding-2026-10-29-territory-families-enumeration`: `0xa88` cannot be named unambiguously because its GUID string is shared by two hooks

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
