---
id: finding-2026-10-26-rust-encoder-requirements
date: 2026-10-26
title: Rust encoder requirements: back-patched mask, big-endian f32 position, no inferred payload length
status: current
replaced_by:
evidence: [inference]
builds: []
wires: []
functions: []
cards: []
runs: []
source: research/atlas/meanings.md:1218-1251
---

### What a Rust encoder needs, now that the format is known

A server that **echoes captured bytes** needs none of this and is not blocked by it.
A server that **authors** state needs the following, in order:

- `record := varint record_id | u8 fragment_count | fragment*`
- `fragment := varint key | varint type_index | payload`, with no length anywhere
- resolve `type_index` (0 means the next 16 bytes are the id) and let the type's
  schema define the payload
- emit the top mask **last or back-patched**, because presence is not known until
  every predicate has run -- this is what the client's own writer does
- `worldPosAbs` must be present at least once per entity before any relative form,
  or the client refuses to compute a position and logs that it cannot
- never infer a payload length: emit the fields, count the bytes, trust the count

And the position, now that the quad is measured:

```
worldPosAbs (group 0, bit 26):
    x        f32 BIG-ENDIAN          # measured: memory u32 is these bytes reversed
    y        f32 BIG-ENDIAN
    z        NOT SENT                # the client derives the height from the ground
    deltas   3 bytes, one per axis   # 0x7F/0x7F/0x7F at the captured spawn
    scale    f32                     # 2.0 in the captured spawn

delta = scale * (2*byte - 255) / 255     # zero is byte 127.5, not representable,
value = absolute + delta                 # so the finest step is +-scale/255, in f32
```

The three `0x7F` bytes are what the capture carried, and they mean "just below zero"
rather than "no delta". An encoder that wants an exact position should expect a
residual of up to `scale/255` per axis -- at scale 2.0 that is 0.0078 units, which is
under a centimetre of world space and far below anything a client can see.
