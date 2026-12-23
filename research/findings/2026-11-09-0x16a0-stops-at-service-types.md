---
id: finding-2026-11-09-0x16a0-stops-at-service-types
date: 2026-11-09
title: `0x16a0` is measured only as far as its nested Javelin service types and deliberately stops there
status: current
replaced_by:
evidence: [decompile, capture]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x16a0]
functions: [0x1416f8140, 0x1416f8740, 0x1416f9540, 0x141726580, 0x1435f17f0, 0x1435f18d0, 0x1461684f0]
cards: []
runs: []
source: research/atlas/meanings.md:3428-3476
---

## `0x16a0` is measured as far as its nested service types, and stops there (2026-11-09)

`InventoriesComponentClientFacet_OnQueryInventories`. Two committed records, 113- and
40912-byte bodies. Object vtable `0x148200868` (name accessor `FUN_1435f1a70`,
writer `FUN_1435f17f0`, reader `FUN_1435f18d0`). Client build `30fe6461...`.

**The shape, from the reader, is unambiguous** - `FUN_1435f18d0` calls
`FUN_141726580` once for the whole body after the shared head, and that function is
an explicit list:

```
shared head                                        16 B
optional(RequestContext)  presence byte, then      1 + n
    prefix-varint type index = 5828 (0x16c4)
    16 raw bytes
u32 BE
string
prefix-varint count + N × 0xa0 inventory elements
    each element (inner stride 0x90):
        u32 BE · string · string
        optional(<service>) · optional(<service>)
string
```

**Where it stops.** The nested `RequestContext` and the two optional service
objects inside each element are **Javelin service types with their own buses**,
not plain record codecs. `FUN_1461684f0` writes a type index and a 16-byte identity
and then hands the object to its own vtable; the three candidate record functions
I walked (`0x1416f9540`, `0x1416f8740`, `0x1416f8140`) all turn out to be
per-type registration lambdas, and the object vtable at `0x148044a90` carries no
plain marshal/unmarshal pair. Resolving those bodies needs a live unmarshal or
walking each type's record separately - a separate task, not this one.

**So the card models no emittable fields, deliberately.** `protocols` states the
rule plainly: *"If the row says unknown, the Python lab may keep emitting the old
blob. Rust may not encode that message."* A Rust codec here would have to drop ~60
bytes at the head of a 40 KB body and still claim to have parsed it - the same
class of mistake as the old `0x18a6` card, which modelled 35 bytes of a 36-byte
body and called the leftover unexplained. The card is therefore `field-less`:
it is neither emitted nor refused, and `lambda_layout` style modelling would have
been worse than nothing.

**Measured content, for orientation only.** The 40912-byte body holds **428**
occurrences of `isCollected`, **237** of `SkinCollection` and **857** of
`Gnew-world|`; entries read like `<item id>...SkinCollection...isCollected`. The
113-byte body holds `ItemPool` with a length byte of 8 at body offset 78. That is
the texture of inventory item data, and it is recorded because it says the vector
is per-item - not because it names a field.
