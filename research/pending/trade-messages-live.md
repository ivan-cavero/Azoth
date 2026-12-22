---
id: pending-trade-messages-live
title: Match the trading-post and player-trade messages to live records
area: economy
priority: later
state: blocked
blocked_by: the server has no listings or currency yet
system:
sources: [research/docs/INTERACTION-DECOMP-PLAN.md:102]
---

Finished when item, price and quantity are named from a live record.

## Notes

- 0x1b7 (25 B), 0x7a, 0x106a and 0x1ef are decoded statically. Name item, price and quantity against live records. State when collected: The plan says it needs a listing and currency state first; the atlas rows are partial. (`research/docs/INTERACTION-DECOMP-PLAN.md:102`)
