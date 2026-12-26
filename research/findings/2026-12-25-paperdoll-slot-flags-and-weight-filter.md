---
id: finding-2026-12-25-paperdoll-slot-flags-and-weight-filter
date: 2026-12-25
title: The paperdoll slot asset sets Counts Toward Equip Load on armor and off-hand options only; no slot counts when unsheathed
status: current
replaced_by:
evidence: [static-data, decompile]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x146957d50, 0x1467f7da0, 0x146803d50, 0x14684eb80, 0x1468dea70, 0x1468f6390, 0x14661d600, 0x146834900, 0x145c5f680, 0x146841820, 0x146840e40]
cards: []
runs: []
source: static analysis of build 30fe6461 and SharedDataStrm-part7.pak::sharedassets/genericassets/paperdoll.paperdolldb
---

## Measured

- `PaperdollComponent+0x25b0` is the `List Of Slots` field of the `PaperdollSlotDatabase` object in `m_paperdollAsset`
  (`component+0x2580`, pointer at `+0x30`). `0x1468dea70` registers `List Of Slots` at offset 0x50 of
  `PaperdollSlotDatabase`; `0x1468f6390` registers the element `SlotData` fields:
  `Slot Type` (u32, offset 0x8), `Can Be Sheathed` (bool, 0xc), `Can Be Active` (bool, 0xd),
  `Counts Toward Equip Load` (bool, 0xe), `Counts Toward Equip Load When Unsheathed` (bool, 0xf).
- The data asset is `D:\Games\New World\assets\SharedDataStrm-part7.pak::sharedassets/genericassets/paperdoll.paperdolldb`
  (method 15, CRC32 `213de047`, SHA-256 `45d4b2ef9534d6134452d9f7e413b9958fe21d7264d30d966c5296759a7d7c10`,
  373 compressed / 389 packed bytes). Its AZCS zlib stream starts at offset 20, decompresses to 6626 bytes
  (same build's PAK). It holds 47 blocks of 140 bytes starting at offset 43; each block has a big-endian
  u32 `Slot Type` at +42 and the four bools at +68/+91/+114/+137, in the `SlotData` field order above.
  Slot ids 0..49 except 21, 22 and 23 (MOUTH, SADDLE, BRIDLE) are present.
- `Counts Toward Equip Load` (+0x0e) is 1 exactly on slots **0,1,2,3,4** (HEAD, CHEST, HANDS, LEGS, FEET) and
  **27,28,29** (OFF_HAND_OPTION_1..3). Every other present slot is 0.
- `Counts Toward Equip Load When Unsheathed` (+0x0f) is **0 on all 47 slots** (no slot has the flag).
- Context in the same asset: `Can Be Sheathed` is 1 on 9,24,25,26,27,28,29; `Can Be Active` is 1 on
  24,25,26,27,28,29 and 45..49. `0x146876180` reads flag +0xc to restore sheathe bits and +0xd to restore active
  bits; `0x146834900` sums weight only for entries with +0x0e.
- Weight sum `0x146957d50` loops the `List Of Slots` entries; for a slot with an item it applies the filter
  `item==0 || HasClass(itemDef,0x72)==0 || getterSub1B8(sub)!=0` (`sub_145c5f680` is the registered
  `HasClass` bit test; `0x146841820`->`0x146840e40` scans slots 24 and 25). It then adds the item weight if
  entry+0x0e is 1, else if entry+0x0f is 1 and `IsSheathed(slot)==0`. Since every entry has +0x0f=0, the
  unsheathed branch is never taken with this build's asset.

## Inferred

- Bit index 0x72 (114) is `eItemClass_Rapier` if the reflection enum registration order is the numeric order;
  the filter's purpose and the exact `vfunc +0x458` test in `0x146840e40` are not named. For armor and shield
  (not rapier) the filter passes, and for slots 24/25 the weight flags are 0 anyway, so it does not change the
  measured worn-load result.
- Unsheathed weapons therefore do not add weight in static data even though `IsSheathed` exists; the live
  game was not measured in this round and the previous unsheathed live run did not produce a weight result.

## Not checked

- Any writer of the flags at runtime: the 47 entries come from the read-only data asset; no live read of
  `Paperdoll+0x25b0` was made here.
- Re-decision of the load class in the middle of a dodge (the class byte is +0x2690 and the selector 0x1467f7da0
  is called from the weight update 0x146957d50; whether an equip change during a dodge changes the in-flight
  sequence was not tested).
- Live bonusEquipLoad !=0 and exact float boundary behavior of the client selector.
- The stock/private binary difference at address 0x14684eb80 noted in the previous run remains unverified.

## Server consequence

- The server's current filter (armor slots 0..4 plus shield slot 27) **matches** the asset's +0x0e set for the
  slots it models. The full +0x0e set is 0..4 and 27..29; if off-hand option 2/3 can hold a shield, include
  28/29 too. Slot 10 (OFF_HAND_SLOT) is not in the +0x0e set.
- Weapons in slots 24/25 never count, sheathed or unsheathed: +0x0e=0 and +0x0f=0 for those slots in the asset.
  The server comment saying the unsheathed weapon weight is inferred from +0x0f should be corrected; no
  unsheathed weight is added by the client data. The only remaining weight rule is per-item truncation and the
  `HasClass(0x72)` filter (no known effect on armor/shield; keep item records if a future model needs it).
- Class thresholds remain 26/46/100 percent of 500 + signed int16 bonus, with base<=0 giving Fast; no server
  change is required for the selector tested here. Smallest regression test: assert the +0x0e set from the
  asset (0..4,27..29) and that slots 24/25 contribute 0 both sheathed and unsheathed.
