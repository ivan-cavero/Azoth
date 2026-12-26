---
id: finding-2026-12-26-remote-actor-visual-removal-trigger
date: 2026-12-26
title: A ReplicationControl stop entry for the remote player's interestId 90 starts the GDE removal; 0xa8 does not
status: current
replaced_by:
evidence: [decompile, static-data, capture, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x9, 0x8, 0xa8]
functions: [0x14643fa70, 0x141718840, 0x146438530, 0x146ae8480, 0x146b09040, 0x141734880, 0x1417344e0, 0x141718de0, 0x14175dbe0, 0x14175e1ab, 0x14178ea40, 0x14178fbc0, 0x1417b5530, 0x146438330]
cards: [flow.presence, msg.client-add-entry]
runs: [run-20261226-live-close-rejoin]
source: Zword decompile of stock NewWorld.exe 30fe6461 on 2026-12-26, research/fixtures/replay/messages-redacted.txt:83028 and findings 2026-12-26-client-actor-removal and 2026-12-19-spawn-baseline-extents-and-remote-actor-partial
---

## Question

Which client message or condition starts the visual withdrawal of a remote player, and
does it really address a remote player rather than another actor or a generic record?

Build: stock `NewWorld.exe` SHA-256
`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`, read statically with
Zword. Local capture line only, no client, probe or server run.

## Answer in one paragraph (measured static; the final visual link is inferred)

The client's own stop path is the **ReplicationControl stop list**: standalone wire
`0x09` `ReplicationControl` (Hub trait, GUID
`FE59B513-CEB7-4BC2-80E6-545A8C492591`, record_fn `0x146438530`, message vtable
`0x148503e48`), or the same control lists embedded in a `0x08` `ReplicatedStateBundle`
at message+0x38. Each stop entry is a `u16` **interestId** (the state record id). For
the remote player that id is **90 (0x5a)**, the same record id the official redacted
replay uses for a remote actor in `0x8a_T0x8_R.bin`, and the same record the 1.460
live run used for the remote body. The stop entry reaches
`0x141734880`, which looks up the same per-interest slot table as the state record
handler, logs `ReplicationStop: clearing metadata and removing actor from gde list
immediately`, removes the actor's GDE entry from the GDE list, calls `0x14178fbc0`
(offline-portrayal-cache / GDE removal) and clears the slot. This is the direct
counterpart of `StartPortrayingGDE` in `0x141718de0`, which created the GDE for that
same interestId/actor. The downstream event listeners that finally unload the slice /
destroy the remote entities were not traced to a named call (see Limits).

## Measured static: the ReplicationControl message (wire 0x09)

- Message identity from `research/derived/message-names.json`: wire `0x9`, index 9,
  GUID `FE59B513-CEB7-4BC2-80E6-545A8C492591`, name `ReplicationControl`, trait `Hub`,
  record_fn `0x146438530`, lambda `0x146a4e5d0`, type descriptor `0x14a2624c0`.
  `0x146438530` installs vtable `0x148503e48` on a 0x10-byte object wrapper.
- Client handler in the GameMessagePort handler `0x14643fa70`: after the type check
  against `0x146438530` (call at `0x14643fea3`) and the clientContextInstanceId/seq
  checks (`0x14643ff50` calls `0x141718840`), the standalone message reaches
  `0x141718840`. The same function is reached from the pending-reliable queue path
  `0x146457150` (`0x14645757a`).
- `0x141718840` logs `Recv ReplicationControl` (string `0x1480426e0`) with `seq`,
  `stopCount` (`0x1480426d0`) and `pauseCount` (`0x1480426c0`), then walks the stop
  half `[vfunc_0(rdx), sub_146ab2960(rdx))` and calls `0x141734880(rcx, u16, 0)` per
  entry (call site `0x141718a59`, bytes `e822be0100`), then walks the pause half
  `[sub_146ab2960(rdx), slot_13(rdx))` and calls `0x1417344e0(rcx, u16, 0)`.
  `vtable_148207790::slot_0` returns `rcx+0x18`; `sub_146ab2960` returns
  `rcx + (*(u32*)(rcx+0x420) + 0xc)*2` = vector start + stopCount*2; so the field at
  object+0x420 is the split index between stop and pause entries.
- The same control lists are also embedded in a `0x08` `ReplicatedStateBundle`:
  `0x14175dbe0` (the StateBundle handler that logs `Recv StateBundle` at
  `0x148042718`; callers `0x14643fa70` at `0x14643fdd5`/`0x14643fe43` and
  `0x146457150` at `0x1464574f7`) reads `message+0x38` and logs
  `StateBundle ReplicationControl BEGIN` (`0x148042730`) with stop/pause counts, then
  calls the same `0x141734880(rcx, u16, rdx[8])` at `0x14175e00b` for each stop entry
  and `0x1417344e0` for each pause entry.
- Body layout from the message's marshal/unmarshal pair (vtable `0x148503e48` slot 4
  `0x14644c530` -> `0x146ae8480`; slot 5 `0x14646d630` -> `0x146b09040`; helpers
  `sub_146168410`, `sub_140876e10`, `sub_140877b10`, `sub_140876e40` (htons),
  `sub_1461adf60`, `sub_14087a330`, `sub_14087b760`, `sub_14087a360` + `ntohs`):
  1. one flag byte; if 1, a prefix-varint u64 follows (`sub_146168410` /
     `sub_1461adf60`, sentinel `0xffffffffffffffff` = 0). The flag byte values other
     than 0/1 are rejected by the reader.
  2. one raw byte (`sub_140876e10` / `sub_14087a330`).
  3. prefix-varint u32 `stopCount` (object+0x420).
  4. prefix-varint u32 `totalCount`; writer emits 0 if > 0x200 and the reader rejects
     > 0x200 (error 4).
  5. `totalCount` u16 **big-endian** entries (`htons` on write, `ntohs` on read); the
     first `stopCount` are **stop interestIds**, the remaining
     `totalCount - stopCount` are **pause interestIds**.
  There is no cause/reason/flag per entry: the message only names interestIds to
  stop or pause.

## The stop handler: what actually happens per interestId

`0x141734880(uint64_t* rcx, uint16_t interestId, uint8_t flag)`:

- Logs `interestId` (schema string `0x1480427b0`, line 210 of its body).
- Indexes the same state-record slot table as the StateBundle apply handler:
  `slot = rcx + 0x608 + interestId*0x10` (in 0x141734880 it is
  `((uint64_t)*(uint16_t*)(rsp+0x10) << 4) + rcx + 0xc1` where `rcx+0xc1` is byte
  +0x608 because rcx is `uint64_t*`; `0x141718de0` uses the identical
  `((interestId << 4) + (v8 + 0x608))` at line 267).
- If the slot's record pointer is non-null: logs
  `ReplicationStop: clearing metadata and removing actor from gde list immediately`
  (string `0x148042870`, xref `0x1417349fb`), prints `actorId` from slot-object+0x870,
  calls `0x14178fbc0(rcx, *(slot-object+0x880))` at `0x141734a94` (the GDE removal),
  erases the actor from the GDE list hash table at `rcx[0x200c8]`/`rcx[0x200c9]`
  (byte offsets +0x100640/+0x100648), clears the slot fields, releases the record,
  and zeroes `slot+0`.
- If the slot was empty and the flag is 0: logs
  `Received stop replication for unknown actor. Possibly already handled
  interestId.` (string `0x148042810`) and does nothing.
- `0x1417344e0` is the pause counterpart (`Received pause replication for unknown
  interestId`); it pauses replication for that interestId and can call `0x14178fbc0`
  only under the paused-replication limit condition, so the stop list, not pause, is
  the unconditional removal list.

`0x14178fbc0(rcx, gdeId)` (callers: `0x141734880`, `0x1417344e0`, `0x14178ea40`):

- For a non-nil GDE id it logs `Removing offline portrayal cache entry for GDE.`
  (`0x148042690`), erases the GDE from the offline portrayal cache map at
  `rcx[0xba]/rcx[0xbb]` (byte +0x5d0; entries are 0xd0 bytes) and emits the
  event/command `0x140571604` via `sub_14156e040`; for the other branch it calls
  `0x1417b5530(rcx, gdeId, 0, 0)`, which unlinks the GDE from the tables at
  `rcx[0x23]` (byte +0x118) and `rcx[0x11]` (byte +0x88, the same table that
  `0x14178ea40` uses to look up a GDE) and emits events `0x14057162c`/`0x140571604`
  through `sub_14156d600`/`sub_14156cb00`.

## Why this is the remote player and not a different actor

- The StateBundle record handler `0x14175dbe0` parses each record, passes its record
  id (u16) to `0x141718de0` at `0x14175e1ab`, and `0x141718de0` logs it as
  `interestId` (`0x1480427b0`) and indexes the same `+0x608 + interestId*0x10` slot
  table. So StateBundle record id == interestId == the u16 in the stop list.
- `0x141718de0` is the GDE portrayal apply handler: its log strings are
  `StartPortrayingGDE {seq= actorId=` (`0x1480429e0`, `0x1480429d0`),
  `StartPortrayingGDE from existing gdeMetadata` (`0x148042a00`),
  `Received new local player metadata, updating m_localPlayersServerGDERef.`,
  `Received repeated metadata oldActorId`, plus `GDE not present...`. On the new-GDE
  branch it stores the actor id at slot-object+0x870, logs it, and calls
  `0x14178ea40(manager, slot-object+0x860, ...)` at `0x14171965d` and `0x141719acf`
  (instruction bytes `e8de530700` -> `0x14178ea40`). `0x141734880` uses the same
  `+0x870` actorId and `+0x880` gdeId fields of the same slot-object, so the stop
  handler removes the very GDE that `StartPortrayingGDE` created for that interestId.
- The remote player's record. The committed official replay has
  `research/fixtures/replay/messages-redacted.txt:83028` `0x8a_T0x8_R.bin`, type
  `0x8` (8), 678 bytes, R, raw starts
  `00 01 08 01 17 01 01 01 01 00 00 99 0a 5a 10 1d ...`; the record id byte `5a` =
  90 is the remote actor record (already parsed in
  finding-2026-12-19-spawn-baseline-extents-and-remote-actor-partial: record 90, 665
  payload bytes, actor_id at payload 456..472). The local player uses record id 1
  (spawn record `0x2a_T0x8_R.bin`, 48 fragments), and the local metadata branch is
  `0x141717d30`..`0x141718362` (`Received new local player metadata...`). The live
  1.460 two-client test created the remote `slices/remoteplayer.dynamicslice` entities
  on `0xa4` + record 90 and logged 26 `remoteplayer.dynamicslice` warnings at the
  remote enter instant. So a stop entry carrying 90 targets the remote player's
  interest record and its remoteplayer GDE/actor id, not the local player record 1.
- The message is generic by interestId: the client will also stop whatever record id
  is listed, so "corresponds to a remote player" is established by the id (90 for
  this remote actor in the official replay and our server), not by any actor-type
  field in ReplicationControl.

## Alternatives checked (not assumed to be the path)

- `0xa8` `ClientRemoveEntryMsg`: own finding
  `finding-2026-12-26-client-actor-removal` measures its handler as an erase from the
  stream processor's send-routing authorization vector only; no entity/GDE call.
- `0x397` `DeleteActorMessage` and `0x79` `AddActorMessage`: both are registered under
  trait `IPC` (strings at `0x14857fe88`/`0x1485800e0`, typeinfo
  `...InstallRegistrationHook@VDeleteActorMessage@IPC...`), not the Hub/GameMessagePort
  client message path; their factories `0x146ac5c00`/`0x146ac20a0` have only
  registration-hook callers in this image. No capture or live run shows them.
- `0x866` `AddPortrayalToClientsMsg` / `0x878` `RemovePortrayalFromClientsMsg` are
  `ServerContext` (MB) messages (typeinfo at `0x14a154760`/`0x14a154910`), and
  `nw_destroyGDE` (`0x147fd1160`/`0x147fd11a8`, description "Destroys GDE with
  matching entityID, does not work on offline GDEs.") is a console debug command whose
  only code reference is registration function `0x141031800`. None is tied to the
  remote-actor replication path on this build.
- `0x08` `ReplicatedStateBundle` by itself only starts/updates GDEs
  (`StartPortrayingGDE`); merely ceasing to send record 90 has no stop path in the
  code read here.

## Reproducible recipe

Stock `NewWorld.exe` `30fe6461...` (binary_id same) with Zword:

- `zword decompile 0x14643fa70` (GameMessagePort handler; the 0x09 branch at its
  lines 256-292) and `zword decompile 0x141718840` (handler, call site 0x141718a59).
- `zword decompile 0x146438530` (ReplicationControl singleton; vtable `0x148503e48`),
  `zword read_class 0x148503e48`, `zword decompile 0x146ae8480` (writer),
  `zword decompile 0x146b09040` (reader); `zword decompile 0x146168410`,
  `0x140876e40`, `0x14087a360` for the encodings.
- `zword decompile 0x141734880` (stop path; string xref at `0x1417349fb`, call
  `0x141734a94`), `zword decompile 0x14175dbe0` (StateBundle handler; call
  `0x141718de0` at `0x14175e1ab`, `0x141734880` at `0x14175e00b`),
  `zword decompile 0x141718de0` (GDE apply; `StartPortrayingGDE` strings, call
  `0x14178ea40` at `0x14171965d`/`0x141719acf`), `zword decompile 0x14178fbc0`,
  `0x1417b5530`, `zword decompile 0x141718840`.
- Official record id check: read
  `research/fixtures/replay/messages-redacted.txt` lines 83028-83034
  (`file: 0x8a_T0x8_R.bin`, `type: 0x8`, `size: 678 bytes`, raw `... 5a 10 ...`).

No sweep and no live run; Zword used the cached binary_id.

## Limits (what is and is not verified)

- **No live probe and no code edit.** The handler chain is static decompilation; no
  runtime call count, read of slot tables, or Game.log line was captured for
  ReplicationControl. The client log level may not print `ReplicationStop` in normal
  Game.log.
- **No capture of wire 0x09 or of a stop list** exists in the committed fixtures; the
  official replay shows only that remote actor record 90 exists in a 0x08 bundle
  (`0x8a_T0x8_R.bin`). Whether Amazon's server sends standalone 0x09, embeds the stop
  list in the 0x08 bundle, or both, is not measured.
- **Final visual teardown not traced to a named call.** `0x141734880` -> `0x14178fbc0`
  -> `0x1417b5530` removes the GDE entry and emits events `0x140571604`/`0x14057162c`;
  the listener(s) that unload the `remoteplayer.dynamicslice` / destroy the render
  node and entities were not followed. Calling this the start of visual withdrawal is
  inferred from the StartPortrayingGDE / ReplicationStop pairing, the shared interestId
  slot and actorId/GDE fields, and the absence of any other wire-to-GDE removal path
  found here.
- **Body fields 1 and 2 of 0x09 are layout-only** (flag + optional prefix-varint u64,
  then one byte); their names are not proven, so their server values must not be
  guessed. The bundle-embedded control at message+0x38 uses the same two u16 lists
  but its full wire layout was not decoded here.
- **Other actor types.** `0x141734880` is generic per interestId; the same stop path
  would apply to any record id (local player 1, world entities, NPCs). The remote
  player identification above is for record id 90, the remote actor record in the
  official replay and the current worldd. Area exit, entity destruction and disconnect
  all could use the same stop list (no reason field); whether the official server uses
  different messages for those causes is unknown.
- Stock vs private client and other builds not tested; `0x14178ea40`/`0x14178fbc0`
  map/event offsets are raw static offsets only (no field names promoted).

## Server consequence

- **Direction and shape:** server -> client on the state-replication path, a
  ReplicationControl message (wire `0x09`, Hub, GUID `fe59b513-ceb7-4bc2-80e6-545a8c492591`)
  whose stop list holds `u16` big-endian interestIds, or the same stop list inside the
  `0x08` bundle control block. One entry is enough; cap 512 entries total, stopCount
  prefix splits stop/pause. No reason field exists; it cannot distinguish area exit,
  entity destroy or disconnect.
- **Current server gap:** worldd sends `0xa8` (`ClientRemoveEntryMsg`, routing-auth
  revocation) and stops record 90, but never sends a ReplicationControl stop entry.
  The client code here has no GDE removal without that stop (or the pause-limit
  branch), which explains why observers still drew the remote actor after the leave
  ACK in run-20261226-live-close-rejoin and why 0xa8 alone did not remove the body.
- **Proper implementation needed:** send a ReplicationControl stop for the remote
  player's interestId (record id 90 in the official replay and current worldd trials)
  in addition to/in the right order with `0xa8`, then verify the client runs
  `0x141734880` and the GDE disappears. Before Rust encodes it, the two unnamed 0x09
  body fields (flag/optional u64 and the one byte) and the bundle-embedded control
  layout need a capture or a measured send; do not invent their values.
- **Invariants / smallest check:** the stop id must be the same record id as the
  remote player's ReplicatedStateBundle record (90), never the local record 1; a stop
  for an empty slot logs `Received stop replication for unknown actor` and does
  nothing. Smallest test: in a future live run, hook `0x141734880` (args:
  interestId) and `0x14178fbc0` on the observer while sending the stop from worldd,
  or check the observer's entity/slice count; a log-only send/ACK check cannot prove
  the GDE removal. Blocking a perfect server: no official capture of this stop, and
  downstream slice/entity teardown unverified (pending-peer-close-ghost). Related:
  finding-2026-12-26-client-actor-removal,
  finding-2026-12-26-leave-delivered-acked-not-removed, pending-client-rejoin-crash.