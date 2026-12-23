---
id: finding-2026-10-25-shared-session-nonce
date: 2026-10-25
title: 0x663 and 0x18a6 share an 8-byte session nonce after a 4-byte flag group
status: current
replaced_by:
evidence: [inference]
builds: []
wires: []
functions: []
cards: []
runs: []
source: research/atlas/meanings.md:1651-1665
---

### The 8-byte session nonce

`9c fa 58 61 78 14 69 f2` appears in two different messages, at the same relative
position after a 4-byte flag group:

| Message | Flags | Nonce | What follows |
| --- | --- | --- | --- |
| `0x663` level info, at `0x50` | `01 01 00 00` | the nonce | `65 03 00 00 00 00 01 01 01 00` then the 8-byte context key |
| `0x18a6`, at `0x14` | `01 01 00 00` | the same nonce | `65 03 00 00 00 00 02 <counter>` |

So the tail of both messages is `[4 flag bytes][8-byte nonce][65 03 00 00 00 00]
[discriminator]`, and the discriminator decides what follows. `65 03 00 00` is
`869` as a little-endian `u32`, which reads like a version or protocol tag; that
is a candidate, not a name.
