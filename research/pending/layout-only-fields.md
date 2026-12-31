---
id: pending-layout-only-fields
title: Name the fields we can read but not explain
area: protocol
priority: later
state: dropped
blocked_by:
system:
sources: [docs/archive/logs/1.460-frontier.md:122, research/findings/2026-10-31-four-refused-inbound-recovered.md, research/findings/2026-11-06-next-real-body-requests.md, research/findings/2026-11-09-0xca4-notification-map.md]
---

Finished when no field used by a simulation rule is `layout-only`.

## Notes

- L24 item 3: name blocks of the remaining layout-only fields whenever a simulation rule needs them. L17 counted 24 known against 63 layout-only. State when collected: 63 concept cards still contain layout-only; the generated meanings table has 156 matching lines. (`docs/archive/logs/1.460-frontier.md:122`)
- Open question from `finding-2026-10-31-four-refused-inbound-recovered`: field meanings (what the bytes say) remain unnamed
- Open question from `finding-2026-11-06-next-real-body-requests`: What the layout-only fields mean: `0xf37`'s three `u32` and bool, and `0x8f9`'s `unlock_token`, two `u64`, `u16` and `u32`.
- Open question from `finding-2026-11-09-0xca4-notification-map`: The meanings of the ten notification keys and their small values remain unmeasured.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
