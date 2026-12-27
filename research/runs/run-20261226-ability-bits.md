---
id: run-20261226-ability-bits
date: 2026-12-26
title: Three ability input bits match the static button indexes
result: inconclusive
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server:
folder: .azoth/logs/runs/run-20261226-ability-bits
findings: [finding-2026-12-26-ability-component-state-and-mapped-abilities]
---

## Question

Which action bits of `0x635` does the client set for the ability keys, and are they the button indexes 402, 115
and 139 found in the static files?

## Setup

- `everfall-probe input-timeline` on client A, 242 input frames, file written at 01:44:58Z. The player stood still.
- This record was written later, from the raw file. The session left no note of the keys, their order, the weapon
  or the server SHA-256. The file name says "ability keys".

## Result

Bit = word index x 32 + bit in the word. Five presses, about one second apart; no bits in between.

| Start in the file (ms) | Bits in the first frame of the press |
| --- | --- |
| 1100 | 16, 38, 99, **402**, 432, 459 |
| 2100 | **115**, 180, 188, 228, 324, 378, 566 |
| 3100 | 28, **139**, 285, 287, 386 |
| 4133 | **450** |
| 5133 | 64, 95, 132, 233, 265, 268, 321, 436, 520, 531, 538, 565 |

- Measured: 402, 115 and 139 are each set in the first frame of a separate press, in that order. They are the three
  indexes that the static mapping gives for the ability slots.
- Inferred: the presses were q, r, f and g, so 402, 115 and 139 are slots 1, 2 and 3 and 450 is the rune ability.
  The order fits; the file does not name the keys. 450 has no static support yet.
- Each press sets other bits too, because one key belongs to several actions. A server must not read them as abilities.

## Not tested

- Which key made each press, and what the fifth one was.
- The reload bit apart from ability 2, which shares its key.
- Whether an ability started, and whether `0xafe` or `0xa9f` left the client.