---
id: pending-contract-lookups
title: Answer contract lookups from server state
area: economy
priority: later
state: dropped
blocked_by:
system:
sources: [research/docs/AFTER-INGAME.md:40, research/findings/2026-11-09-0x8e6-answer-to-0x9fc.md]
---

Finished when 0x9fc gets a 0x8e6 built by the Rust server, and a client accepts it.

## Notes

- 0x9fc LookupContractsByParticipant expects 0x8e6. Python replays a captured answer. State when collected: Both layouts have cards, but the Rust dispatcher does not reference 0x9fc. (`research/docs/AFTER-INGAME.md:40`)
- Open question from `finding-2026-11-09-0x8e6-answer-to-0x9fc`: Whether the echoed 16-byte id names the looked-up participant or the caller is not measured.
- Open question from `finding-2026-11-09-0x8e6-answer-to-0x9fc`: What a non-empty reply looks like is unmeasured.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
