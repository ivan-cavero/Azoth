---
id: finding-2026-11-09-head-and-tail-corpus-wide
date: 2026-11-09
title: The shared head and tail are corpus-wide, and `0x18a6` was hiding behind them
status: current
replaced_by:
evidence: [decompile, capture]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x18a6]
functions: []
cards: [msg.grid-tracking-update-phasing]
runs: []
source: research/atlas/meanings.md:3704-3758
---

## The head and the tail are both corpus-wide, and `0x18a6` was hiding behind them (2026-11-09)

The head had been proven on six C2S wires carrying 14 committed bodies. Scanned
across the whole replay instead, it is the majority head on the **server-to-client**
side too, and it settles the one field the `0x18a6` card had carried as
`opaque`. Client build `30fe6461...`; measurement over all **138 R records** in
`research/fixtures/replay/messages-redacted.txt`.

**The head: 36 of 138 R records, 10 wire types, one actor u64.** Body
`[8..16]` is `bf85314bbc4a951a` in exactly 36 records, and in no record of any
other type:

| wire | records | `local_facet_id` | component |
| --- | --- | --- | --- |
| `0x8e6` | 1 | `4c0c0ed6478a69da` | contracts |
| `0xca4` | 1 | `a0b45ffbd9b3264b` | — |
| `0x1033` | 1 | `ce81136a2b7ad33e` | social |
| `0x1067` | 1 | `d8c9c8af5e7a353c` | voice chat |
| `0x1096` | 1 | `93a3e477cb5fd51e` | time (`SyncTimeChange`) |
| `0x1097` | 1 | `93a3e477cb5fd51e` | time (`SyncDayPhase`) |
| `0x136a` | 1 | `4d6b64a4c7da53fa` | — |
| `0x16a0` | 2 | `69ceaf9f28443d0d` | inventories |
| `0x18a6` | 4 | `f8cbed57c68b18f4` | grid tracking |
| `0x1b88` | 23 | `e2640b7ce5408036` | global storage |

That table is the per-component proof the C2S sample could only suggest: **nine
localhost ids across ten wires, and the two time messages share one** — one
component, one local id, however many of its messages cross the wire. Note
`0xe2640b7ce5408036`, which the `0x183` card had already pinned as the
global-storage facet's id from a C2S record: the two directions agree.

**What this corrects.** `msg.grid-tracking-update-phasing` had modelled its
first 16 bytes as one `opaque(actor_id)`-style run named
`unresolved_id_at_0x04` and called it a GUID. It is two known `u64be`, and
the first one is not anonymous at all: it is the id of the very facet the
decompile names as the sender, `GridTrackingComponentClientFacet`. The
"unresolved" id was the most-named structure in the inventory.

**The tail: 6 of 138 R records, 2 wire types, and it stops after the tag.**
The 8-byte `9cfa5861781469f2` appears in exactly six records — four `0x18a6`
and two `0x663` — always preceded by `01010000` and followed by
`650300000000`. After that tag the two families diverge:

| wire | after `65 03 00 00 00 00` | field |
| --- | --- | --- |
| `0x18a6` | `02` then the counter | own discriminator, own counter |
| `0x663` | `01 01 01 00` then `000000c17f9be48f` | its trailing flags, its dedup key |

So the shared envelope is exactly `flags | nonce | tag`, eleven bytes short
of what the old `0x18a6` card modelled: it had absorbed the level-info tail
into the shared tail and had one byte left over. The card's arithmetic
`16+4+8+6+1 = 35` against a 36-byte body was the tell — the missing byte is
`0x18a6`'s own `02` discriminator, which the level-info record answers with
`01`. `0x18a6` is now codegen-ready and round-trips all four records.
