---
id: finding-2026-10-25-0x663-levelinfo-layout
date: 2026-10-25
title: `0x663` LevelInfoChangedMsg is 110 bytes; its four floats read 2048, 16, 12272, 10250
status: corrected
replaced_by:
evidence: [capture, live, decompile, static-data, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x663]
functions: [0x146403a70, 0x146447ac0]
cards: [flow.world-entry.rung.level-info]
runs: []
source: research/atlas/meanings.md:294-397
---

### `0x663` laid out to the byte

The two `LevelInfoChangedMsg` records in the official 1.365 replay (seq `0x10` and
seq `0x4d`) are **byte-identical**, 110 bytes including the 4-byte typed header.
The body is 106 bytes:

**These are RECORD offsets, and that base matters.** A note here briefly re-based this
table to body offsets and declared the old one "shifted +4"; that was wrong and is
withdrawn. The record base is what the rest of the system uses —
`replay_store.REPLAY_FRESH_LEVELINFO_TARGET` is `(0x4D, 0x0663, 0x66, 8)` and
`REPLAY_CAPTURED_LEVELINFO_KEY` is exactly `record[0x66:0x6e]` — and the table sums to
**110**, the full record, not 106. Both are right; they are different bases. Never
quote these numbers without saying which base.

| Record offset | Size | Bytes, identical in both records | Field |
| --- | --- | --- | --- |
| `0x00` | 4 | `00 01 a3 19` | typed header, prefix varint 1635 |
| `0x04` | 21 | `14` + `NewWorld_VitaeEterna` | `azstr` 20, the level name |
| `0x19` | 31 | `1e` + `coatlicue/NewWorld_VitaeEterna` | `azstr` 30, the level path |
| `0x38` | 4 | `45 00 00 00` | `be_f32` **2048.0** |
| `0x3c` | 4 | `41 80 00 00` | `be_f32` **16.0** |
| `0x40` | 4 | `46 3f c0 00` | `be_f32` **12272.0** |
| `0x44` | 4 | `46 20 28 00` | `be_f32` **10250.0** |
| `0x48` | 8 | zero | unnamed `u64` |
| `0x50` | 4 | `01 01 00 00` | unnamed. **Not** a `be_f32` (it would read `1.7e-38`), and **not** the struct's four `u8`: those are the four bytes at `0x62` (below). Which struct slot this field reaches is unmeasured |
| `0x54` | 8 | `9c fa 58 61 78 14 69 f2` | the session nonce |
| `0x5c` | 6 | `65 03 00 00 00 00` | unnamed |
| `0x62` | 4 | `01 01 01 00` | **the four `u8` the struct calls `+0xa0..+0xa3`** — measured, exact, unique in the record |
| `0x66` | 8 | `00 00 00 c1 7f 9b e4 8f` | the client context key |

**Measured live on 1.460, 2026-10-26** — `reverse/probes/client/frida-levelinfo-struct.py`
read the decoded struct out of `FUN_146447ac0` (`args[1]`, the second argument) while the
client entered the world. Everything below is read from that struct, not inferred.

*The four values are floats to the client, and the swap is proven.* The struct holds
`0x45000000`, `0x41800000`, `0x463FC000`, `0x46202800` — i.e. **2048.0, 16.0, 12272.0,
10250.0** — while the record holds those same bytes in the opposite order. The handler
copies verbatim (`*(u32*)(dst+0x50) = *(u32*)(src+0x50)`), so the **byte swap happens in
the deserializer**, before the handler. That closes the question the bytes alone could
not: the big-endian reading is what the client believes.

*The strings are measured, not inferred.* `+0x00` is `NewWorld_VitaeEterna` (size 20) and
`+0x28` is `coatlicue/NewWorld_VitaeEterna` (size 30) — exactly the `azstr` payloads at
record `0x04` and `0x19`.

*The dedup key is measured end to end.* `+0xa8` = `831069611151` = `0xC17F9BE48F` =
`record[0x66:0x6e]` read big-endian. This is the field the handler compares against the
cached value, and it is the same constant the lab already uses
(`REPLAY_CAPTURED_LEVELINFO_KEY`), so the wire→struct link for that field is now
confirmed rather than assumed.

*The flags are measured, and they moved a row.* `+0xa0..+0xa3` = `[1, 1, 1, 0]`, and that
exact 4-byte sequence occurs at **one** offset in the whole record: `0x62`. So the bytes
the table used to call a single 10-byte "tag block" at `0x5c` are really **6 unnamed
bytes followed by the four flags**. `+0xa0` and `+0xa1` and `+0xa2` are all `1`, which is
why the `+0xa2` state-transition branch fires on this record; `+0xa3` is `0`.

*What the four floats are is still unnamed, and one reading is now refuted.* The pair is
geometric (`2048 / 16 = 128` exactly, `12272 / 16 = 767` exactly), which suggested
12272 and 10250 were world coordinates. **They are not the player's position.** Across
7,216 position samples already on disk the local player sits at x 9023..9362, y
2743..3027, z 58..88; 12272 and 10250 fall outside every one of those ranges. Whatever
they describe, it is not where the player is. Naming them would still be a guess, so
they stay unnamed — but the coordinate hypothesis is retired, not merely unproven.

*A control that failed, recorded so nobody repeats it.* The probe also tried to call the
client's own position accessor (`FUN_140fddfa0`) inside the handler. It raised
`access violation accessing 0x900000001`: the handler runs while the world is still
loading, so the holder is not valid yet. That call must be made from a settled tick, not
from inside a message handler. It does not affect the struct reading, which succeeded.

**What the handler actually consumes, decompiled 2026-10-26.** `FUN_146447ac0`
(`0x146447ac0-0x146447f4f`) reads exactly three struct offsets and nothing else:
`+0xa1` (one byte, logged), `+0xa2` (one byte, gates a state transition), and
`+0xa8` (eight bytes, compared against the cached value — the dedup key). It then hands
the whole message to `FUN_146403a70`, which copies it field by field into the component
struct and in doing so **proves the field order**: `0x20` string, `0x28` string,
`0x50..0x5c` four `u32`, `0x60` `u64`, `0x68` `std::function`, `0xa0..0xa3` four
`u8`, `0xa8` `u64`.

So the level name, the level path and the context key are the only three values the
client acts on. Everything else is carried and ignored — which is why Rust may encode
them as the captured constants once this row says so, and why leaving them unnamed
does not block anything.

Two corrections this settles:

- **`0x54` is not a per-record nonce.** The two records are byte-identical, so
  whatever sits there is constant inside a session. Calling it a nonce invited a
  rewrite that no observation supports. The only field the lab deliberately
  rewrites is the 8 bytes at `0x66`.
- **The tail was never unexplained.** `replay_store.REPLAY_FRESH_LEVELINFO_TARGET`
  names exactly `(seq 0x4d, type 0x663, offset 0x66, length 8)`, and
  `REPLAY_CAPTURED_LEVELINFO_KEY` is the very byte string in this table, so
  `remap_fresh_levelinfo_key` is remapping the client context key. That is the
  measured meaning of the last 8 bytes and it was already in the code.

The four groups at `0x38` read as big-endian floats as `2048.0`, `16.0`,
`12272.0`, `10250.0`. That is a reading, not a meaning: one session and two
identical records give no second signal, so those four, the zero `u64`, and the
bytes at `0x50` and `0x54` stay unnamed. They are the whole remaining debt on
this rung, and Rust may encode them as the captured constants once the row says
so — the handler reads none of them.

## Correction

Record offsets, not body offsets, are the correct base; `0x54` is not a per-record nonce; the tail is the client context key.
