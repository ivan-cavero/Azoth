---
id: pending-contract-lookups
title: Answer contract lookups from server state
area: economy
priority: normal
state: open
blocked_by:
system:
sources: [research/docs/AFTER-INGAME.md:40]
---

Finished when 0x9fc gets a 0x8e6 built by the Rust server, and a client accepts it.

## Notes

- 0x9fc LookupContractsByParticipant expects 0x8e6. Python replays a captured answer. State when collected: Both layouts have cards, but the Rust dispatcher does not reference 0x9fc. (`research/docs/AFTER-INGAME.md:40`)
