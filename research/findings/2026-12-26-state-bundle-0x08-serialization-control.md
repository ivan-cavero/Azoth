---
id: finding-2026-12-26-state-bundle-0x08-serialization-control
date: 2026-12-26
title: ReplicatedStateBundle 0x08 serialization writes sequence, context and an optional stop/pause control block; the captured zeros are empty stop and total counts
status: current
replaced_by:
evidence: [decompile, capture, static-data, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x8]
functions: [0x146438330, 0x14644c520, 0x14646d570, 0x146ae8330, 0x146b08e40, 0x14175dbe0, 0x146a69f40, 0x146a6f060, 0x146168410, 0x1461adf60, 0x140877c30, 0x14087b910, 0x140876e10, 0x14087a330, 0x146ab2970, 0x145c564b0, 0x1406c1240, 0x1406d9950, 0x14278a4e0, 0x14087a360]
cards: [flow.world-entry.rung.spawn, flow.presence]
runs: []
source: Zword static serialization of stock NewWorld.exe 30fe6461, vtable 0x148503e78, and the sanitized 0x08 fixtures
---

## Question

Follow-up to [finding-2026-12-26-embedded-control-in-state-bundle-0x08](2026-12-26-embedded-control-in-state-bundle-0x08.md):
read the stock **serialization** of `ReplicatedStateBundle` (wire `0x08`) to
determine whether its fixed bytes are an empty embedded control and how they relate
to the already documented sequence and context fields. Scope is the stock `0x08`
reader/writer and sanitized fixtures only; standalone `0x09` was not analysed again.

No live client, probe, code edit or secret was used. Build: stock `NewWorld.exe`
SHA-256 `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`.

## Entry points (measured static)

- `0x146438330` is the `ReplicatedStateBundle` type factory
  (`message-names.json` wire `0x8`: `ReplicatedStateBundle`, trait `Hub`, GUID
  `8A40AEC2-AE07-4F92-9BF3-78FC0CC94FDF`, record_fn `0x146438330`). It installs
  vtable **`0x148503e78`** on its 0x10-byte codec object.
- `0x148503e78`: slot 2 `0x146421f60` allocates the 0x990-byte message body; slot 4
  `0x14644c520` tail-calls **writer `0x146ae8330`**; slot 5 `0x14646d570`
  initializes the body fields and calls **reader `0x146b08e40`**.
- Handler `0x14175dbe0` consumes the same body fields (see below). The body written
  by `0x146ae8330` starts **after** the typed marker `00 01 08`; that marker is
  record framing, not part of the writer.

## Wire body layout read directly from writer and reader

Order after the typed marker `00 01 08` (writer `0x146ae8330`; reader
`0x146b08e40`; all offsets are bytes in the decoded message body):

| # | field / meaning | writer | reader | body field | value in all 78 valid sanitized bundles |
| --- | --- | --- | --- | --- | --- |
| 1 | **optional sequence**: one presence byte (0 = sentinel `-1`, no value; 1 = value follows), then prefix-varint64 value if present | `sub_146168410(body+0x28)` -> byte + `sub_140877c30` | `sub_1461adf60(..., body+0x28)` -> `sub_14087b910` | `message+0x28` u64, initialized `-1` | presence `01`; value `01..35` (1..53) on one byte each |
| 2 | **context byte**, raw u8 | `sub_140876e10(body+0x30)` | `sub_14087a330(..., body+0x30)` | `message+0x30` | `01` |
| 3 | unnamed raw byte | `sub_140876e10(body+0x31)` | `sub_14087a330(..., body+0x31)` | `message+0x31` | `01` |
| 4 | boolean byte (reader rejects >1) | raw write of `body[8] != 0` | reads one byte, rejects >1, stores `body[8]` | `message+0x08` | `01` |
| 5 | **control-present** boolean byte (reader rejects >1) | raw write of `body[9] != 0` | reads one byte, rejects >1, stores `body[9]` | `message+0x09` | `01` |
| 6 | **embedded control** (only when byte 5 = 1): VLQ32 `stopCount`, VLQ32 `totalCount`, then `totalCount` x `u16` entries | `sub_146a69f40(body+0x38)` | `sub_146a6f060(body+0x38)` | container at `message+0x38`; end pointer `message+0x100`, stopCount `message+0x108` | `stopCount=00`, `totalCount=00` |
| 7 | payload length VLQ32, then payload bytes | `sub_140877b10` + stream slot +0x40 | `sub_14087b760` + `sub_140879730` | stream slice at `message+0x110`/`+0x118` | exact remaining length |
| 8 | records (already documented) | — | handler `0x14175dbe0` record loop | `[u8 record_id][u8 fragment_count][fragment...]` | valid |

### The embedded control (module at `message+0x38`)

Writer `sub_146a69f40(C = message+0x38, stream)`:

1. writes **VLQ32** `*(u32*)(C+0xd0)` = `message+0x108` as `stopCount`;
2. computes `totalCount = (*(u64*)(C+0xc8) - C) / 2`, where `C+0xc8` =
   `message+0x100` is the u16 end pointer (initialized to `C`, so 0 entries);
   if `totalCount > 0x64` (100) it writes VLQ32 `0` as totalCount and returns
   without entries;
3. writes VLQ32 `totalCount`, then each u16 entry from `C` to the end pointer using
   `sub_140876e40` (two bytes after `sub_146166820`, the `WS2_32` ordinal-9 swap
   helper).

Reader `sub_146a6f060(C, stream)` mirrors it: reads VLQ32 stopCount into
`C+0xd0` (`message+0x108`); reads VLQ32 totalCount and rejects `> 0x64` (error 4);
sets the end pointer `C+0xc8` to `C + totalCount*2` (growing if needed); reads
`totalCount` u16 entries with `sub_14087a360` (two-byte read plus
`sub_146168a80` swap) into `C + i*2`.

Handler `0x14175dbe0` derives the split from the same fields:

- start = `C` (`0x14046de40` returns its argument);
- split = `C + stopCount*2` (`sub_146ab2970` reads `*(u32*)(C+0xd0)`);
- end = `*(u64*)(C+0xc8)` (`0x145c564b0` = `slot_39`);
- stop range = `[start, split)`, pause range = `[split, end)`, each entry u16;
- `stopCount = (split-start)/2`, `pauseCount = (end-split)/2`; it logs them and
  calls `0x141734880(handler, u16, message+0x08)` for each stop entry and
  `0x1417344e0(handler, u16, message+0x08)` for each pause entry, **before** the
  payload records are read and applied.

## Relation to the documented sequence and context fields

- **Old "prologue head 0x01 + replication sequence varint" is the optional sequence
  field.** The `0x01` before the number is the writer's presence byte; the value
  follows using `sub_140877c30` (prefix-varint64; one byte for the captured
  1..53 values). `vtable_147f0f728::slot_15` (`0x1406d9950`) returns
  `&message+0x28`; handler `0x14175dbe0` logs that value as `stateSequence`, and
  the GameMessagePort caller uses it in the unreliable-replication gate against
  `m_lastUnreliableReplicationSeq`. All 78 valid captured bundles carry
  presence=`01` and a value, never the `-1` sentinel.
- **Old first "invariant" byte is the context byte `message+0x30`.**
  `vtable_147f10cd0::slot_3` (`0x1406c1240`) returns `message+0x30`; the same
  GameMessagePort gate passes it as `clientContextInstanceId` and compares it with
  `GameMessagePort+0x80` (`m_clientContextInstanceId`). It is written raw (not a
  varint) and is `01` in every captured bundle.
- `message+0x31` is another raw byte returned by `vtable_1480baa00::slot_12`
  (`0x14278a4e0`), stored by handler `0x14175dbe0` into client state field
  `0x570`. Its semantic name was not established; every captured bundle has `01`.
- `message+0x08` is a raw boolean byte; handler `0x14175dbe0` stores its inverse in
  state field `0x55a` and passes the byte to the stop/pause handlers. Its semantic
  name was not established; every captured bundle has `01`.
- `message+0x09` is the **control-present gate**: writer emits the control block
  only when it is nonzero; reader reads the control block only when it is nonzero.
  Every captured bundle has `01`.

## Why the captured `00 00` are empty control counts (not an assumption)

All 78 valid captured `0x08` bundles have after marker
`01 <seq> 01 01 01 01 01 01 00 00 <payload length> ...`:

1. The stock writer writes byte `message+0x09` as `01`; because it is nonzero it
   calls `sub_146a69f40` (step 6). That writer emits VLQ32 stopCount from
   `message+0x108` (initialized 0) and VLQ32 totalCount from
   `(message+0x100 - message+0x38)/2` (initialized 0), i.e. `00 00`, immediately
   before the payload length.
2. The stock reader reads those two VLQ32 values back into `message+0x108` and the
   entry count; `01 01` before them are context/flags, not counts.
3. Handler `0x14175dbe0` would log `StateBundle ReplicationControl BEGIN` with
   `stopCount=0 pauseCount=0` and perform zero calls; the bytes are the empty
   stop/pause lists, not arbitrary padding.

Verification over sanitized fixtures: `messages-redacted.txt` has 79 `0x08` blocks;
78 have this exact layout, presence `01`, sequence 1..53 (one byte), bytes
`+0x30/+0x31/+0x08/+0x09` all `01`, control `00 00`, and declared payload length
equal to remaining bytes. `0x25_T0x8_R.bin` is excluded for its 16-byte
datagram preamble/broken marker. All 53 `wire-fixtures.json` state bundles match
the same layout; the `wire-bodies.json` wire-8 body matches it after its 3-byte
marker (46,404 bytes = 8 header bytes + 3 VLQ32 length + 46,393 payload). For
`0x8a_T0x8_R.bin` (678 bytes): `00 01 08` + `01 17` (presence, seq 23) +
`01 01 01 01` (context, +0x31, +0x08, +0x09) + `00 00` (stopCount, totalCount) +
`99 0a` (VLQ32 665) + 665 payload bytes starting `5a 10 ...` (record 90,
fragment count 16).

## Can 0x08 embedded control retire an actor without inventing headers?

**Yes at the serialization level: the field positions and encodings are now known
from the stock writer/reader.** For one stop entry with interestId `0x5a` (90),
keeping the captured values of the other header fields, a body after marker
`00 01 08` is:

```
01 <prefix-varint64 next_seq> 01 01 01 01 01 01 00 5a <VLQ32 payload_len> <payload>
   presence  seq value      ctx +0x31 +0x08 +0x09 stop total entry
```

(When `next_seq < 128`, `<prefix-varint64 next_seq>` is one byte; `stopCount=1`
and `totalCount=1` are VLQ32 `01 01`; the entry is htons u16 `00 5a`; the
payload length and payload follow unchanged.) No new header byte is invented: every
field comes from the stock writer/reader and the captured values. The embedded
entry encoding is read from the writer/reader (htons/ntohs u16), although no
sanitized fixture has a nonzero entry to show it on the wire.

Conditions/limits that remain before calling it usable for retirement:

- The stock reader rejects `totalCount > 100` (0x64) and the writer emits totalCount
  0 when over 100; choose `0 <= stopCount <= totalCount <= 100`. No separate
  stopCount-vs-totalCount check was observed in the read function.
- Handler `0x14175dbe0` applies the control lists **before** the payload records.
  A bundle that carries a stop for record 90 and also carries record 90 in its
  payload would stop then re-apply 90. A retirement bundle must not carry a record
  90 after the stop; attaching the stop to an existing observer bundle that carries
  only record 1 (or another record) is safer than assuming an empty payload works.
  An empty-record bundle is not present in the fixtures and was not tested.
- The sequence field must be present and advance the observer's unreliable
  replication high-water; the context byte must match the client's
  `m_clientContextInstanceId` (captured as `01`). The meanings of `+0x31` and
  `+0x08` are not established; use their captured values (`01`), do not guess
  new ones.
- This is a wire-contract result only: server `Bundle` code still has no fields for
  the control block (no code was changed here), and runtime effect of an embedded
  stop on the client was not probed.

## Reproducible recipe

PowerShell / Zword on stock `D:\Games\New World\Bin64\NewWorld.exe`
(SHA-256 `30fe6461...`):

```text
zword read_class 0x148503e78                 # fits: slot 4 writer, slot 5 reader
zword decompile 0x14644c520                  # -> 0x146ae8330
zword decompile 0x14646d570                  # -> initializes body, calls 0x146b08e40
zword decompile 0x146ae8330                  # writer field order
zword decompile 0x146b08e40                  # reader field order
zword decompile 0x146a69f40                  # embedded control writer
zword decompile 0x146a6f060                  # embedded control reader
zword decompile 0x146168410, 0x1461adf60,
  0x140877c30, 0x14087b910                   # optional sequence: presence + prefix-varint64
zword decompile 0x1406c1240, 0x1406d9950,
  0x14278a4e0                                # getters: +0x30, +0x28, +0x31
zword decompile 0x146ab2970, 0x145c564b0      # split = C + stopCount*2, end = C+0xc8
```

Fixture check (same parser used for the earlier finding): decode `00 01`, type varint
`08`, presence `01`, prefix-varint64 seq, `+0x30,+0x31,+0x08,+0x09`, VLQ32
stopCount, VLQ32 totalCount, then payload length and bytes. Result: 78/78 valid
redacted bundles and 53/53 `wire-fixtures` bundles have fields `01 01 01 01 00 00`
after seq, zero entries, and exact payload length; 0 fixtures have a nonzero entry.

## Limits / what remains unknown

- No live client or probe: the `message+0x09 != 0` control branch was not observed at
  runtime, and the downstream visual removal remains the other finding's open link.
- No sanitized capture has a **nonzero** stopCount or totalCount, so the on-wire
  bytes of a real u16 entry and a real embedded stop are inferred from the writer
  (`htons` helper) and reader (`ntohs` helper), not witnessed in an official capture.
- The semantic names/effects of header bytes `message+0x31` and `message+0x08` are
  unnamed; their observed constant is 1. The exact meaning of the stop handler's
  third argument (this `+0x08` byte) was not traced here.
- An empty-record payload with control was not observed or tested; whether the
  client accepts a bundle with control plus zero records is unverified.
- Standalone `0x09` was intentionally not re-analysed; no claim is made about it
  except that the embedded block is serialized by `0x08`'s own writer/reader.

## Server consequence

- **Client expectation:** a `0x08` bundle body after marker `00 01 08` carries an
  optional sequence (presence byte + prefix-varint64; `message+0x28`), a context
  byte `message+0x30`, an unnamed byte `message+0x31`, booleans `+0x08` and
  `+0x09`, then (when `+0x09` is 1) VLQ32 stopCount, VLQ32 totalCount <=100, and
  totalCount big-endian u16 interestIds (first stopCount stop, rest pause), then
  VLQ32 payload length and records. The client's handler applies stop entries before
  payload records and ACKs only at the Carrier layer (no application reply).
- **Server ownership/validation:** the server owns these bundle bytes. Current
  worldd already emits the captured empty-control form (the same header constants
  and two zero counts); it has no API/fields yet to set stopCount/totalCount or
  entries. Any future implementation must preserve the sequence high-water
  invariant, the exact payload length, and the totalCount <= 100 limit.
- **Invariants:** never include record 90 in the same bundle after a stop for 90;
  send stop entries as big-endian u16 interestIds matching the observer's record
  id; do not omit/guess the unnamed header bytes—reuse captured values; do not add
  another lost header in place of the now-known fields.
- **Smallest next test / probe:** offline: encode the one-stop body above and prove
  the stock reader accepts it via a decoder/unit fixture (or when code is allowed,
  add a control field to the bundle codec with a byte-level test); live later: hook
  `0x14175dbe0` / `0x141734880` or observe entity removal on both range exit and
  close while sending the embedded stop. Blocking a perfect server: runtime
  acceptance/visual effect of an embedded stop and the unnamed header bytes'
  semantics; no official capture with a nonzero control list exists yet. Related:
  [pending-peer-close-ghost](../pending/peer-close-ghost.md),
  [finding-2026-12-26-remote-actor-visual-removal-trigger](2026-12-26-remote-actor-visual-removal-trigger.md).
