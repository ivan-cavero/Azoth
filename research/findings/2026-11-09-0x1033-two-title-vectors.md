---
id: finding-2026-11-09-0x1033-two-title-vectors
date: 2026-11-09
title: `0x1033` is two title-id vectors, and the ten-id vector is a strict out-of-order subset of the 109-id vector
status: current
replaced_by:
evidence: [decompile, capture]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x1033]
functions: [0x140876e70, 0x140877b10, 0x14293d640, 0x143eb0850, 0x143eb0950]
cards: []
runs: []
source: research/atlas/meanings.md:3477-3514
---

## `0x1033` is two title-id vectors, and the small one is a subset of the big one (2026-11-09)

`SocialComponentClientFacet_ReceiveAvailableTitles`. Body 494 bytes: the shared
head, then **two** prefix-counted `u32` BE vectors - **109** ids, then **10**.
Codec pair from object vtable `0x1482d8670` (name accessor `FUN_143eb0b60`,
writer `FUN_143eb0850`, reader `FUN_143eb0950`). Client build `30fe6461...`;
record `0x62_T0x1033_R.bin`.

`16 + (1 + 109*4) + (1 + 10*4) = 494` - the whole body, nothing over. Both count
bytes are single-byte prefix varints (`0x6d` = 109 at body `0x10`, `0x0a` = 10 at
body `0x1c5`).

**The vector reader is generic and visible.** `FUN_14293d640` computes the count as
`(end - begin) >> 2`, writes it with `FUN_140877b10`, then loops each element
through `FUN_140876e70` - the same `u32` BE primitive the atlas pinned for the
Territory roster vectors. So the codec has a second independent signal; it is not
inferred from this one sample.

**The measured relation, and why it stops there.** The ten values are a **strict
subset** of the hundred and nine - all ten occur in the first vector, but in a
different order (positions 3, 0, 4, 1, 2, 18, 83, 92, 63, 104). A subset written
out of order is a *selection*, not a parallel list, and that is the whole basis for
naming the second vector `title_selection_ids`.

What the selection *means* - held now, unlocked, displayed - is **not measured**,
and the card does not claim it. The client's own member names live in
runtime-built descriptors (`reverse/AGENTS.md`: "Presence layouts on 1.460 need
live unmarshal"), and this session did not do that. The bus strings in the
binary (`RequestAvailableTitles`, `RequestSetTitle`, `GetActiveTitleId`,
`eTitleType_Character`, `titleMale`, `predecessorIds`) describe the Social
component's UI vocabulary and a title's own *data* fields - they are not this
message's two vector members, and using them would have been pasting a
neighbouring byte string in place of a name.

**The ids are per-account data.** Searches for three of them in `.rdata` return
zero hits in both byte orders, so they are not constant tables in the binary;
they come from the server.
