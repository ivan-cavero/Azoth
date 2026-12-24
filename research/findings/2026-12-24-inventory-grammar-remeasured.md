---
id: finding-2026-12-24-inventory-grammar-remeasured
date: 2026-12-24
title: The inventory response grammar measurement is already pinned by the inventory module and its tests
status: current
replaced_by:
evidence: [capture]
builds: []
wires: [0x16a0]
functions: []
cards: [msg.inventories-on-query-inventories]
runs: []
source: scripts/measure/measure-inventory-grammar.py
---

## The inventory response grammar measurement (2026-12-24)

The deleted `scripts/measure/measure-inventory-grammar.py` re-read the two committed
`0x16a0` bodies from the replay corpus and printed:

- `0x28_T0x16a0_R.bin`: 153 bytes, 0 entry markers (`00 01 82 5a`).
- `0x29_T0x16a0_R.bin`: 99,819 bytes, 428 marker occurrences, 427 marker-to-marker
  gaps: min 231, max 233, most common `[(233, 338), (232, 79), (231, 10)]`.
- Claimed entry start (`marker - 68`): first 100, min 100, 0 negatives; the bytes at
  the first claimed start begin `w-world|` followed by zero padding; all 428 claimed
  starts are inside the body.
- The script read the u32 at `marker + 4` as the type-name length and printed 0;
  the type-name length is the following `u8` at `marker + 8`, already corrected in
  `services/world/src/azoth_world/inventory.py`.

It answered no open question and was deleted rather than ported: `inventory.py`'s
2026-10-22 re-measurement and `services/world/tests/test_inventory.py` already pin the
same two forms, the 428 entries, the 231..233 stride range and the byte-exact
round trip of every captured entry.
