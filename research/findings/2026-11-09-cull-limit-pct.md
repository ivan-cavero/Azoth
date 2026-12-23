---
id: finding-2026-11-09-cull-limit-pct
date: 2026-11-09
title: 0xf7f is the shared head plus one byte, read as a whole percentage
status: corrected
replaced_by:
evidence: [decompile, capture]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0xf7f]
functions: [0x140876e10, 0x1414dbca0, 0x142746100]
cards: [msg.player-cull-limit-pct-change-request]
runs: []
source: research/atlas/meanings.md:3243-3256
---

## `0xf7f` is the head plus one byte, and the reader says so (2026-11-09)

`PlayerComponentServerFacet_OnCullLimitPctChangeRequest`, wire `0xf7f`, C2S. One record,
45 bytes, body **17**: the shared head, then a single `0x64`. The vtable is `0x14851cdd8`
(name accessor `FUN_146576500`, reader `+0x60` = `FUN_142746100`), and the reader is
unusually cooperative - it is exactly two calls, `FUN_1414dbca0()` for the head and one
`FUN_140876e10` write of the byte at object `+0x20`. No count, no string, no second field.

That matters because the sample alone could not settle the reading: the value is 100,
which is the maximum of a percentage and also a plausible raw count. The single-byte
width comes from the reader, and the name carries `Pct`, so percent is the reading -
but the card still marks the field `layout-only`, because one captured value cannot
falsify a percent interpretation, only support it.

## Correction

`FUN_142746100` (slot `+0x60`) is the **writer**, not the reader. The card records the
reader as `FUN_146575f80` (slot `+0x68`). The layout does not change: the writer
serializes the head and one byte, and the captured body is 17 bytes.
