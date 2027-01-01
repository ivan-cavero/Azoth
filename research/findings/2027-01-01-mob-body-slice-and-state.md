---
id: finding-2027-01-01-mob-body-slice-and-state
date: 2027-01-01
title: A real mob needs both its body slice GUID and its own state record; the turkey slice with the player state crashes the client
status: current
replaced_by:
evidence: [static-data, live, inference]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x8, 0xa4]
functions: []
cards: [flow.presence, codec.alc-replicated-state]
runs: [run-20270101-turkey-test, run-20270101-turkey-test2, run-20270101-turkey-test3]
source: Engine.pak assetcatalog.catalog (1,577,115 entries) and live one-client tests on 2027-01-01
---

## Question

What does it take to replace the placeholder remote-player body of the test creature with a real
creature body from the game's files?

## Answer

Two things are needed: the body slice GUID and a state record whose components fit that slice.
The slice GUID is now readable from the game's asset catalog; the player's state record does not
fit a creature slice.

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
- A 1.577M-entry location `%TEMP%\assetcatalog-full.catalog` was extracted with
  `everfall-pak pak-read read Engine.pak assetcatalog.catalog`.

### Live test: turkey slice with the remote-player state

Temporary server-only changes set the test creature's `GdeMetadata` GUID to the turkey GUID and
filtered the record-90 template (code later reverted to keep the placeholder):

| Server state record | Result |
| --- | --- |
| full record 90 (16 fragments, player components) | client A crashed on entering the world (`NewWorld.exe` 1.460.6033.60291, 0xc0000005, offset `0x030715da`); first attempt (`run-20270101-turkey-test`) and retry (`run-20270101-turkey-test2`) at different hashes |
| only GDE metadata (key 0/type 10) + ALC (key 16/type 11) | client A still crashed (same fault) |
| only GDE metadata (key 0/type 10) | client A entered the world and stayed; Game.log had no Slice warning or error; no turkey visible in the spawn screenshot (probably unpositioned, at slice default place) |

The GDE metadata creates the turkey slice (or at least does not stop the client); the player ALC
state record, with its player group-0 mask, crashes a slice whose components are not the player's.
The `Character`/`NpcAnimationManager` turkey slice needs the creature's own replicated component
record and its position source, not the remoteplayer ALC.

## Server consequence

The placeholder test creature stays on record 90 until a creature state record is known. Next:
find/measure the replicated component set a real creature slice uses (likely from an official
NPC/creature state bundle or a live slice hook), then send `GdeMetadata` (slice GUID) plus those
components; do not simply swap the GUID in record 90.

## Not tested

- Another creature slice (rabbit, dryad, wolf, alligator).
- GDE-only placement or client memory for the created turkey entity.
- How the catalog sub id relates to the 4 bytes `00 00 00 02` in type 10; all captured actor
  records carry `:2` and remoteplayer's catalog sub is 0x64, so the exact lookup key is still
  open.
