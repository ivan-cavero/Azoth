---
id: finding-2026-12-25-bag-move-messages
date: 2026-12-25
title: Bag-move request bodies decoded from writer/reader pairs; stack split and in-bag drag not yet pinned
status: current
replaced_by:
evidence: [decompile, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0xf3c, 0x7ef, 0x33a, 0xe2a, 0x4e5, 0x6c5, 0x182c, 0xf37]
functions: [0x14658ad20, 0x14658ba80, 0x146681250, 0x14693c870, 0x1426d64f0, 0x1448b63a0, 0x1448b82d0, 0x143275a40, 0x146574af0, 0x14667cdf0, 0x1467e0400, 0x1426d6530, 0x1425a3070, 0x1425a30b0, 0x146681e70, 0x14694eb50, 0x142df4040, 0x142df40f0, 0x142df9c80, 0x142e230a0, 0x142e6acf0, 0x142df72e0, 0x142df73a0, 0x142e234d0, 0x142e6aec0, 0x142e6bae0, 0x142d94d20, 0x142d94df0, 0x141788630, 0x142d49390, 0x14692e210, 0x1465e8600, 0x14513dca0]
cards: []
runs: []
source: zword decompile of stock client 30fe6461 on 2026-12-25
---

## Method and common fields

Every body below starts with the **shared 16-byte head**: u64 big-endian `local_facet_id` + u64 big-endian `local_actor_id_word0` (writer 0x1414dbca0 through `vtable_14800c3c8::vfunc_12`, reader `vtable_14801b3d8::vfunc_13` = 0x14150e670). Message object vtables were found through the name accessors (string -> accessor function -> data_pointer slot in the message vtable at +0x08); writer is vtable slot +0x60, reader +0x68. Writers and readers agree field for field.

## Measured layouts

| wire | message | writer / reader | body after the 16-byte head | total |
| --- | --- | --- | --- | --- |
| `0xf3c` | `PaperdollComponentServerFacet_ServerSwapItems` | 0x14658ad20 / 0x14658ba80 (vtable 0x1485234b0) | u32BE slot (validated ≤ 0x33 by 0x142d94d20 via 0x1465e8600), u32BE slot (same), 16 raw bytes (object+0x50), 16 raw bytes (object+0x40), u8 (≤ 0x1e by 0x14692e210) | **57** |
| `0x7ef` | `ContainerComponentServerFacet_ServerDropItem` | 0x1426d64f0 / 0x1448b63a0 (vtable 0x148393158) | u32BE place, validated [-1, 501] by 0x142e6bae0 | **20** |
| `0x33a` | `ItemDropComponentServerFacet_DropPaperdollItem` | 0x143275a40 / 0x146574af0 (vtable 0x14851c760) | u32BE slot (≤ 0x33 by 0x142d94d20), u32BE quantity (≤ 10000 by 0x142d94df0) | **24** |
| `0xe2a` | `PaperdollComponentClientFacet_OnEquipItemFail` (server→client) | 0x1426d64f0 / 0x1426d6530 (vtable 0x14851a310) | u32BE (shared u32 codec, no validator; meaning unnamed) | **20** |
| `0x4e5` | `PaperdollComponentServerFacet_UnequipAllItems` | 0x1425a3070 / 0x1425a30b0 (vtable 0x14852dca8) | u8 bool, strict 0/1 (reader rejects >1 with error code 4) | **17** |
| `0x6c5` | `CraftingComponentServerFacet_InitiateSalvage` | 0x142df4040 / 0x142df40f0 + helper 0x142df9c80 (vtable 0x14814e888) | u32BE (≤ 4 by 0x141788630), u32BE ([-1, 65535] by 0x142d49390), 16 raw bytes, u32BE (no validator seen; builder writes 0), u32BE quantity (≤ 10000 by 0x142d94df0) | **48** |
| `0x182c` | `CraftingComponentServerFacet_SalvageItemsInInventory` | 0x142df72e0 / 0x142df73a0 (vtable 0x14814f778) | prefix-varint32 count (≤ 0x1f4 = 500), then count × u32BE place (each [-1, 501] by 0x142e6bae0) | **16 + varint + 4×count** |
| `0xf37` | `PaperdollComponentServerFacet_ServerEquipItem` (known) | 0x1465ad7e0 / 0x1465ae570 | u32BE place [-1,501], u32BE slot ≤51, u32BE quantity ≤10000, 16 raw bytes item instance, u8 bool | **45** |

Detail notes (measured):
- **0xf3c callers.** Builder 0x146681250 is called only from 0x14693c870 = `vtable_14853b750 +0xe0` (slot 28). It takes `(rcx=component, rdx=slot, r8=slot, r9=context ≤ 30)`, requires `rcx->field_338 != 0` and `rdx != r8`, resolves two item descriptors through the component's item interface at `v2[0x13]+0x360` with the same `r9` and `rdx`/`r8`, takes their 16-byte item ids via 0x145c495c0, and sends the message with `r9` as the byte. The UI action `PaperdollSwapItems` (string 0x1483e1bb8) binds through 0x14513dca0 to thunk 0x142d74fe8 -> vtable+0x3c8. Candidate meaning: swap between two paperdoll/context slots; the byte is the drag context (strings `eItemDragContext_*` exist: Inventory, Paperdoll, Quickslot, Container, TradeScreen, GearSetStorage) or a slot alias; not proven.
- **0x7ef.** Only one reference to its message vtable in .text: the unmarshal ctor 0x1448b82d0 (it initialises place to -1 and reads the message). A byte search for the 8-byte vtable address found no other reference; no client builder was found. Candidate: no client send path in this build (deprecated/unused), or hidden by the partial function/reference index.
- **0x33a.** Builder 0x14667cdf0 is called only from 0x1467e0400 = `vtable_148556df0 +0xe8` (slot 29), whose name accessor is `ItemDropComponentClientFacet` (item-drop server facet proxy). The caller takes `(rcx, slot rdx, quantity r8)`, returns immediately if quantity is 0, and passes both as pointers; wire order is slot then quantity.
- **0x4e5.** Builder 0x146681e70 is called only from 0x14694eb50, which sends `false` when `component+0x338 != 0`. Earlier decode (finding-2026-10-29-mount-paperdoll-entry-layouts) agrees: head + bool.
- **0x6c5.** Builder 0x142e230a0 fills from a stack struct (field1 = count ≤4 via 0x141788630, field2 from input via 0x142d49390, 16 bytes = item descriptor GUID via 0x145c495c0, field4 = 0, quantity = *r8 via 0x142d94df0). Called only from 0x142e6acf0 (an operation handler that takes rcx, rdx, r8=quantity, r9).
- **0x182c.** Builder 0x142e234d0 copies a u32 vector (≤ 500 elements; caller truncates at 0x1f4) into the message and writer 0x142df72e0 writes varint32 count (0x140877b10) then each u32 BE (0x140876e70); reader 0x14087b760 reads count, allocates, reads each u32 (0x14087a3c0) and validates [-1,501]. Caller 0x142e6aec0 is a vtable slot (vtable 0x1481510d8 + slot).
- **Validators.** 0x142d94d20 accepts ≤ 0x33 (51, paperdoll slot range); 0x142d94df0 accepts ≤ 0x2710 (10000, quantity); 0x142e6bae0 accepts (x+1) ≤ 0x1f6, i.e. [-1, 501] (backpack place); 0x141788630 accepts ≤ 4; 0x142d49390 accepts [-1, 65535]; 0x14692e210 accepts ≤ 0x1e (30).
- **UI action names** (strings, bound in 0x14513dca0): `InventoryDropItem` 0x1483e1720 (thunk 0x140571a14 -> vtable+0x300), `InventoryUseItem` 0x1483e1738, `InventoryMoveStack` 0x1483e1750 (thunk 0x140571a2c -> vtable+0x310), `PaperdollSwapItems` 0x1483e1bb8 (thunk 0x142d74fe8 -> vtable+0x3c8), `PaperdollDropItem` 0x1483e1bd0 (thunk 0x142774a14 -> vtable+0x3d0). No `SplitStack` action string exists in the client.

## Inferred / open (not proven)

- **Which message splits a stack** is not proven. No dedicated split message appears in ContainerComponentServerFacet / PaperdollComponentServerFacet / ItemDropComponentServerFacet / InventoriesComponentServerFacet in message-names.json, and no SplitStack action string exists. Candidates: `InventoryMoveStack` (vtable +0x310, sender not yet traced) or a parameter of `0xf3c` (byte ≤30) / `0x7ef` place; must be traced before the server implements it.
- **Which message an in-bag drag sends** is not proven; `InventoryMoveStack` is the natural candidate (name), its sender behind vtable+0x310 is not yet decoded. `PaperdollSwapItems` goes to `0xf3c`; `PaperdollDropItem` to `0x33a` (ItemDrop facet) or `0x7ef` (unverified).
- Meaning of `0xe2a` u32 (failure reason/slot?), of `0x4e5` bool, of `0x6c5` fields and `0x7ef` client usage remain unnamed.
- Not decoded here: `0x72e` DropInventoryItems, `0xf62` DropInventoryItemsByClass, `0xb65` Container ServerUseItem, `0x158b` ServerEquipAllItems.

## Server consequence

- Parse `0xf3c` (57 B), `0x33a` (24 B), `0x4e5` (17 B), `0x6c5` (48 B), `0x182c` (variable) and `0x7ef` (20 B) only after checking the exact length; a wrong length desynchronizes the stream. Reject out-of-range fields exactly like the validators above (slot ≤51, quantity ≤10000, place in [-1,501], 0x6c5 field1 ≤4 and field2 in [-1,65535], 0x182c count ≤500, 0xf3c byte ≤30).
- Treat `0xf37` as the only proven bag→chosen-slot equip request (place, slot, quantity, item instance GUID, bool) per finding-2026-12-24-backpack-and-equip-request and finding-2026-10-28-f37-equip-layout-and-trigger; `0x33a` as the proven worn-slot drop request (slot, quantity); `0x6c5` and `0x182c` as salvage requests (0x182c names bag places to salvage).
- Do not implement in-bag moves/splits until the vtable+0x310 sender and the exact split message are traced; the server currently cannot derive source/target from `0x7ef` alone.
- Smallest test for a new layout: one live client performing the UI gesture (drag bag→bag, split, drop worn item, drop bag stack, salvage) and check which wire id appears with the predicted length; until then keep the layouts partial.

## 2026-12-25 corrections and additions

### InventoryMoveStack label correction (measured from action binder 0x14513dca0)

The earlier label was off by one binding. In 0x14513dca0 the handler thunks are:
- InventoryDropItem -> 0x1405719e4 -> vtable +0x2e0
- InventoryUseItem -> 0x140571a14 -> vtable +0x300
- SalvageItem -> 0x140571a2c -> vtable +0x310
- **InventoryMoveStack -> 0x1405719fc -> vtable +0x2f0**
- InventoryGetRepairableItemSlotList -> 0x140571a38 -> vtable +0x318
The class owning these vtable slots (the handler object behind LocalPlayerUIRequestsBus bindings) was not identified yet; the action name InventoryMoveStack is the only move-stack action string.

### 0x72e ItemDropComponentServerFacet_DropInventoryItems

- Message vtable 0x14852e048 (writer 0x1465b2330, reader 0x1465b2c00); builder 0x14667ca00, called only from 0x1467de7f0 = vtable_148556df0 slot_26 (ItemDropServerFacet). Body: shared 16-byte head + prefix-varint32 count (<= 0x1f5 = 501) + count records of stride 0x40 written by 0x1465e84b0: u32BE at entry+0x10, 16 raw bytes at entry+0x20..0x2f, u32BE at entry+0x30, u32BE at entry+0x34; then a fixed 0x7d50-byte block written by 0x1466e7e50 (not decoded). Variable length; message object size 0x7d90. Reading mirrors through 0x1466a3340 / 0x1465e7cc0.

### 0x158b PaperdollComponentServerFacet_ServerEquipAllItems

- Message vtable 0x14852c998; same codec pair as 0x4e5: writer 0x1425a3070 / reader 0x1425a30b0. Body = shared 16-byte head + strict u8 bool = 17 bytes. Only one code reference to the vtable (unmarshal ctor 0x1465a3be0); no client builder found in .text.

### Live limit: backpack size 502 vs 500 (measured 2026-12-25)

- A spawn with 502 backpack items never finishes loading: the client drops after the registration. With 500 items it enters the world. Server consequence: keep the backpack at or below 500 stacks in the initial state until the client's limit is decoded; do not send 501 or more.
