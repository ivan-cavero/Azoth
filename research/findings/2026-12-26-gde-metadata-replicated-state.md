---
id: finding-2026-12-26-gde-metadata-replicated-state
date: 2026-12-26
title: GdeMetadataReplicatedState type 10 is a 38-byte slice GUID, tag and actor id, and local and remote player records use the same slice GUID
status: current
replaced_by:
evidence: [capture, decompile, static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x8]
functions: [0x141718de0, 0x14178ea40, 0x1416d0740, 0x1414e97d0]
cards: []
runs: []
source: research/fixtures/replay/messages-redacted.txt, research/derived/spawn-fragments.json, research/fixtures/wire/wire-bodies.json and Zword decompile of stock NewWorld.exe 30fe6461
---

## Question

What is the wire shape of the type-10 fragment that names an actor's slice, do local
and remote player records share one slice GUID, and what does the GDE apply path use?

Build: stock `NewWorld.exe` SHA-256
`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`, read statically
with Zword and from committed sanitized fixtures. No live client, probe or server run.

## Measured: type 10 is GdeMetadataReplicatedState, 38 bytes

- `research/derived/message-names.json`: wire/type index 10, GUID
  `203DC8C7-0C60-454B-A46F-566114314B84`, name `GdeMetadataReplicatedState`,
  trait MB, record_fn `0x1416D0740`, registration lambda `0x1414E97D0`
  (also in `research/derived/spawn-fragments.json` fragment 23, key 0, type 10).
- The local spawn record 1 fragment 23 (`spawn-fragments.json`, payload 38 bytes;
  record payload offset 29,707, header 2 bytes) has payload:
  `01 03` | 16-byte slice GUID `A660EEEB-EBC7-5CB7-BE6B-AB11EB831731` |
  `00 00 00 02` | 16-byte actor id `1A954ABC4B3185BFBE37C3D8592618E0`.
  The actor id sits at payload offset 22 (record payload 29,731), matching the
  recorded actor_id span in finding-2026-12-19-spawn-baseline-extents-and-remote-actor-partial.
- Remote player record 90 (seq 0x8a, `0x8a_T0x8_R.bin`, wire `0x8`, record payload
  length 665) carries the same type-10 fragment: header `00 0A` at record payload
  432, then the identical 22-byte prefix `01 03` + the same 16-byte slice GUID
  `A660EEEB-EBC7-5CB7-BE6B-AB11EB831731` + `00 00 00 02`, then actor id
  `84515AE9909636E95F2D6DF3D0440C0E` at record payload 456..471.
- So the local player (record 1) and the remote player (record 90) use the SAME slice
  GUID. That GUID is the asset GUID the client logs for
  `slices/remoteplayer.dynamicslice` (`A660EEEB-...:64`,
  finding-2026-12-19-spawn-baseline-extents-and-remote-actor-partial).
- The old replay tool `entities.slice_actor_ids` (git 8900382c) anchored on the same
  16-byte GUID followed by `00 00 00 02` and then the 16-byte actor id; the same
  anchor found actor ids in 12 captured record ids (1, 29, 30, 60, 79, 87, 88, 89, 90,
  91, 92, 93, 94). Whether every one uses the same GUID is checked next.

## Measured static: functions on the GDE metadata path

- `0x141718DE0` (GDE state apply, called per record from the StateBundle handler
  `0x14175DBE0`): indexes the handler-slot table at `state + 0x608 + interestId*0x10`;
  a slot object holds metadata at `+0x860`, actorId at `+0x870` and gdeId at
  `+0x880`. It logs `StartPortrayingGDE {seq= actorId=`, calls
  `0x14178EA40(manager, slot+0x860, ...)`, and calls `0x14178FBC0` on removal.
- `0x14178EA40` receives the `slot+0x860` metadata pointer, reads `rdx[4]`
  (metadata+0x20) as the GDE key and copies the 16 bytes at `rdx[0x10]` into its
  internal entry, and looks the entry up in the maps at `+0xB8` and `+0x88`
  (removal path `0x1417AC010`/`0x14178FBC0`).
- `0x1416D0740` is the type-10 recording/registration helper (parses the GUID text
  at `0x148009200`); `0x1414E97D0` is the InstallRegistrationHook lambda.
- Meaning of the fields in the slot object and of `01 03` and `00 00 00 02` is not
  established yet: **unknown** (see Limits).

## Unknown / limits

- The field names of the 38-byte type-10 payload are not proven. `01 03` (2 bytes) and
  `00 00 00 02` (4 bytes) are layout only; no semantic name is asserted here.
- How the slice GUID selects the created slice, and whether any branch treats creatures
  differently, was not finished in this finding; the immediate next step is the trace
  from `0x141718DE0` through `0x14178EA40` and the type-10 state codec/class.
- No living probe ran; no server code changed.

## Server consequence

- **Client expects:** server -> client in a wire-0x8 ReplicatedStateBundle, one state
  record whose type-10 fragment is 38 bytes: 2 bytes observed as `01 03`, a 16-byte
  slice GUID, 4 bytes `00 00 00 02`, and the 16-byte actor id. The fragment header is
  varint key 0, varint type 10.
- **Ownership:** the server owns the actor id and the slice GUID; the client's GDE path
  takes the metadata from this fragment and creates/updates the GDE with the actor id.
  The actor id must also be registered with `ClientAddEntryMsg` (0xa4) and removed with
  the stop list (finding-2026-12-26-stop-list-removes-the-remote-player).
- **Invariant:** local and remote player records currently carry the same GdeMetadata
  slice GUID `A660EEEB-EBC7-5CB7-BE6B-AB11EB831731`; do not invent another GUID for a
  creature until step 2/3 resolves the slice table. The stop id must be the record id
  (interestId), not the actor id.
- **Smallest check:** inspect the 12 captured actor records' type-10 fragments (next
  action) and then decode the type-10 state class; live hook of `0x141718DE0`/
  `0x14178EA40` would confirm the slot fields without guessing.

## Update: all 79 bundles and the 13 actor-declaring records

The 79 wire-`0x8` state bundles of the sanitized official replay were decoded and
scanned. The anchor `00 0A 01 03` + `A660EEEB-EBC7-5CB7-BE6B-AB11EB831731` +
`00 00 00 02` occurs 47 times across the 79 bundles. The 13 distinct record ids
below declare an actor id; all 13 use the same 38-byte type-10 shape, the same
2 bytes `01 03` before the slice GUID, and the same u32 `00 00 00 02` after it.
The actor-id prefixes are only the first 4 bytes; full 16-byte ids stay in the
findings/fixtures above.

| record | fragments | actor-id prefix | bytes before GUID | u32 after GUID | slice GUID |
| --- | --- | --- | --- | --- | --- |
| 1 | 48 | 1a954abc | 00 0A 01 03 | 00 00 00 02 | A660EEEB-EBC7-5CB7-BE6B-AB11EB831731 |
| 29 | 19 | 3c757da5 | 00 0A 01 03 | 00 00 00 02 | A660EEEB-EBC7-5CB7-BE6B-AB11EB831731 |
| 30 | 17 | e2917c2c | 00 0A 01 03 | 00 00 00 02 | A660EEEB-EBC7-5CB7-BE6B-AB11EB831731 |
| 60 | 20 | e440562d | 00 0A 01 03 | 00 00 00 02 | A660EEEB-EBC7-5CB7-BE6B-AB11EB831731 |
| 79 | 17 | fe77eefa | 00 0A 01 03 | 00 00 00 02 | A660EEEB-EBC7-5CB7-BE6B-AB11EB831731 |
| 87 | 20 | 5eeaa657 | 00 0A 01 03 | 00 00 00 02 | A660EEEB-EBC7-5CB7-BE6B-AB11EB831731 |
| 88 | 20 | 4c48151b | 00 0A 01 03 | 00 00 00 02 | A660EEEB-EBC7-5CB7-BE6B-AB11EB831731 |
| 89 | 21 | c229bb14 | 00 0A 01 03 | 00 00 00 02 | A660EEEB-EBC7-5CB7-BE6B-AB11EB831731 |
| 90 | 16 | 84515ae9 | 00 0A 01 03 | 00 00 00 02 | A660EEEB-EBC7-5CB7-BE6B-AB11EB831731 |
| 91 | 19 | dcf7ff88 | 00 0A 01 03 | 00 00 00 02 | A660EEEB-EBC7-5CB7-BE6B-AB11EB831731 |
| 92 | 19 | c0f655ce | 00 0A 01 03 | 00 00 00 02 | A660EEEB-EBC7-5CB7-BE6B-AB11EB831731 |
| 93 | 18 | 9c5c7eb3 | 00 0A 01 03 | 00 00 00 02 | A660EEEB-EBC7-5CB7-BE6B-AB11EB831731 |
| 94 | 17 | 8e4972ff | 00 0A 01 03 | 00 00 00 02 | A660EEEB-EBC7-5CB7-BE6B-AB11EB831731 |

All 13 are the same GUID: none differs from `A660EEEB-EBC7-5CB7-BE6B-AB11EB831731`,
so by this anchor the official captures contain no non-player/creature slice GUID.
This does not prove that the 13 are players only; names/components were not proved here.

### Additional type-10 GUIDs: candidates only, not validated fragments

A byte-pattern scan (not a fragment-boundary walk) finds `00 0A 01 03` followed
by 16 bytes, `00 00 00 02`, and 16 more bytes 164 times across the 79 bundles,
including inside non-actor records (2, 3, 6-fragment records) and after the actor
anchor in some actor records. Those extra GUIDs (for example the occurrences in
records 29, 30, 60, 79, 87-94 besides the row above, and in records with no actor)
are **candidate additional type-10 fragments only** with these limits:

- Fragment boundaries were not measured for these records, so a plain byte hit is
  not proof that it is a fragment header; only the 13 anchor rows above are
  validated by the shared actor-id anchor and the recorded 38-byte fragment span.
- The trailing 16 bytes of the extra occurrences are not established as actor ids;
  some end in zeros and no record-level identity was shown for them.
- No semantics are assigned to those GUIDs: they are not called creature or
  template slices here, and they were not resolved to slice names.

### Still unknown and next check

- **Unknown:** meaning of `01 03` and `00 00 00 02`; whether a creature uses the
  same type-10 GUID or a different slice GUID; how the GUID selects the slice and
  whether any branch treats creatures differently; which client-data table/id names
  the simplest creature and how it links to a slice GUID.
- **Next check:** measure fragment boundaries for records 29/94 (or use a live
  fragment reader) and resolve an extra GUID to a slice name; then trace
  `0x141718DE0` -> `0x14178EA40` with the type-10 codec. Until then a creature
  contract stays unproved and does not become a template meaning.

## Server consequence (update)

No new server value is proven yet. An observer's actor record can keep the measured
38-byte type-10 payload for a player; do not reuse an extra candidate GUID for a
creature until boundaries and slice mapping are proved. Next test: two clients with
one server-owned record using a candidate GUID (or a named creature slice) and a
hook on `0x141718DE0`/`0x14178EA40` to see which path is taken.
