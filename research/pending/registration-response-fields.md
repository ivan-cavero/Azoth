---
id: pending-registration-response-fields
title: Name four fields of the registration response (0x3)
area: protocol
priority: later
state: dropped
blocked_by:
system:
sources: [research/atlas/meanings.md:78]
---

Finished when f1, f2, f3 and f5 have a consumer, or a note that nothing reads them.

## Notes

- Wire 0x3: f1 u32, f2 u64, f3 32 bytes (session_token candidate, no consumer found), f5 four bools. Only f4 server_version is named. State when collected: Row says one field named; the registration card still marks f1-f3 as layout-only. (`research/atlas/meanings.md:78`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
