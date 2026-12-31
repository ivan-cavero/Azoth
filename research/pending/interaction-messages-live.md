---
id: pending-interaction-messages-live
title: Record the messages each panel sends when the player acts in it
area: protocol
priority: later
state: dropped
blocked_by:
system:
sources: [docs/archive/logs/status.md:72, docs/archive/logs/interaction-contract.md:77, research/docs/INTERACTION-DECOMP-PLAN.md:20]
---

Finished when each of the twelve menus has a run with a real action, and its messages have live evidence.

## Notes

- Interaction layouts are mostly `partial`: writer and reader agree but there is no live record. Plan is research/docs/INTERACTION-DECOMP-PLAN.md. State when collected: STATUS states no live record exists; whether official servers are required is not stated. (`docs/archive/logs/status.md:72`)
- L5: opening a panel is not acting. The S1 surfaces and L4 menus (company, journal, mount, character, map markers, activities, season, store) need the messages sent on real actions; 12 menus map to 564 C2S messages. State when collected: STATUS says interaction layouts are mostly partial, with no live record; plan in research/docs/INTERACTION-DECOMP-PLAN.md. (`docs/archive/logs/interaction-contract.md:77`)
- Apply the five-step method to the client messages behind the twelve menus. Entry points are decoded; long tails remain, including 0x101e, 0x1555 and 0x1a0b. State when collected: The atlas decodes many entry points, not the full set; 0x1a0b is explicitly marked not decoded. (`research/docs/INTERACTION-DECOMP-PLAN.md:20`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
