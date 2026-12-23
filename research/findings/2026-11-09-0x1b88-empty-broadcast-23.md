---
id: finding-2026-11-09-0x1b88-empty-broadcast-23
date: 2026-11-09
title: `0x1b88` is one empty broadcast repeated 23 times, and the count matches 23 dispatch failures
status: current
replaced_by:
evidence: [decompile, capture, static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x1b88]
functions: [0x140877b10, 0x142cd1e00, 0x142cd1f00]
cards: []
runs: []
source: research/atlas/meanings.md:3557-3594
---

## `0x1b88` is one empty broadcast repeated 23 times - and the count matches the dispatch failures (2026-11-09)

`GlobalStorageComponentClientFacet_ReceiveStorageSearchItems`. The corpus holds 23
records of this wire and **all 23 are byte-identical**. Client build
`30fe6461...`; codec pair from object vtable `0x1481385c0` (name accessor
`FUN_142cd2140` -> `GlobalStorageComponentClientFacet_ReceiveStorageSearchItems`,
writer `FUN_142cd1e00`, reader `FUN_142cd1f00`).

**The reader's shape fixes the width, and the arithmetic lands exactly.** In wire
order: the shared head (16), one raw 16-byte transfer into object `+0x60`, then
`FUN_140877b10` writing a prefix-varint count, the element loop over a vector at
`+0x38..+0x40` with stride `0x18`, then a `u32` BE at `+0x34`, then one raw byte
from `+0x30`. With **count 0** that is `1 + 0 + 4 + 1 = 6` bytes, so the body is
`16 + 16 + 6 = 38` - which is the measured width exactly. Every tail byte is zero
because the list is empty, not because the layout is unknown.

**A cross-direction confirmation.** The head's first `u64` is
`0xe2640b7ce5408036`, and the atlas had already pinned that value as the
global-storage facet from the **client-to-server** `0x183` record. The two
directions naming the same component is the strongest available check that this
head field is per-component identity and not payload.

**The thing worth acting on.** `client-functions.json` records that in run
`exitval-194552` the client logged **23** `facet target ID couldn't be found`
errors for `GlobalStorageComponentClientFacet_ReceiveStorageSearchItems`
(wire 7048). The capture carries **exactly 23** records of this wire. This message
also carries a 16-byte id that is **all zero** in every sample - and a zero target
id cannot dispatch anywhere. Same count, same wire, zero target.

That is a correlation, not a cause: the lab's 23 errors could be the 23 repeats
failing for some other reason. But it is the first concrete candidate for why the
lab's own replay produces facet-target errors on a wire the real capture also
sends, and it is stated as a candidate in the card's evidence block.

**Not modelled:** the `0x18`-byte element layout a non-empty list would use. No
sample has ever carried one, so there is nothing to measure and the card carries
the empty tail as a fixed six-byte run rather than inventing a vector.
