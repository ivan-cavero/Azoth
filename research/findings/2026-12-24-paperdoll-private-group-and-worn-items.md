---
id: finding-2026-12-24-paperdoll-private-group-and-worn-items
date: 2026-12-24
title: Paperdoll private group 1 and the worn item record, parsed to the exact byte
status: current
replaced_by:
evidence: [decompile, capture]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x8]
functions: [0x14670e8e0, 0x1417b5080, 0x1417b5330, 0x142d98f60, 0x14278bec0, 0x142d99270, 0x1440ea080, 0x1440dcc70, 0x1440ea3c0, 0x142ce6a70, 0x145ce9d70, 0x14087af30, 0x146168b00, 0x142f9cc30, 0x142f9d520, 0x142f6c2d0, 0x142a43db0, 0x142a3ec60, 0x14087a360, 0x1417b4c20, 0x141728450, 0x146952800, 0x146856300, 0x146951510, 0x146855850, 0x146952fd0, 0x146950a80, 0x1468550f0, 0x146951fc0, 0x145cea1a0, 0x1469530a0, 0x1466a3190]
cards: [codec.remote-player-paperdoll, codec.paperdoll-private-group]
runs: []
source: decompile of stock client 30fe6461 and the captured spawn baseline, 2026-12-24
---

## Scope and capture

The owner's state for the captured local player is fragment key 62 / type 3183 (`PaperdollComponentReplicatedState`) in `research/fixtures/wire/wire-bodies.json` wire 8 (`corpus:0x2a_T0x8_R.bin`). The fragment header is at body offset 31318 (`3e af 31`); the payload starts at body offset 31321 and is 2047 bytes long. Its group mask is `0x06` (groups 1 and 2). The public group starts at payload offset 1891 (`1f 00 02 00 3f ...`, 156 bytes, card `codec.remote-player-paperdoll`); payload bytes 0..1890 are the private group 1 plus the group mask.

Parsing rule (measured): the group reader `0x1417b5080` reads a group mask byte, then for each present group `0x1417b5330` reads one 7-bit member mask byte (bit 7 = another mask byte comes **after** the members of this chunk). Group 1 is parsed first, then group 2. The payload begins `06 ff` — group mask 0x06; group 1's first member mask `ff` selects members 0..6; its second mask byte is at offset 1657 and is `0f`, selecting members 7..10; member 11 is absent. Parsing those members consumes payload [2,1891) exactly: 0 bytes left before group 2 at 1891.

## Private group 1 members (ctor 0x14670e8e0, measured)

All offsets are payload offsets from the start of the fragment payload (segment start at body 31321). Member object addresses/readers/writers are from the state ctor 0x14670e8e0 and the member vtables.

| order | member | state object | vtable | reader / writer | payload range | captured value |
| --- | --- | --- | --- | --- | --- | --- |
| mask | group 1 mask 1 | — | — | 0x14087a330 | [1,2) | `ff` (members 0..6) |
| 0 | `visibleDurability` | +0xef8 | 0x148145be8 | 0x142d98f60 / 0x14278bec0 (zero branch 0x142d99270) | [2,38) | compact map delta 6, count 8, u32BE `[750,3000,750,750,3000,750,750,3000]` |
| 1 | `visibleFullItemData` | +0xcc0 | 0x148309078 | 0x1440ea080 / 0x1440dcc70 (zero branch 0x1440ea3c0 → 0x142ce6a70) | [38,464) | compact map delta 6, count 8 full-item records |
| 2 | `nonVisibleFullItemData` | +0x1368 | 0x148309078 | same | [464,1486) | compact map delta 6, count 20 full-item records |
| 3 | `nonVisiblePaperdollSlots` | +0x1130 | 0x1485536b0 | 0x142f9cc30 / 0x142f89050 | [1486,1570) | compact map delta 6, count 20, u32BE `[36,7,38,34,13,31,40,6,33,42,35,15,37,30,39,5,14,41,32,43]` |
| 4 | `nonVisibleDurability` | +0x15a0 | 0x148145be8 | 0x142d98f60 / 0x14278bec0 | [1570,1654) | compact map delta 6, count 20, u32BE `[1500,750,0,1500,0,0,400,750,1500,400,1500,0,2400,0,400,750,0,400,0,400]` |
| 5 | `bonusEquipLoad` | +0x17d8 | 0x1481e3dc8 | 0x142a43db0 / 0x142a3ec60 (0x14087a360) | [1654,1656) | u16BE `0000` = 0 |
| 6 | `isLocalPlayer` | +0x17f8 | 0x148040208 | 0x1417b4c20 / 0x141728450 | [1656,1657) | `01` (strict bool) |
| mask | group 1 mask 2 | — | — | 0x14087a330 | [1657,1658) | `0f` (members 7..10) |
| 7 | `isLoadoutPanelOpen` | +0x1818 | 0x148040208 | 0x1417b4c20 / 0x141728450 | [1658,1659) | `00` (strict bool) |
| 8 | `mainHandOption1LoadedAmmoData` | +0x1838 | 0x1485537f0 | 0x146952800 / 0x146856300 | [1659,1668) | 1 raw byte `00` + u64BE `18abda37cae0540c` |
| 9 | `mainHandOption2LoadedAmmoData` | +0x18a0 | 0x1485537f0 | 0x146952800 / 0x146856300 | [1668,1677) | 1 raw byte `00` + u64BE `18abda37cae057f4` |
| 10 | `loadouts` | +0x1908 | 0x148553860 | 0x146951510 / 0x146855850 (zero branch 0x146952fd0 → 0x1466a20d0) | [1677,1891) | compact map delta 6, count 3; three records starting with length-prefixed strings `@lo_name 0`, `@lo_name 1`, `@lo_name 2` |
| 11 | `hideSkins` | +0x1b60 | 0x148553900 | 0x146950a80 / 0x1468550f0 | absent | mask bit 0 |

Measured notes on the encodings:
- The compact map zero branch shared by the slot/durability maps (`0x142f9d520`/`0x142d99270`/`0x1440ea3c0`/`0x142f6c2d0`/`0x142ce6a70`) is: prefix-varint32 map count 0; strict presence byte; if 1 a prefix-varint64 delta; then prefix-varint32 element count and that many elements. The dense branch is count + a mask byte per chunk of 8 + entries of key prefix-varint64 / optional delta / optional value; not used by this capture.
- `visibleDurability` and `nonVisibleDurability` use big-endian u32 elements (0x14087a3c0 = 4 raw bytes + ntohl). Their values match the first varint and x%8001 of every corresponding full-item record in this capture.
- `visiblePaperdollSlots`/`nonVisiblePaperdollSlots` use the same compact map with big-endian u32 slot ids.
- `bonusEquipLoad` reader 0x142a43db0 reads 2 raw bytes through 0x14087a360 (0x146168a80, ntohs) into a u16 field; measured 0.
- `isLocalPlayer` and `isLoadoutPanelOpen` are the same strict byte-bool reader 0x1417b4c20 (0 or 1 only). `isLocalPlayer` is 1 in the owner's state; `isLoadoutPanelOpen` is 0.
- `mainHandOption1/2LoadedAmmoData` reader 0x146952800 reads 1 raw byte (sub_14087a330) then a u64BE (0x14087af30 = 8 bytes + ntohl64); both are present with the same 9-byte layout but different values.
- `loadouts` uses the same compact map zero branch with count 3; the three strings are visible in the bytes at payload 1681..1691, 1863..1873, 1877..1887. The inner record reader 0x1466a20d0 is not decoded yet.

## Full-item record (wire reader 0x145ce9d70, measured layout)

The same record reader is used for `visibleFullItemData` and `nonVisibleFullItemData` (the map value reader at 0x1440ea3c0 → 0x142ce6a70 → 0x145ce9d70). Wire order and exact widths:
1. **u64 big-endian** `x` (8 raw bytes; reader 0x14087af30 calls 0x146168b00, the 64-bit ntohl).
2. **eight prefix-varint32** values in order:
   - v0 → struct+0x34: durability (measured: equals the matching slot's u32 in `visibleDurability`/`nonVisibleDurability` and equals x % 8001 for all 28 captured items).
   - v1 → struct+0x3c: values 176721..914855 in this capture; candidate item id / name hash, not proven.
   - v2 → struct+0x20 (u16), v3 → +0x28 (u16), v4 → +0x2a, v5 → +0x2c, v6 → +0x2e, v7 → +0x30: six small values/zeros; candidate perk/gem ids, not proven.
3. **4 raw bytes** → struct+0x50..0x53 (all zero here).
4. **16 raw bytes** → struct+0x10..0x1f: GUID; the 28 GUIDs are distinct (e.g. slot 0 head `b46c015026634990b3f254d78b9802f9`). The backpack stack in finding 2026-12-24-encumbered-players-cannot-jump has a 16-byte GUID in the same role (item instance id candidate).
5. **1 raw byte** → struct+0x40: 1 for 25 of 28 items, 0 for three non-visible items (payload items at nonVisible indices 2, 11, 16). Candidate bound/durability-enabled flag; not proven.
6. **extra block when the feature flag g_149f3143c is nonzero (it is in this build):** u32 big-endian → struct+0x58 and 4 raw bytes → struct+0x68..0x6b. All zero in this capture.

Packed u64 `x` (measured arithmetic from 0x145ce9d70): let `v3 = x / 8001` and `q = v3 >> 20`; then
- `x % 8001` → struct+0x38 (0..8000): **max durability** (equals v0 and the slot durability in every captured item; 0..3000 observed).
- `v3 & 0xfffff` → struct+0x24 (0..1048575): equals the first varint of the matching `visibleItemVisualData` record for all 8 visible items (17893, 25720, 17655, 12465, 16291, 25729, 18109, 25325). Candidate appearance/visual id; not proven.
- `q % 502` → struct+0xc as i32, with remainder 501 written as -1: -1 for all 28 items here.
- `v5 = q / 502`: byte struct+8 = `v5 & 0x3f` = 17 for all 28 items; u64 struct+0 = `v5 >> 6`: 1 for all 8 visible items and 17 of 20 non-visible, 481 / 17 / 80 for three non-visible items (slots 13 cartridge ammo, 15 quick slot 2, 14 quick slot 1). Candidate stack/quantity field; not proven.

The 8 visible records (in `visiblePaperdollSlots` order 0,27,2,4,24,1,3,25) are at payload [42,464): item x, v0 durability, v1, six small varints, GUID; first record at [42,95). The 20 non-visible records are at payload [468,1486). The full-item record is **not** the same wire type as the backpack stack: the backpack stack is u32BE quantity + u32BE item-name hash + nine prefix varints (durability, serial, seven perks) + 16-byte GUID + 12 zero bytes (server/crates/everfall-world/src/backpack.rs; finding 2026-12-24-encumbered-players-cannot-jump). Only concepts overlap (durability and 16-byte GUID); the layouts differ.

## Visible item visual record (public member 4, reader 0x145cea1a0, measured layout)

Lives in `visibleItemVisualData` (public group member 4, reader 0x146951fc0; zero branch 0x1469530a0 → 0x1466a3190). Each record:
- prefix-varint32 id (matches the full-item record's `v3 & 0xfffff` for all 8 visible items; candidate appearance id)
- 1 flags byte (bit 0: optional prefix-varint32 u16 follows; bit 1: 4 raw bytes follow; bit 2: 4 raw bytes follow when feature flag set)
- conditional fields as the bits say
- when feature flag g_149f3143c is nonzero: u32BE and 4 raw bytes (all zero for our spawn)
Own spawn: flags 0 for all 8, values `[17893,25720,17655,12465,16291,25729,18109,25325]`, delta 6, count 8. The compact map's "delta" is the delta base stored by the map's zero branch; its use in the dense/sparse encoding is not yet proven.

## What is still open

- Field names for item record v1 (candidate item id, not a 32-bit hash yet), the six small varints, the packed-byte-17, the -1 field, the packed high value (1/481/17/80) and the 1-byte flag; step 2 will test them against the equipment data when available.
- Loadouts inner layout (0x1466a20d0) not decoded.
- Equip load/gear score sources and reply behavior after 0xf37/f38/0x4e5 not yet measured.

## Server consequence (so far)

- The client's owner state needs private group 1 (group mask 0x06, private mask selecting the members above) AND public group 2 (card codec.remote-player-paperdoll); for a remote player only group 2 is sent.
- The three compact maps are slot-indexed by parallel arrays: `visiblePaperdollSlots` lists the visible slot ids in order and `visibleFullItemData` carries the same number of full-item records in the same order. Every member's wire bytes must be re-encoded consistently; changing a worn item changes at least `visiblePaperdollSlots`, `visibleFullItemData`, `visibleDurability` and the visual members of group 2 (step 3 will give the exact recipe).
- `itemSlotsAttachmentStatus` in group 2 (bit 24 first weapon, bit 25 second) drives the hand mesh; the earlier slot-25 fault was corrected in finding-2026-12-24-paperdoll-public-members and is not reopened.


## Step 2: naming the full-item fields (measured values, candidates marked)

Parsed values of the 8 visible records (visiblePaperdollSlots order 0,27,2,4,24,1,3,25):
- row: slot -> x, x%8001 (max dur), v0 dur, (x/8001)&0xfffff (numeric id), v1, v2..v7, flag byte, GUID
- 0: x=0x13a1691387d13, max=750, dur=750, id=17893, v1=391314, v2..7=[673,1363,379,1488,1748,0], flag=1, guid=b46c015026634990b3f254d78b9802f9
- 27: max=3000, dur=3000, id=25720, v1=385780, v2..7=[673,1210,1419,1654,1485,0], flag=1, guid=c2a9c3870ad14d08bbb0a944116880e8
- 2: max=750, dur=750, id=17655, v1=385839, v2..7=[673,379,1419,1488,0,0], flag=1, guid=508c4b85f09c4fe090fd7f667968e3fb
- 4: max=750, dur=750, id=12465, v1=391334, v2..7=[690,379,1419,1370,1488,1634], flag=1, guid=3e549e833da94122941d28d59dd1dfbe
- 24: max=3000, dur=3000, id=16291, v1=395504, v2..7=[673,1757,1203,0,0,0], flag=1, guid=59b85a6932ba4c31863dbe8f1ca6989d
- 1: max=750, dur=750, id=25729, v1=385858, v2..7=[664,379,1799,1488,1634,0], flag=1, guid=4acc1b78a320454cb8a95228b4771a07
- 3: max=750, dur=750, id=18109, v1=391311, v2..7=[666,379,1799,1791,1488,0], flag=1, guid=eee3d54249264388bcd674da70f0b2c5
- 25: max=3000, dur=3000, id=25325, v1=914855, v2..7=[666,1208,379,1203,1309,0], flag=1, guid=feb87843000c4af69f889e5ff5a84f07

The 20 non-visible records (nonVisiblePaperdollSlots order [36,7,38,34,13,31,40,6,33,42,35,15,37,30,39,5,14,41,32,43]) have numeric ids [5219,16526,140,5209,5361,5578,5246,5533,5213,5250,5203,4901,5224,5577,5238,16527,4885,5254,1475,5242], x%8001 [1500,750,0,1500,0,0,400,750,1500,400,1500,0,2400,0,400,750,0,400,0,400], v1 [222162,391292,176721,222158,249514,222156,296229,370200,222160,296230,222161,395180,222159,222155,296227,370494,395179,296231,222157,296228]. Flag byte 0 for indices 2, 11, 16 (slots 38, 15, 14), 1 elsewhere.

Measured field facts:
- `x % 8001` is max durability, confirmed on all 28 items against v0 and the slot durability arrays. The same value is stored twice in the wire record: as `x % 8001` and as the first prefix varint v0 (current durability in this capture; both equal because captured items are full). The JSONL lookup will tell whether a damaged item differs.
- `(x/8001) & 0xfffff` equals the visible-item-visual first varint for all 8 visible slots: a 20-bit numeric identifier shared by visible item visual data and the full-item record. Candidate item definition numeric id (the values the task asks to look up in equipment.jsonl); not yet checked against that file (it did not exist at the time of writing).
- `q = (x/8001)>>20`, `q % 502` is -1 for all 28 items (remainder 501 is written back as -1); `v5 = q/502`, byte `v5 & 0x3f` is 17 for all 28, and the u64 at struct+0 is `v5>>6` = 1 for all 8 visible records and 17 of 20 non-visible, 481/17/80 for the three non-visible items at slots 13 (cartridge ammo), 15 (quick slot 2), 14 (quick slot 1). The 1/481/17/80 pattern is consistent with a stack/quantity field and byte 17 with a common type/category, but neither is proven; equipment.jsonl (raw columns tier/rarity/gear-score range/max durability) is the pending confirmation for byte 17, the -1 field and the high value.
- v1 is a prefix-varint32 in 176721..914855 in this capture (all < 2^21, not a 32-bit hash range). Candidate item instance counter/serial or a small name hash; the backpack stack's name hash is a full big-endian u32 (finding-2026-12-24-encumbered-players-cannot-jump) and is not the same encoding. Test with equipment.jsonl names and the backpack stacks before naming it. Case/hash algorithm not tested.
- v2..v7 are six small prefix-varint32 values, zeros for empty slots; candidate perk/gem ids (perks in the backpack stack are also prefix varints); no proof.
- flag byte is 1 for items with durability values and 0 for the three non-visible items with no durability; candidate has-durability flag. The 4 raw bytes and the extra u32BE+4 bytes are all zero in this capture.
- GUID: 16 raw bytes, unique per record. Candidate item instance id; the backpack stack also carries a 16-byte GUID per stack and the paperdoll bus has GetSlotIdByItemInstanceId.

## Step 3: minimum edit to change ONE worn item (recipe)

For a visible slot that stays occupied with another item (e.g. slot 24):
1. In the owner state (private group 1 + public group 2; group mask 0x06):
   - private member 0 `visibleDurability`: replace the u32BE at index i (i = position of the slot in `visiblePaperdollSlots`, not the slot id).
   - private member 1 `visibleFullItemData`: replace the full-item record at the same index i. Its v0 durability must equal the visibleDurability value; the packed x max durability must match the item; the 16-byte GUID is the item's instance GUID; v1/v2..v7/flag/extra must be the new item's values.
   - public member 3 `visiblePaperdollSlots`: unaffected if the slot stays in the same visible list (same count 8, same order).
   - public member 4 `visibleItemVisualData`: replace the visual record at index i; its first prefix-varint32 must equal the new full-item record's 20-bit numeric id `(x/8001)&0xfffff`. Flags/optional fields depend on the item; our capture uses flags 0 and 8 trailing zero bytes.
   - public members 0..2 (sheathe/active/attachment maps): unchanged unless the hand state changes.
2. For other players (remote record 90, public group 2 only): apply only the same public changes (members 3 and 4); private group 1 is not sent. If the new item is in a slot that was not visible before, append the slot id to `visiblePaperdollSlots` and append records in the same order to `visibleFullItemData`, `visibleDurability` and `visibleItemVisualData`; all four arrays must keep the same order and count. If a slot is unequipped, remove it from all four (and move/remove its non-visible record if applicable: `nonVisiblePaperdollSlots`, `nonVisibleFullItemData`, `nonVisibleDurability`).
3. Compact map encoding for each changed map: prefix-varint32 map count 0, presence byte 1, prefix-varint64 delta, prefix-varint32 element count N, N elements (BE u32 for slot/durability lists; full-item record; visual record). Count N must equal the number of elements actually written; the captured owner maps use delta 6 (remote public visible slots delta 7, visual delta 16). The delta is the map's stored field (writer 0x146168410 encodes the presence+varint; compact writer 0x142f89050 writes delta, count and u32 values); no consumer that changes decoding was found, so preserve delta 6 for same-count owner edits; if the count changes, keep the same delta value and update only the count and elements. (Inferred; the exact meaning of delta remains unknown.)
4. GUID: keep the same 16-byte GUID when only durability changes; assign a new unique 16-byte GUID when a new item instance is created; the same GUID must be used for that instance in the backpack/inventory stacks and paperdoll record because the client resolves slot ids by item instance id (GetSlotIdByItemInstanceId) and tracks instances by GUID (inferred from the shared 16-byte GUID in both records and the bus method name).

## Step 4: equip load/weight and gear score

- `bonusEquipLoad` is carried in this state (private member 5, u16BE, measured 0). On apply, 0x146772d80 reads the int16 at state+0x17e8 and writes it to the client component at +0x2688 (measured code path).
- Weight: finding 2026-12-24-encumbered-players-cannot-jump measured that the client sums stack weights itself from the ContainerComponentReplicatedState stacks (fragment key 61, type 1755), not from a total sent in a fragment. The paperdoll full-item records carry the equipped items (numeric ids/perks) so their definition weights can be looked up; no numeric weight field is present in the captured paperdoll bytes. `bonusEquipLoad` is the only load value in Paperdoll state.
- Gear score: no explicit numeric gear-score field is proven in the captured Paperdoll state; the client has item-definition accessors (GetGearScore, GetRarityLevel, HasDurability, GetMaxDurability, GetWeight in the item binding registry 0x144f418b0) and computes item/character values from item data (inferred). The visible full-item record gives the item numeric id (20-bit), item id (v1), perk ids, rarity/tier candidates; exact source needs the equipment JSONL lookup and a live HUD check. `PaperdollComponentClientFacet_DebugSyncAverageArmorGS` exists but is a debug message, not the HUD source.

## Step 5: what the client expects after 0xf37 / 0xf38 / 0x4e5

- 0xf37 (ServerEquipItem), 0xf38 (ServerUnequipItem) and 0x4e5 (UnequipAllItems) are client→server requests (C2S), decoded earlier (0xf37 45 bytes; 0xf38 29 bytes; 0x4e5 17 bytes with one bool at +0x20 plus shared head).
- The client-side Paperdoll messages in the registry are only: 0xe2a OnEquipItemFail, 0x1579 SendLoadoutStatusNotification, 0xe6a DebugSyncAverageArmorGS, 0xf40 PlayItemSoundFromRoot, 0x14cb HandleThrowableWarningExpire. No positive equip/unequip success reply message exists in the client facet.
- Therefore the change appears from the **replicated state**: the owner needs its updated private group 1 and public group 2 (and the backpack/container state if the item moved there); other players need the updated public group 2. A failure can be signalled with 0xe2a OnEquipItemFail (layout not yet decoded). This is measured from the message registry and the state-driven apply path 0x146772d80; a live confirmation is pending.

## Step 6: loadouts inner layout

`loadouts` payload [1677,1891): compact map count 0, presence 1, delta 6, count 3; records at 1681..1891 start with prefix-varint length + strings `@lo_name 0`, `@lo_name 1`, `@lo_name 2`; value reader 0x1466a20d0 not decoded. Left unnamed.


## Note after writing (equipment.jsonl check)

`.azoth/items/equipment.jsonl` exists at 34311 rows (summary.json from the same extraction), but every row's `numeric_ids` object is empty (`{}`), so the numeric-id lookup of 17893, 25720, 17655, 12465, 16291, 25729, 18109, 25325 and the 20 non-visible ids is blocked. A quick hash probe over all 34311 `id` strings (CRC32, FNV-1a 32, djb2 and sdbm, raw/lower/upper, low 20 bits / mod 2^20 / high 20 bits) matched none of the 28 numeric ids or v1 values. Field names for v1, byte 17, the -1 field and the high value therefore stay candidates; pending-paperdoll-worn-items-encoding records the retry once numeric_ids are populated.


## LIVE tooltip measurement (client A, build 1.460.6033.6024067, 2026-12-24)

The inventory tooltips of the private client resolve the 20-bit item number and the full-item fields:
- The 20-bit number in `visibleFullItemData` (packed `x`: `(x/8001)&0xfffff`) and in `visibleItemVisualData` is the **item definition number**: the 1-based row number over all master item tables concatenated in file-name order. Measured offsets: `master_loot` 14653 (six items), `master_named` 21750 (three), `master_faction` 10532 (one), `master_crafting` 2941 (EarringJasperT4 = numeric 5533). Tables before crafting sum to 2940 rows (ai 349, ai_isleofnight 14, artifacts 73, battleroyale 207, common 2247, conquerorsitems 50), then crafting 7591, faction 4121, loot 6603, makegoods 23, (mtx_* tables 465 parsed + 6 unexplained), named 4241. Offsets after named (named_depricated, omega, playtest, pvp, quest, ...) are inferred, not checked.
- The captured body uses other numbers: loot 14648, crafting 2936 (inferred: another game version with 5 fewer rows per offset). Our server therefore currently dresses the player wrongly: numeric 25729 in the chest slot is a musket (2hMusket_Tanglevine), 16526/16527 in ring/amulet slots are a chest and gloves.
- v2 is the gear score (673, 664, 690, 666, 636, 540 match the tooltips).
- The "high" value (packed `v5>>6`) is the **quantity** (80 and 17 match the potions).
- v3..v7 are perks. From tooltips: 379 = PerkID_Gem_EmptyGemSlot; 1488 = armour attribute line "Bienestar" (health); 1419 = "Protección encantada"; 1799 = "Aversión física"; 1791 = "Potencia de frenado renovada"; {1363,1748} = {Vigor, Salud}; {1370,1634} = {Senda del destino drenadora, Condicionamiento de estocada}; {1757,1203} = {Fortalecimiento extremo, Agresividad}. The order within each pair is not separated.
- Perk numbers are not row order of one perk table with a single offset per table; 379 may be the first row of `perks_gems`. The perk-number loader is still being traced.
- v1 is still unnamed (candidate crafter/serial or instance number); the constant 17 and the -1 field (`q % 502` = 501) remain unknown.


## Q1-Q3 progress (2026-12-24, after the live +5 confirmation)

- **Q2 item numbering (now measured/confirmed):** the installed numbers from `.azoth/items/server-items.tsv` joined with `equipment.jsonl` form contiguous per-table ranges starting at 1 in file-name order: ai 1..349, ai_isleofnight 350..363, artifacts 364..436, battleroyale 437..643, common 644..2890 (2247 rows; the 2 rows at 2889..2890 are non-equippable), conquerorsitems 2891..2940, crafting 2941..10531, faction 10532..14652, loot 14653..21255, makegoods 21256..21278, named 21750..25990. The 6 rows between makegoods and named (21744..21749 before named 21750) are **`javelindata_itemdefinitions_mtx_generic` (6 rows, parsed)**; `mtx_2024-5` has 0 rows; the other extra path `mtx_2024-season6` sits in the 5-row gap after mtx_2024-4 (21698..21702, with `mtx_2025-01` starting 21703) and is inferred to hold those rows. Non-equippable rows are counted, not skipped. Tables after named remain inferred.
- **Captured body shift (live-confirmed):** the captured body uses numbers 5 lower than this build for the whole outfit (28 items); server should add 5 for those tables. Live test confirmed the +5 shift for every slot; weapon1 is the bow (captured 16291 → 16296 `2hBowVarangianT5`), slot 27 is the shield (25720 → 25725 `1hRshield_Tanglevine`), weapon2 is the longsword (25325 → 25330 `1hLongsword_FingerOfSuetekh`). Slot mapping needs no more checking.
- **Q1 perk tables (measured row counts and file names):** files `javelindata_perks_2025` 272, `perks_deprecated` 300, `perks_gems` 442, `perks_equipmentsetbonusesinfix` 42, `perks` 659, `perks_artifacts` 92, `perks_infix` 14 (total 1821 rows), plus `perkbuckets` and `perkexclusivelabels` (different tables). File-name-order concatenation with one offset per table does not fit the tooltip numbers (379, 1488, 1419, 1799, 1791, {1363,1748}, {1370,1634}, {1757,1203}); the loader or the row ordering is still to be found. The captured numbers belong to the older version, but the tooltip pairs were read in this client and are authoritative for this build.
- **Q3:** v1, the constant 17 and the -1 field (`q%502 = 501`) are still unnamed.


## Perk numbering: ruled out by computation and decompilation path (2026-12-24)

- Ruled out over all 1,821 unique PerkID rows (seven perk tables; highest number seen is 1799, so a dense index is plausible but not proven):
  - rank after sorting by CRC32 of the PerkID, lower case and raw case, 1-based;
  - alphabetical rank, case-insensitive and raw;
  - the seven tables one after another in row order, in every one of the 5,040 table orders, 0- and 1-based (best: 1 match, the empty gem slot).
- Not tried: CRC order with swapped bytes or signed compare, bucket order of a hash map, order of first use by another table (item PerkSlot columns, perk buckets).
- Zero-based row of each perk in its table (links from tooltip pairs; 379/1799/1791 firmest): perks_gems[0] EmptyGemSlot=379; perks[77] StatSwap_HP=1488; perks[603] Armor_DefBasic=1419; perks[442] Armor_RangeDefense_Physical=1799; perks[175] Ability_Musket_StoppingPower=1791; perks[310] Armor_DurDot and perks[602] Armor_Health = {1363,1748}; perks[171] Ability_Hammer_PathOfDestiny and perks[606] Armor_Conditioning_Thrust = {1370,1634}; perks[374] Weapon_DmgCrit and perks[79] StatSwap_BaseDamage = {1757,1203}.
- Tooltip display names map to PerkIDs: Bienestar = PerkID_StatSwap_HP, Protección encantada = PerkID_Armor_DefBasic, Aversión física = PerkID_Armor_RangeDefense_Physical, Potencia de frenado renovada = PerkID_Ability_Musket_StoppingPower, Vigor = PerkID_Armor_DurDot, Senda del destino drenadora = PerkID_Ability_Hammer_PathOfDestiny, Condicionamiento de estocada = PerkID_Armor_Conditioning_Thrust, Fortalecimiento extremo = PerkID_StatSwap_BaseDamage, Agresividad = PerkID_Weapon_DmgCrit, Ranura de gema vacía = PerkID_Gem_EmptyGemSlot. Salud matches three rows (PerkID_Amulet_HP perks[321], PerkID_Armor_Health perks[602], PerkID_Amulet_RaidEZMode_Health perks[621] with the same DisplayName key as Amulet_HP); the pair link for Salud is therefore not unique by display name.
- Measured decompilation: the item's perk list (Item / ItemDescriptor, offsets +0x18 and +0x1e8) carries 32-bit perk keys. GetPerkType (0x145c526a0) reads a key at +0x18 and resolves it with PerkDataManager via 0x142782d60 (PerkDataManager is keyed by uint32, likely AZ::Crc32). GetPerkId (0x145c524c0) reads a separate key array at +0x1e8. Validation ItemDescriptor 0x145cf5b70 -> 0x145b891f0 -> 0x145cf6880 treats the entries as keys directly and logs "Invalid perk id assigned to item %s, removing perk." (string 0x14845bd98) for invalid keys. Therefore the wire u16 (FullItemData+0x28..0x30) is converted to the 32-bit perk key before ItemDescriptor validation; the converting consumer is still unfound.
- Measured sibling (item number): ItemDataManager vtable g_148345bb0 slot +0x88 = 0x14443a7b0 looks up a row by hashing the u32 numeric item id into the map at manager+0x218 (no row-order arithmetic at lookup). The map fill/order is still to be decompiled (0x144429c40, 0x14442bc20, 0x14442ee60).
- The server does not derive perk numbers: it re-sends captured numbers for captured items and sends 0 for new items. This remains the correct behavior until the loader rule is proven.
