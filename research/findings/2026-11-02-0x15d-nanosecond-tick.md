---
id: finding-2026-11-02-0x15d-nanosecond-tick
date: 2026-11-02
title: `0x15d` body is two constant bytes plus a 6-byte big-endian nanosecond tick
status: current
replaced_by:
evidence: [capture, live, inference]
builds: []
wires: [0x15d]
functions: []
cards: []
runs: []
source: research/atlas/meanings.md:1903-1922
---

### `0x15d body: 2 constant bytes and a big-endian nanosecond tick`

The 12-byte `0x15d` record is a 4-byte typed header (`00 01 9d 05`, prefix varint
`9d 05` = 349) and an **8-byte body**. The body splits into `00 03`, constant in
every ping the corpus and the local sessions carry, and a **6-byte big-endian
nanosecond counter**:

```
00 03 | 6e f6 | af 91 2d 74
const | high16 | low32        = 0x6ef6af912d74
```

The tick is a counter, not a clock we have to match: the client answers with a
36-byte `0x15d` that echoes the same 8 bytes at offset `0x18` and never compares
them to its own. Nine distinct captured bodies differ only in that counter, one
second apart per `0x3b9aca00` (1000000000). The closed codec vocabulary has no
48-bit integer, so the card names the measured 6 bytes as their high 16 and low
32 bits (`tick_high` / `tick_low`) rather than inventing a merged 8-byte word
that would hide the constant. Both fields are `known`; `00 03` is `layout-only`.
