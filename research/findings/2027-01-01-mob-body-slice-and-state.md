---
id: finding-2027-01-01-mob-body-slice-and-state
date: 2027-01-01
title: A real mob needs its body slice GUID and state with that slice's component keys; the turkey slice is live
status: current
replaced_by:
evidence: [static-data, live, decompile, inference]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c, 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x8, 0xa4]
functions: [0x14167beb0, 0x14683c670, 0x145bb3900, 0x145c21b20]
cards: [flow.presence, codec.alc-replicated-state]
runs: [run-20270101-turkey-test, run-20270101-turkey-test2, run-20270101-turkey-test3, run-20270101-turkey-test4, run-20270101-turkey-test5, run-20270101-turkey-test6, run-20270101-turkey-test7, run-20270101-turkey-test8, run-20270101-turkey-test9]
source: Engine.pak assetcatalog.catalog, SharedDataStrm-part8.pak turkey/remoteplayer slices and live tests on 2027-01-01
---

## Question

What does it take to replace the placeholder remote-player body of the test creature with a real
creature body from the game's files?

## Answer

Two things are needed: the body slice GUID in `GdeMetadataReplicatedState`, and a state record
whose fragment keys match that slice's components. The slice GUID comes from the asset catalog;
the component keys are per slice, not global. With the turkey slice and the ALC state moved from
the remote-player key 16 to the turkey ActionList key 2, the test creature is a visible, moving
and reset-able turkey.

### Slice GUID and asset catalog

- `Engine.pak::assetcatalog.catalog` is a `RASC` version 1 catalog with 1,577,115
  `AssetIdToInfo` entries: 16-byte GUID, sub id, type GUID, size and path. Parsed locally from
  the installed client (no dependency).
- The 16-byte slice field in `GdeMetadataReplicatedState` (payload offsets 2..18) is the
  catalog GUID. `A660EEEB-EBC7-5CB7-BE6B-AB11EB831731` is the catalog GUID of
  `slices/remoteplayer.dynamicslice` (sub `:64`), `slices/player.dynamicslice` (sub `:2`)
  and `slices/player.slice.meta` (sub `:6`). `slices/remoteplayerbot.dynamicslice` is a
  different GUID `6F4E50B3-4F9F-5960-8BEA-5D68B18ED69C` with sub `:64`.
- Many `coatgen/...` slices share one package GUID with many sub assets: e.g.
  `coatgen/b193990c/9403_wolf_1570195664.dynamicslice` belongs to
  `8FD689FC-BC9D-5F48-9F0F-9B0D3325ECD9` with 192 dynamicslices and sub `0x190e8e1f`.
- Unique-GUID creature slices have sub `:2`, e.g.:
  `slices/characters/turkey.dynamicslice` `AC1BA460-B4D7-53A3-AD65-2CA0CDE85624` (65,671 B);
  `slices/characters/rabbit_strange.dynamicslice` `EE4F1A80-2195-576B-B451-55ECBA6655AC`;
  `slices/characters/dryad_siren.dynamicslice` `5B9503C0-B24E-56CE-8D2C-8EE4DD33A82B`;
  `slices/characters/alligator_young_cursed.dynamicslice`
  `17398AE0-A04C-5699-9137-BAE9986BDAD2`.
- Extracted `turkey.dynamicslice` from `SharedDataStrm-part8.pak` is 65,671 B; its client
  facet GUIDs show DamageReceiver, ActionList, GatherableController, StatusEffects, Vitals,
  Ability, Magic, Mana, Marker, seven DelayedEvent components and Interact; it has no
  PositionInTheWorld facet (the crafting station slice `craftingstation_t5_alchemy_complete_lg_alt`
  does have one at offset 0x6ad).

### Component keys are per slice

The state bundle's fragment key selects the entity's component table entry. On the client the
GDE state apply loop (`0x141718de0` -> `0x14167beb0`) looks up `table[key]`; the entry's
client facet has a vtable method at `+0xb0` that receives the fragment's state object.

- Live table dump of the client's remote-player entity (84 slots): key 1 PointsAccumulator,
  key 9 Player, key 14 DamageReceiver, key 16 ActionList (ALC), etc.; these match the
  record-90 fragment keys.
- Live table dump of the turkey entity (18 slots, keys 1..17): key 1 DamageReceiver,
  key 2 ActionList, key 3 GatherableController, key 4 StatusEffects, key 5 Vitals,
  key 6 Ability, key 7 Magic, key 8 Mana, key 9 Marker, keys 10..16 DelayedEvent,
  key 17 Interact. The root has no PositionInTheWorld component.
- Therefore sending type 13 `PositionInTheWorldReplicatedState` on key 1 to the turkey
  delivered it to DamageReceiverComponentClientFacet, whose method read offset +0x808 of the
  state as a vtable and crashed at `0x14683c714` (NewWorld.exe 0xc0000005) after the slice
  loaded. Sending record-90 ALC on key 16 delivered it to a DelayedEvent facet and crashed at
  `0x1430715da` (the earlier full-record-90 crash).
- Sending GdeMetadata (key 0, type 10) plus ALC (type 11) remapped to key 2 works: the turkey
  renders, moves along the server route with the ALC position, and resets; both clients see it.

### PositionInTheWorldReplicatedState (type 13)

Measured from the record-70 world-object fixture and the client constructor `0x145bb3900`
(also documented by Project Azoth `/t/13`): body is group mask `01`, field mask `03`
(position + rotation; scale is bit 2), then x and y as f32 BE metres, height as u16 BE
`z = value / 65535 * 2100 - 100`, then a rotation flag byte (bits 0..2: x/y/z exactly 0,
bits 3..5: exactly 1, bit 6: w negative; remaining parts follow as u16 BE
`part = n * 2 / 65535 - 1` in x,y,z order; w is derived). The 15-byte record-70 sample
`01 03 46 12 7e 2a 45 25 fc 22 16 43 03 72 9e` decodes to (9357.54, 2655.76, 82.60) with a
rotation about z. The state class has members `position` (+0x7c0), `rotation` (+0x810),
`scale` (+0x860) and `defaultPosition`; it is not present on the turkey slice.

### Live test history (test creature)

| Server state record | Result |
| --- | --- |
| GDE GUID turkey + full record 90 (16 fragments, player keys) | crash near world entry, `0x030715da` (test, test2) |
| GDE + ALC only (record-90 key 16) | same crash `0x030715da` (test2) |
| GDE only / type 13 key 1, render still rejected missing ALC | A entered and stayed; no record was sent, no turkey (test3-5) |
| GDE + type 13 key 1 with custom render | crash `0x0683c714` in DamageReceiver facet (test6) |
| GDE + all record-90 except ALC + type 13 key 1 | same crash `0x0683c714` (test7, test8) |
| GDE + ALC remapped key 16 -> 2 | visible turkey, moves, resets; A and B probes see it (test9) |

The successful live run (`run-20270101-turkey-test9`, server
`c2ff65ea189dfaeac27e5c4531bf0c43576b036500ee72b92bc450dc030ff76e`, client
`97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`) used the test creature
`slice_guid = AC1BA460-B4D7-53A3-AD65-2CA0CDE85624`, kept GdeMetadata + ALC, and sent ALC on
component key 2. Client A showed the turkey body at the server position; `efm creature reset`
put it back at 9343.6,2789.3; client B's timeline probe saw the same actor at its live position.

## Server consequence

- The test creature in the spawn zone uses the real turkey body slice GUID; the placeholder
  remote-player path stays unchanged when `slice_guid` is `None`.
- A custom slice record must keep GdeMetadata and the ALC state, remapped to the slice's
  ActionList component key (turkey: 2). Any future creature slice needs its own component key
  for ActionList (read from its `slice` or a live key dump); do not reuse record-90 keys.
- No PositionInTheWorld state is sent for the turkey; its position and pose travel in ALC.
- `RemotePlayer.slice_guid` is the slice selector; the per-slice key remap is in
  `RemoteActorTemplate::render`.

## Not tested

- Another creature slice (rabbit, dryad, wolf, alligator), and whether each has ActionList at a
  different key.
- A turkey-specific action/animation set; the visible body reuses the captured ALC layout and
  server pose fields.
- Damage, death, respawn and behaviour; those stay in [mobs](../../pending/mobs.md).
