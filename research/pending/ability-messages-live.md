---
id: pending-ability-messages-live
title: Confirm the ability and pool-point messages live
area: combat
priority: normal
state: open
blocked_by:
system: abilities-attributes
sources: [research/docs/INTERACTION-DECOMP-PLAN.md:118, research/findings/2026-10-29-ability-progression-entry-layouts.md, finding-2026-12-26-ability-and-mastery-message-layouts, finding-2026-12-26-ability-component-state-and-mapped-abilities]
---

Finished when 0xb29, 0xa8d, 0x458, 0x47e, 0xba, 0xb2a and 0x8d3 have a live record each, and the state each one
changes is named.

## Notes

- Static layouts now known (2026-12-26, [finding](../findings/2026-12-26-ability-and-mastery-message-layouts.md)):
  - `0xb29` RequestApplyAbilityPoints: shared 16-byte head only.
  - `0x8d3` RequestRefundSpentPoints: shared 16-byte head only (same writer/reader pair 0x14259f170/0x14259f180).
  - `0x458` RequestAssignPoolPoints: 28 B = head + three u32 BE.
  - `0xa8d` RequestChangeMappedAbility: 26 B = head + u16 BE + two u32 BE.
  - `0x47e` RequestChangeSelectedTable: 18 B = head + u16 BE table index; apply sets component +0x698/+0x684.
  - `0xba` RequestMasteryTreeRespec: 19 B = head + u16 BE + bool byte.
  - `0xb2a` MasteryTreeRespecResponse: 21 B = head + bool byte + u32 BE table index; apply validates and selects the table.
- `0xb29`, `0x8d3` and `0x458` still have no live record; now `0x47e`, `0xba`, `0xb2a` and `0xa8d` do not either.
- Open question from `finding-2026-10-29-ability-progression-entry-layouts`: whether a live record matches any of
  these layouts; also name the fields of `0xba`/`0xb2a` and which AbilityComponent/CategoricalProgression state members
  change.
