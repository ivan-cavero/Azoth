---
id: pending-territory-messages
title: Decode the rest of the territory and map messages
area: world-content
priority: later
state: dropped
blocked_by:
system:
sources: [research/docs/INTERACTION-DECOMP-PLAN.md:128, research/findings/2026-10-29-territory-families-enumeration.md]
---

Finished when both families have cards.

## Notes

- TerritoryInteractor (47) and TerritoryDetector (5) messages. First entry points are decoded without live records. State when collected: Atlas section 2528 keeps these rows partial; the plan says they need territory state. (`research/docs/INTERACTION-DECOMP-PLAN.md:128`)
- Open question from `finding-2026-10-29-territory-families-enumeration`: whether any of the decoded Territory layouts has a live record
- Open question from `finding-2026-10-29-territory-families-enumeration`: the remaining 35 TerritoryInteractor wires are undecoded
- Open question from `finding-2026-10-29-territory-families-enumeration`: the 3 remaining TerritoryDetector wires are `DEBUG_` wires

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
