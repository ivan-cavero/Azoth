---
id: pending-registration-request-fields
title: Decode the rest of the registration request (0x13)
area: protocol
priority: later
state: dropped
blocked_by:
system:
sources: [research/atlas/meanings.md:79]
---

Finished when the whole request of about 2.7 KB is laid out.

## Notes

- Only the identity prefix is laid out. Unknown: the 32-byte prelude (flow.world-entry.registration-request.prelude), everything after character_id, and the later chunks of the ~2.7 KB request. State when collected: Row status is 'identity prefix measured'; the remainder is explicitly not modelled. (`research/atlas/meanings.md:79`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
