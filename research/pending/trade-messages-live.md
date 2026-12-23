---
id: pending-trade-messages-live
title: Match the trading-post and player-trade messages to live records
area: economy
priority: later
state: blocked
blocked_by: the server has no listings or currency yet
system:
sources: [research/docs/INTERACTION-DECOMP-PLAN.md:102, research/findings/2026-10-29-p2p-trade-entry-layouts.md, research/findings/2026-10-28-trading-post-transaction-0x1b7-layout.md]
---

Finished when item, price and quantity are named from a live record.

## Notes

- 0x1b7 (25 B), 0x7a, 0x106a and 0x1ef are decoded statically. Name item, price and quantity against live records. State when collected: The plan says it needs a listing and currency state first; the atlas rows are partial. (`research/docs/INTERACTION-DECOMP-PLAN.md:102`)
- Open question from `finding-2026-10-29-p2p-trade-entry-layouts`: whether a live record matches any of the three trade layouts
- Open question from `finding-2026-10-29-p2p-trade-entry-layouts`: the field meanings beyond positional names
- Open question from `finding-2026-10-28-trading-post-transaction-0x1b7-layout`: What `field_c`, `field_d` and `field_e` mean; the text says the field meanings are unnamed.
