---
id: pending-equip-fields
title: Name the fields of the equip request (0xf37)
area: inventory
priority: later
state: dropped
blocked_by:
system:
sources: [research/docs/INTERACTION-DECOMP-PLAN.md:114, research/findings/2026-10-28-f37-equip-layout-and-trigger.md]
---

Finished when field_c, field_d, field_e and field_g have a name backed by two different actions.

## Notes

- 0xf37 field_c, field_d, field_e and field_g are positional names; only the 16-byte item id is identified. State when collected: The atlas says the field meanings are still unnamed. (`research/docs/INTERACTION-DECOMP-PLAN.md:114`)
- Open question from `finding-2026-10-28-f37-equip-layout-and-trigger`: which UI control runs `FUN_1469229c0`, the handler that did not fire on the measured double-click path
- Open question from `finding-2026-10-28-f37-equip-layout-and-trigger`: whether the replay inventory holds an equippable item
- Open question from `finding-2026-10-28-f37-equip-layout-and-trigger`: whether the shield-onto-weapon-slot drag in attempt #5 was a slot-type mismatch

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
