---
id: finding-2026-12-26-embedded-control-in-state-bundle-0x08
date: 2026-12-26
title: ReplicatedStateBundle 0x08 has no documented embedded-control wire layout; sanitized fixtures and local code carry only the fixed empty prologue
status: superseded
replaced_by: finding-2026-12-26-state-bundle-0x08-serialization-control
evidence: [capture, static-data, decompile, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x8]
functions: [0x14175dbe0, 0x146438330]
cards: [flow.world-entry.rung.spawn, flow.presence]
runs: []
source: sanitized replay/wire fixtures, server state-bundle code and stock NewWorld.exe static check on 2026-12-26
---

## Question

How is the ReplicationControl data that the StateBundle handler reads embedded in a
`ReplicatedStateBundle` (wire `0x08`), which fields are documented, and can a server
retire a remote player through that embedded control without inventing headers?

Scope: `0x08` embedded control only. Standalone wire `0x09` `ReplicationControl` was
not re-analysed; its existing static description is in
[finding-2026-12-26-remote-actor-visual-removal-trigger](2026-12-26-remote-actor-visual-removal-trigger.md).
No live client, probe, code edit or secret was used.

## 1. What the sanitized 0x08 fixtures actually contain (measured)

The complete observed `0x08` body layout is:

```
00 01 08                         typed marker (3 bytes)
01 <prefix-varint replication>   prologue head + counter
01 01 01 01 00 00                six fixed bytes (PROLOGUE_TAIL)
<prefix-varint payload_length>
<records: [u8 record_id][u8 fragment_count][fragment...]>
```

Measured across every sanitized `0x08` source checked:

- `research/fixtures/replay/messages-redacted.txt`: 79 `0x08` blocks. **78** are valid
  canonical bundles: marker `00 01 08`, head `0x01`, tail exactly `01 01 01 01 00 00`,
  declared payload length == all remaining bytes (no trailing bytes). The 79th,
  `0x25_T0x8_R.bin`, has a datagram preamble/broken marker (as already recorded in
  [finding-2026-12-19-spawn-baseline-extents-and-remote-actor-partial](2026-12-19-spawn-baseline-extents-and-remote-actor-partial.md))
  and does not change this.
- `research/fixtures/wire/wire-fixtures.json`: all **53** `state_bundles` entries have
  marker `00 01 08`, head `0x01`, the same tail `01 01 01 01 00 00`, and declared
  payload length equal to the remaining byte count. No entry contains a stop list, pause
  list, control count or trailing block.
- `research/fixtures/wire/wire-bodies.json`: the single wire `0x8` record
  (`corpus:0x2a_T0x8_R.bin`, `header_len: 3`, `payload_len: 46407`) has 46,404 body
  bytes after the marker: the same 8-byte prologue + varint 46,393 + exactly 46,393 bytes
  of records. No control bytes.
- Remote record example: `wire-fixtures.json` state bundle 21 (`0x8a_T0x8_R.bin`,
  678 bytes) is exactly `00 01 08 01 17 01 01 01 01 00 00 99 0a 5a 10 1d ...`:
  3 marker + 8 prologue + 2 length bytes + 665 payload = 678; record id `0x5a` (90)
  and fragment count `0x10` (16) start at byte 13. There is no room for a control
  block in this captured record.

The six bytes `01 01 01 01 00 00` are invariant in every valid captured bundle. No
sanitized fixture varies them or shows a nonzero control list; therefore no fixture
identifies which (if any) of those bytes carry a control-present gate or count, nor
where u16 entries would go if nonzero.

## 2. What records and local code document

- `server/crates/everfall-wire/src/state_bundle.rs` implements the only object codec
  for this wire type. It names `STATE_BUNDLE_TYPE = 0x08`, `PROLOGUE_HEAD = 0x01` and
  `PROLOGUE_TAIL = [0x01, 0x01, 0x01, 0x01, 0x00, 0x00]`; its `Bundle<T>` has only
  `replication_seq` and `records`. `Bundle::decode` rejects a prologue-tail change and
  requires `declared_payload_length == reader.remaining()`; `Bundle::encode` always emits
  the fixed tail and no control block. The round-trip test `0x9e_T0x8_R.bin` checks
  all 7,167 bytes.
- `server/crates/everfall-world/src/ladder.rs` wraps `bundle.encode()` with a VLQ32
  length; no control fields are added. A grep of the server crates for
  `ReplicationControl|stopCount|pauseCount|stop_ids|pause_ids|controls` finds no
  representation. The current server can write only the observed fixed layout.
- Cards/records: `flow.world-entry.rung.spawn` documents the spawn record fields
  (`payload_length`, `record_id`, `fragment_count`, `fragments`, `actor_id`,
  `local_player_uuid`, positions). The client-function record
  `statebundle_record_model_VERIFIED_20261010` documents the same 8-byte prologue,
  length and record sequence. **No card or record documents a wire field for embedded
  replication control.**
- The only client reference is in
  [finding-2026-12-26-remote-actor-visual-removal-trigger](2026-12-26-remote-actor-visual-removal-trigger.md):
  StateBundle handler `0x14175dbe0` reads control lists from the decoded message at
  `message+0x38`. Re-reading `0x14175dbe0` on stock build `30fe6461...` (Zword
  decompile, no runtime) confirms the branches: it tests byte `message+0x09`; when
  nonzero it takes two u16 ranges from the object at `message+0x38` (stop range from
  `CommandData(message+0x38)` to `sub_146ab2970(message+0x38)`, pause range from that
  split to the container end; `stopCount`/`pauseCount` are `(end-start)/2`), logs
  `StateBundle ReplicationControl BEGIN`, and calls `sub_141734880` per stop entry and
  `sub_1417344e0` per pause entry with byte `message+0x08` as the third argument.
  Those are **decoded object offsets**, not documented wire offsets. The local records
  and fixtures do not map `message+0x08`, `message+0x09` or `message+0x38` to bytes of
  the `0x08` body, nor give the count/entry encoding or whether entries share the
  standalone `0x09` field order. The message-object reader/writer that populates those
  fields was not traced here.

## 3. Answer: can 0x08 embedded control retire without inventing headers?

**No, not from the local evidence available.** The observed `0x08` layout has no
control bytes and no documented field boundary inside the fixed six-byte tail. A
server trying to emit an embedded stop list would have to invent at least: the flag or
offset that makes `message+0x09` nonzero (and the value of `message+0x08`), where the
two u16 lists and their counts sit relative to `PROLOGUE_TAIL`, whether padding/length
changes, and the count encoding and stop/pause split. None is measured or documented;
adding bytes to the current body would also violate `Bundle::decode`'s exact payload
length and the fixed-tail check. The only safe server behavior is to keep the verified
layout and not claim `0x08` can retire an actor until a real bundle with nonzero
embedded control is captured or the `ReplicatedStateBundle` message reader/writer is
mapped field for field.

## Reproducible recipe

From the repository root:

```powershell
# sanitized fixture layout: count 0x08 blocks and inspect types
Select-String -Path research\fixtures\replay\messages-redacted.txt -Pattern "^type: 0x8 " | Measure-Object
Select-String -Path research\fixtures\replay\messages-redacted.txt -Pattern "file: 0x8a_T0x8_R.bin" -Context 0,12
# server codec fields and absence of control fields
Select-String -Path server\crates\everfall-wire\src\state_bundle.rs -Pattern "STATE_BUNDLE_TYPE|PROLOGUE_|replication_seq|records"
git grep -n -i -E "ReplicationControl|stopCount|pauseCount|stop_ids|pause_ids|controls" -- server/crates/everfall-wire server/crates/everfall-world server/crates/everfall-worldd
```

For fixture-wide checks: parse each `0x08` block / `wire-fixtures.json` `state_bundles`
body, decode marker `00 01`, type varint `08`, head `01`, replication varint, six tail
bytes, length varint, and compare length with remaining bytes. The measured result was:
78/78 valid redacted bundles and 53/53 `wire-fixtures` bundles have tail
`01 01 01 01 00 00` and exact length; 0 have trailing control bytes.

Static client check (stock `D:\Games\New World\Bin64\NewWorld.exe`, SHA-256
`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`):
`zword decompile 0x14175dbe0` (StateBundle handler control branch);
`zword decompile 0x146438330` (type factory only). No live client or probe.

## Limits / what remains unknown

- No sanitized capture of a `0x08` bundle with a nonzero control list exists in the
  checked fixtures (official redacted replay 78 valid bundles, 53 wire fixtures, 1
  wire-body). Absence in these files is not proof that the official server never sends
  one.
- The decoded message object offsets `+0x08`, `+0x09` and `+0x38` are static handler
  reads; the `ReplicatedStateBundle` message object constructor/reader mapping them to
  wire is unverified. It is unknown whether the control lists would be encoded in the
  invariant tail, before the payload, in a separate field, or are always empty for this
  message.
- Standalone `0x09` was deliberately not re-analysed here; its header fields remain
  layout-only per the existing finding.
- No runtime log or probe observed the `rdx[9] != 0` branch executing in a live client;
  no stock/private live run was made. No entity/NPC behavior is claimed from this
  embedded-control path.

## Server consequence

- **What the client expects on 0x08:** only the documented bundle framing above is
  observed: marker `00 01 08`, fixed prologue, exact payload length, records. The
  decoded handler has potential embedded stop/pause lists at `message+0x38`, but the
  wire representation needed to populate them is not known. The client returns no
  application acknowledgement for these lists in any sanitized capture.
- **Ownership/validation:** the server owns the bundle bytes and must not invent fields;
  the current local codec validates fixed tail and exact length. No server code stores
  or emits embedded control, and no code should wire guessed bytes into the prologue or
  payload.
- **Invariant:** leave the `0x08` encoder compatible with the observed 78/53 fixtures;
  never add trailing bytes to a bundle trying to carry a stop list, and do not reuse
  the standalone `0x09` layout as if it were the embedded one without evidence.
- **Smallest next test / probe:** capture a real `0x08` state bundle around a remote
  player removal (or find one in an official capture) with a nonzero control list and
  diff it against the fixed layout; alternatively, in a later static pass, trace the
  `ReplicatedStateBundle` message reader/writer to map `message+0x08`, `+0x09` and
  `+0x38` to wire offsets and entry encoding. A live observer hook of `0x14175dbe0`
  could record the decoded counts/entries and confirm the branch.
- **What blocks perfect server:** the wire layout/field names of the embedded control
  and whether any official server actually uses it for area exit or disconnect. Until
  resolved, `0x08` embedded control cannot be implemented for retirement without
  guessing headers; related open item:
  [pending-peer-close-ghost](../pending/peer-close-ghost.md).

## Correction

Superseded by [finding-2026-12-26-state-bundle-0x08-serialization-control](2026-12-26-state-bundle-0x08-serialization-control.md).
That finding reads the stock `ReplicatedStateBundle` writer/reader and maps the wire
body: the old "prologue head + sequence varint" is the optional sequence field at
`message+0x28`; the first fixed byte is the context byte at `message+0x30`; the two
trailing zero bytes are verified empty VLQ32 `stopCount` and `totalCount` from the
embedded control writer/reader, not an unexplained prologue. The wire layout and the
conditions for a single embedded stop entry are now documented; this earlier finding's
conclusion that the wire representation was unavailable is withdrawn.
