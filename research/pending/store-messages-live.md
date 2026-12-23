---
id: pending-store-messages-live
title: Match the store messages to live records
area: economy
priority: later
state: blocked
blocked_by: the server does not grant entitlements yet
system:
sources: [research/docs/INTERACTION-DECOMP-PLAN.md:81, research/findings/2026-10-29-entitlement-store-entry-layouts.md]
---

Finished when a purchase has been recorded and the elements inside 0xc36 have a shape.

## Notes

- 0xc36, 0x382, 0xc2e, 0xc30 and 0x1914 are decoded statically. Drive a purchase; the 0xc36 nested container element shapes are still unknown. State when collected: The plan expects this to be gated on server-granted entitlement state; the atlas rows are partial. (`research/docs/INTERACTION-DECOMP-PLAN.md:81`)
- Open question from `finding-2026-10-29-entitlement-store-entry-layouts`: all field semantics (names are positional)
- Open question from `finding-2026-10-29-entitlement-store-entry-layouts`: the `0xc36` nested-container element shapes beyond the listed sub-fields
