---
id: pending-storage-messages-live
title: Confirm the inventory and storage messages live
area: inventory
priority: later
state: open
blocked_by:
system:
sources: [research/docs/INTERACTION-DECOMP-PLAN.md:129]
---

Finished when the server grants an item and the client's queries about it are recorded.

## Notes

- Inventories (11) and GlobalStorage (15). QueryInventories 0x169d is static only; the server must grant items before the bytes mean anything. State when collected: The atlas marks 0x169d partial; the plan says these need server state first. (`research/docs/INTERACTION-DECOMP-PLAN.md:129`)
