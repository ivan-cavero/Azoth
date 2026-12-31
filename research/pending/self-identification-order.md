---
id: pending-self-identification-order
title: Confirm the order of the fields in the self-identification (0x65c)
area: world-entry
priority: later
state: dropped
blocked_by:
system:
sources: [research/atlas/meanings.md:3921, research/findings/2026-10-26-0x65c-grid-body-measured.md]
---

Finished when each part of the prefix and the tail maps to a member the client reads.

## Notes

- Which decoded struct member each part of the 135-byte prefix and 27-byte tail of 0x65c maps to, and in what order. Handler FUN_146455ec0, struct 0x38 bytes. State when collected: The grid is placed, but I found no closing note for the prefix/tail order; line 3940 still lists field order as owed. (`research/atlas/meanings.md:3921`)
- Open question from `finding-2026-10-26-0x65c-grid-body-measured`: What are the 107 unnamed measured bytes at prefix offset 0x19 and the 2 unexplained bytes at 0x85?
- Open question from `finding-2026-10-26-0x65c-grid-body-measured`: Which of the two 16-byte identity slots (prefix GUID or tail GUID) does the client actually consume?

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
