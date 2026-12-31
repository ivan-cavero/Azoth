---
id: pending-storage-messages-live
title: Confirm the inventory and storage messages live
area: inventory
priority: later
state: dropped
blocked_by:
system:
sources: [research/docs/INTERACTION-DECOMP-PLAN.md:129, research/findings/2026-10-28-inventories-query-0x169d-layout.md, research/findings/2026-11-09-0x1b88-empty-broadcast-23.md]
---

Finished when the server grants an item and the client's queries about it are recorded.

## Notes

- Inventories (11) and GlobalStorage (15). QueryInventories 0x169d is static only; the server must grant items before the bytes mean anything. State when collected: The atlas marks 0x169d partial; the plan says these need server state first. (`research/docs/INTERACTION-DECOMP-PLAN.md:129`)
- Open question from `finding-2026-10-28-inventories-query-0x169d-layout`: What `field_c` and the nested container's parts mean; the text says the field meanings are unnamed.
- Open question from `finding-2026-11-09-0x1b88-empty-broadcast-23`: Whether the 23 dispatch failures are caused by the zero target id is a correlation, not a proven cause.
- Open question from `finding-2026-11-09-0x1b88-empty-broadcast-23`: The non-empty 0x18-byte element layout is unmeasured.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
