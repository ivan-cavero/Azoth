---
id: finding-2026-10-26-0x65c-grid-body-measured
date: 2026-10-26
title: `0x65c` body is a 135-byte prefix, a 56x56 big-endian u32 grid of 7 states, a 27-byte tail
status: current
replaced_by:
evidence: [capture, live, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x65c]
functions: [0x146455ec0]
cards: []
runs: []
source: research/atlas/meanings.md:1795-1885
---

### `0x65c` body: measured — a 135-byte prefix, a 56x56 grid, a 27-byte tail

Measured 2026-10-26 on build `30fe6461…` by two independent methods that agree
**cell for cell**: static byte analysis of the official replay, and a live Frida probe
that read the decoded struct straight out of `FUN_146455ec0` on the running 1.460
client (`reverse/probes/client/frida-selfident-struct.py`, output
`.azoth/captures/probes/selfident-struct.json`).

The accounting is exact, and it is the whole record:

```text
135 (prefix) + 12,544 (grid) + 27 (tail) = 12,706
```

| Record offset | Size | Field |
| --- | --- | --- |
| `0x00` | 4 | typed header, prefix varint `9c 19` = 1628 = `0x65c` |
| `0x04` | 1 | `05` |
| `0x05` | 16 | **redacted** — GUID #1 (this is what `AZOTH_REPLAY_SELFIDENT_GUID` fills) |
| `0x15` | 4 | `58 61 78 14` = big-endian `0x14786158`, a VA into the image's `.rdata` |
| `0x19` | 107 | measured data, unnamed; ends in a run of zeros from `0x5d` |
| `0x84` | 1 | `38` = **56**, the grid side |
| `0x85` | 2 | `80 31`, unexplained |
| `0x87` | 12,544 | **the grid: 56 x 56 big-endian `u32` cells** |
| `0x3187` | 10 | zero |
| `0x3191` | 1 | `05` |
| `0x3192` | 16 | **redacted** — GUID #2 |

**The grid is proven three ways, and the three agree.**

1. *Live, from the client.* The decoded struct's `std::vector<u32>` at struct `+0x08`
   has a byte span of **12,544**, and `struct+0x00` is **56**. Only element width 4
   makes the span an exact square of that `u32` (`56 x 56 x 4 = 12,544`).
2. *Static, from the record.* The row stride is **224 bytes = 56 x 4**, and every
   `0xFFFFFFFF` run in the record sits on that lattice: **56 runs at phase 135**
   (`= 0x87`), i.e. exactly one per row.
3. *Row shape.* **56 of 56 rows begin with an empty cell.** A 56-wide lattice whose
   every row starts empty is not a coincidence of a large buffer.

**Cell values.** There are only **eight distinct values** in all 3,136 cells:

| Big-endian value | Count | Meaning |
| --- | --- | --- |
| `0xFFFFFFFF` | 1,716 | empty / unset |
| `0` | 208 | unnamed state |
| `1` | 192 | unnamed state |
| `2` | 200 | unnamed state |
| `3` | 200 | unnamed state |
| `4` | 196 | unnamed state |
| `5` | 192 | unnamed state |
| `6` | 232 | unnamed state |

So a cell is a **small enum with 7 states plus an empty sentinel**, not an id, a
pointer, or a float. The distribution is close to uniform across the seven states,
which is a property of *this* record and must not be generalised — real terrain would
not be that even.

**The wire is big-endian and the struct is host little-endian.** This is measured, not
assumed: the probe read cells `0..19` as `0xFFFFFFFF` and cells `20..23` as `2`, while
the record holds `0xFFFFFFFF x 20` followed by `00 00 00 02`. Reading those record
bytes as big-endian reproduces the probe's numbers exactly; reading them as
little-endian would give `33,554,432`. Any future encoder must write these cells
big-endian.

**Two corrections this measurement forces.**

*The "off by exactly one byte" is withdrawn, and so is the model behind it.* The body
is not `[u32][count][vector][u8][u64][u32]` filling 12,702 bytes; it is a 131-byte
prefix, the grid, and a 27-byte tail. The old arithmetic, `(12702 - 17 - 5) / 4 =
3170.0`, looked exact only because 12,681 happens to be 1 more than a multiple of 4.
**That remainder was arithmetic noise from a wrong model, not a real orphan byte** —
which is why no amount of further arithmetic on this record could place it. It is now
placed by measurement: there is no orphan byte, and the vector has **3,136** elements,
not 3,170.

*There are two redacted 16-byte GUIDs, not one.* `levers.md` and the comment on
`REPLAY_SELFIDENT_GUID_TARGET` both speak of "a separate binary GUID field" in the
singular. The record redacts **32** bytes in two blocks: `0x05..0x14` (prefix) and
`0x3192..0x31a1` (tail, the last 16 bytes of the record). The lever targets
`(0x06, 0x065C, 0x05, 16)`, which is the prefix block and is correct, but **the tail
GUID is filled by nothing**. Both blocks are preceded by the same byte `05`, so the
message plausibly carries two identity slots of the same shape; which one the client
actually consumes is not measured.

**What is still unnamed.** The grid's *semantics*. Three independent signals pin its
shape, offset, endianness and value set, and none of them says what a cell of state 3
means. Naming it would be a guess, so it stays unnamed; the row below records the
constraint instead. What the message *does* consume is unchanged and still narrow: the
handler reads only struct `+0xa1`, `+0xa2` and `+0xa8`, and only the `u8` at `+0x28`
gates the debug-cvar spawn path.
