---
id: finding-2026-10-26-alc-delta-format-measured
date: 2026-10-26
title: ALC delta format measured: no length field, presence mask is the delta, closed position formula
status: corrected
replaced_by:
evidence: [decompile, capture, live, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x142a28350, 0x142a3dd60, 0x142a3f120, 0x142a44650, 0x146166220, 0x1461ae2a0, 0x1461ae3f0, 0x146a64170, 0x146a64be0, 0x146af38c0]
cards: []
runs: [session-20261014T1746Z-server-owns-the-position]
source: research/atlas/meanings.md:1038-1217
---

### The delta format, measured

Recovered 2026-10-26 by decompiling the fragment reader and, independently, the
fragment **writer** on build `30fe6461`. Every claim below was re-checked by the
parent against the binary: the vtable slots, the 54-bit mask constant, the group
geometry, the decompressor, and the five field names all reproduce.

**A fragment has no length field because it never needs one.** The fragment reader
`0x146af38c0` reads the key varint, reads the type-index varint, resolves the type
object, and then hands the live stream to that object's **virtual slot `+0x90`**,
letting the type consume whatever it consumes. The consumed count is computed
*afterwards*, as `position_after - position_before`, and passed only to
`FUN_146a64be0` / `FUN_146a64170`, which are log helpers. So the boundaries are not
derivable from the bytes because the format does not put them there; the schema
implies the length. This is why the 2026-10-18 live measurement of the 48 offsets is
not a workaround for weak analysis but the only possible source.

**The payload opens with a presence mask.** For `ALCReplicatedState` (type id
`01B0664B-3AB6-44A6-87E3-8C69D40E0365`, type index 11, vtable `0x148100b10`), the
payload reader is vtable `+0x90` = `0x142a44650` and the shape is:

```
u8            top_mask              raw byte, not a varint; 8 usable bits, ALC uses 2
for each set bit g in top_mask:
    varint64  field_mask            54 usable bits (0x3fffffffffffff)
    for each set bit f of field_mask, ascending:
        field f's own codec          that field's vtable+0x30
```

Three independent numbers agree on 54: each group is `0x3b0` bytes = `54 x 0x10`
descriptor slots plus a `0x50` header, the mask is ANDed with `0x3fffffffffffff`
(`2^54 - 1`), and the loop bound computes `0x360 >> 4 = 54`.

**The writer confirms it in reverse, which is the check that matters.** Vtable
`+0x88` = `0x142a3f120` collects the presence bits, writes the body, then seeks back
to the payload start (`+0x48`), writes the single mask byte (`+0x40`), and seeks to
the end (`+0x38`). The mask is a back-patch because the bits are not known until
every field's presence predicate has run. A group whose mask is empty has its top
bit cleared. Reader and writer agreeing on the same constant from opposite
directions is what makes this measured rather than inferred.

**So field presence IS the delta.** `bit set <=> field on the wire`. A field that is
not set is not stale, it is absent, and the decoder never touches it. This is the
mechanism behind the missing position pair, now with a cause instead of an inference.

**The reference state is the absolute portion, inside the same field.** ALC carries
the quantity twice -- `worldPosRel` (bit 10) and `worldPosAbs` (bit 26), `idRel` (0)
and `idAbs` (24), `timeOffsetRel` (1) and `timeOffsetAbs` (25) -- as distinct members
with distinct presence bits. The value transform is vtable `+0x78` = `0x142a3dd60`,
which is a two-line trampoline into `0x142a28350`:

```c
value = *(float*)(member + 0x10) + dequantize(byte at member + 0x60, scale at +0x88)
// and +0x14/+0x61, +0x18/+0x62 for the other two axes
```

and the same function's failure branch carries the client's own statement of the
contract, from `.rdata` `0x1480ffab0`:

```
"Absolute portion in delta compression wasn't set! We can't calculate the value."
```

with the reflection key `DeltaCompression` at `0x1480ffb00`. That is why a delta with
no absolute base is fatal rather than stale: the client refuses to compute and says
so in a string.

**The field table, in bit order** (group 0, 53 of 54 slots used; group 1, 9 of 54).
The names below are read from the class's own `.rdata`, which clusters them at
`0x148100c94..0x148100fxx`:

| bit | field | bit | field |
| --- | --- | --- | --- |
| 0 | `idRel` | 26 | **`worldPosAbs`** |
| 1 | `timeOffsetRel` | 27 | `scopeTimeBlob0Data0` |
| 2 | `slayerSeqTimeRel` | 28 | `scopeTimeBlobEx` |
| 3 | `slayerSeqTimeAbs` | 29 | `scopeTimeBlob1Data0` |
| 4/6/8 | `slayerSeqTimeRel` | 30 | `teleportAndMigrationId` |
| 5/7/9 | `slayerSeqTimeAbs` | 31 | `scopeData` |
| **10** | **`worldPosRel`** | 32 | `scopeInfoBlob` |
| 11 | `rotation` | 33 | `globalFragTags` |
| 12/15/18/21 | `slayerStateId` | 34 | `aiAngleToDesiredFacing` |
| 13/16/19/22 | `slayerStateIdStarted` | 35 | `wpnaccrystance` |
| 14/17/20/23 | `slayerSequenceId` | 36 | `wpnaccrymvmnt` |
| 24 | `idAbs` | 37 | `scopeTimeBlob0Data1` |
| 25 | `timeOffsetAbs` | 38..42 | `scopeTimeBlob1Data1`, `timeAnchor`, `dataBits`, `moreDataBits`, `combinedExtraNetworkData` |
| 43..48 | `segmentedStamina`, `gritBrokenCounter`, `shapeCastFilter`, `slayerScriptLayers`, `slayerScriptFlags`, `scopeTimeBlob0Data2` | 49..52 | `scopeTimeBlob0Data3`, `scopeTimeBlob1Data2/3`, `quantization` |

Group 1: `distGround`, `waterDepth`, `scopelessInfoBlob`, `scopelessTimeBlob`,
`hitCharacterCounter`, `hitStructureCounter`, `hitWorldCounter`, `forbiddenBounds`,
`currentGridAccessibility`.

**The type index is a real registry, not a code offset.** `0x1461ae2a0` turns the
varint index into a 16-byte type id through a flat table at `registry + 0x40` with
stride `0x10`, bounds-checked against `registry + 0x48`; **index 0 is the escape
that carries the 16 id bytes inline**. `0x1461ae3f0` then calls `0x146166220`, a hash
map keyed by that id, whose node holds the key halves at `+0x10`/`+0x18` and the type
object at `+0x20`. A missing key returns 0 and the fragment fails.

**Independent corroboration across types, from the 300-fragment live capture.** Every
fragment in `fragment-grammar.jsonl` records the varints the client's own reader read
inside it. Measuring the first payload varint from the end of the type-index varint:
offsets are 2, 3, 4, 10, 19, 23, 27, 31 -- **0 and 1 never occur**, and 2 is the
floor, which is exactly one mask byte plus one field-mask varint. That holds across
many different types, not just ALC, so mask-first framing is the general shape and
not an ALC peculiarity. It is still not decompiled for the other 47 types, and is
recorded as strongly indicated rather than measured for them.

**The absolute quad is now measured, and it was the last field blocking the port.**
The decompressor was read live on a client already in the world (probe
`reverse/probes/client/frida-worldpos-decompress.py`, hooks `FUN_142a28350`, which ALC
vtable `+0x78` calls with `param_1 = ALC + 0x8c0`). The `worldPosAbs` member as the
client actually holds it:

| Member offset | Holds | Value at the measured instant |
| --- | --- | --- |
| `+0x10` | x, host `f32` | `9343.6416015625` |
| `+0x14` | y, host `f32` | `2786.732666015625` |
| `+0x18` | z, host `f32` (client-derived, not on the wire) | `87.5379638671875` |
| `+0x60/+0x61/+0x62` | three quantized delta bytes, one per axis | `0x7F`, `0x7F`, `0x7F` |
| `+0x88` | quantization scale | `0x40000000` = `2.0f` |

**The wire is `f32` big-endian and the client byte-swaps on read.** Proved by
reversing the bytes rather than by inspecting code: the wire at spawn payload `+20` is
`46 11 fe 91`, the memory u32 at `member+0x10` is `0x4611FE91`, and
`struct.pack("<I", 0x4611FE91)` = `91 fe 11 46`, which is that wire run **backwards**.
Same for y (`45 2e 2b b9` → `0xB92B2E45` → `b9 2b 2e 45`). Both interpretations give
the exact floats the atlas already had. So a Rust encoder writes x and y as `f32`
big-endian -- which is precisely what the `AZOTH_STATE_POSITION` lever has been doing
at the byte level all along.

**z is not on the wire and the client fills it.** The struct holds `87.538`, and the
2026-10-14 measurement independently recorded the accessor reporting
`87.5379638671875` while x/y sat exactly on the server's values. The wire carries a 2D
position; the height comes from the client.

**The delta formula, closed to the last bit.** `FUN_142a28350` adds a dequantized byte
to the absolute value, and the dequantizer at `0x1417171d0` is a leaf with no `.pdata`
entry, so it was read as instructions:

```
movzx eax, cl            ; the quantized byte
movaps xmm0, xmm1        ; xmm1 = the scale
mulss xmm0, [C]          ; C = f32 at .rdata 0x14804e270 = 0x3C008081
movd  xmm2, eax
cvtdq2ps xmm2, xmm2
mulss xmm0, xmm2
subss xmm0, xmm1
ret
```

which is `delta = scale * (C * byte - 1)` with `C = 0.007843137718737125`. That constant
is **exactly `f32(2/255)`**, bit for bit, so:

```
delta     = scale * (2 * byte - 255) / 255      byte in [0,255], zero at byte = 127.5
value     = absolute + delta                     computed in f32
```

`byte = 127.5` would be zero and is not representable, so the smallest step is
`+-scale/255`; `0x7F` sits just below zero and `0x80` just above. Verified numerically
rather than by eye: at the measured scale 2.0, byte `0x7F` predicts `-0.007843137`,
and an `f32` near 9343.64 has ULP `2^-10 = 0.0009765625`, so the prediction rounds to
`-8 ULP = -0.0078125` -- which is exactly the measured difference between the absolute
`9343.6416015625` and the produced `9343.6337890625`. Predicting the rounding, not just
the magnitude, is what makes this a closed measurement.

**Hypothesis, not measured:** the scale at `+0x88` most likely comes from the wire's
`quantization` field (group 0, bit 52), which is the only field in the schema whose name
matches that role. The value 2.0 was read from the member, not traced back to a wire
byte, so the link is plausible and unproven.

**What remains unknown, and it is much smaller now.** Which bit the update record
actually sets is still a **hypothesis** -- the schema offers `worldPosRel` and the names
fit, but no raw update payload exists locally to confirm it. The per-field codecs
(`+0x18` present?, `+0x28` write, `+0x30` read) are per-field-type and not enumerated.
Neither blocks a position encoder: the byte layout and the delta arithmetic are both
measured, and an encoder that writes `worldPosAbs` with three `0x7F` delta bytes needs
none of the codec detail.

## Correction

2026-12-24.

The bit numbers in the table are one too low from bit 11 on. The card
`codec.alc-replicated-state` has the right ones: `idAbs` 25, `timeOffsetAbs` 26,
`worldPosAbs` 27, `timeAnchor` 40. See `finding-2026-12-24-remote-state-clock`.
