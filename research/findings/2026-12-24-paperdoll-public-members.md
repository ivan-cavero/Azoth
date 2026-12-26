---
id: finding-2026-12-24-paperdoll-public-members
date: 2026-12-24
title: What others see of a player's gear, and which map puts a weapon in the hand
status: current
replaced_by:
evidence: [decompile, capture, live, static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033, 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x8]
functions: [0x146810eb0, 0x14659eae0, 0x14670e8e0, 0x1417b5080, 0x1417b5330, 0x141728b30, 0x141728f70, 0x141776b80, 0x1416789e0, 0x146952a30, 0x146951fc0, 0x146856440, 0x146855dc0, 0x142f9cc30, 0x142f9d520, 0x142f6c2d0, 0x1469530a0, 0x1466a3190, 0x145cea1a0, 0x14684eb80, 0x1467eb620, 0x145d1b650, 0x145d1af70, 0x14694d380, 0x14683cad0, 0x146772d80, 0x1468aa730, 0x1468aa620, 0x14692e020]
cards: [codec.remote-player-paperdoll]
runs: [run-20261224-movement-set]
source: decompile of the stock client, the committed capture fixtures and run-20261224-movement-set
---

## What the fragment is

The fragment is `PaperdollComponentReplicatedState` (key 62, prefix-varint type 3183, GUID B258A60E-FC21-40CF-8B86-57B7F6083D32). The type index maps to the registration hook `0x146810eb0` (facet vtable `0x148528508`), whose factory `0x14659eae0` allocates a 0x1e28-byte object and calls the state ctor `0x14670e8e0`. The state class vtable is `0x1485539a0`; its `+0x88`/`+0x90` are the shared replicated-state mask pair `0x141728b30`/`0x1417b5080`, and the per-member reader is `0x1417b5330` (member vtable slot `+0x30`). Group creation `0x1416789e0` returns group 1 (private) then group 2 (public); the registration `0x141776b80` appends members in call order.

The prefix varint is the client's own base-64 prefix code: byte < 0x80 is one byte; < 0xC0 adds `(b1 << 6)`; < 0xE0 adds `(b1 << 5) | (b2 << 13)`; and so on. Thus the header of this fragment is `3e af 31`: key `0x3e` = 62, type `(0xaf & 0x3f) | (0x31 << 6) = 47 + 3136 = 3183`.

## The public group (group 2)

The group mask is `0x04` (bit 2); the member mask is `0x1f` (members 0 to 4 of group 2, five of group 2's six members; member 5 is `loadoutSwapIncrement`, not in this mask). In the local spawn baseline (`wire-bodies.json`, wire 8, source `corpus:0x2a_T0x8_R.bin`) the Paperdoll fragment starts at body offset 31318; its payload is 2047 bytes (`06 ...`), and the public group is its last 156 bytes, from payload offset 1891. In the remote capture `0x8a_T0x8_R.bin` (wire-fixtures state bundle 21) the same fragment has payload `04 1f ...` and the public group is 173 bytes.

### Member table (offsets inside the 156-byte own-spawn public group, starting at the member mask byte)

| order | member (ctor string) | offset | own spawn bytes | encoding |
| --- | --- | --- | --- | --- |
| mask | group 2 member mask | +0 | `1f` | one byte, bits 0..4 |
| 0 | `sheatheMap` | +1 | `00 02 00 3f 00 00 00` | 7 raw bytes = 56-bit slot bitset |
| 1 | `itemSlotsAttachmentStatus` | +8 | `00 00 00 00 00 00 00` | 7 raw bytes = 56-bit slot bitset |
| 2 | `activeMap` | +15 | `00 00 00 09 00 00 00` | 7 raw bytes = 56-bit slot bitset |
| 3 | `visiblePaperdollSlots` | +22 | `00 01 06 08 00 00 00 02 ...` | compact map (see below) |
| 4 | `visibleItemVisualData` | +58 | `00 01 06 08 c5 2f ...` | compact map of item visual records |

**Members 0 to 2 (measured).** All three members share vtable `0x148553640`; the reader is `0x146952a30` and the writer `0x146856440`, both of which copy seven raw bytes (the reader calls the raw block reader with length 7; the writer tail-calls the raw block writer with length 7). `0x14684eb80` (the `IsSheathed` binding, vtable `0x14853a6d8` slot `+0xA0`) tests the `sheatheMap` data at state+0x7d0 as `*(uint32_t*)(state + (slot >> 5) * 4 + 0x7d0) >> (slot & 0x1f) & 1`. `0x1467eb620` (the `GetActiveSlot` binding, vtable `0x14853a6d8` slot `+0x78`) tests the active bitmap the same way. So slot `s` is word `s >> 5`, bit `s & 31`, and the bytes are little-endian words (the 7 bytes give 56 bits; ToggleSheath's `u32` slot is <= 51, inside the range).

- Own spawn bits (little-endian words): sheatheMap byte 1 = 0x02 (bit 9), byte 3 = 0x3f (bits 24..29) => **bits {9, 24, 25, 26, 27, 28, 29}**; activeMap byte 3 = 0x09 => **bits {24, 27}**; itemSlotsAttachmentStatus = empty.
- The remote capture `0x8a` has the identical three 7-byte members. The own-spawn bytes and the remote 0x8a bytes agree exactly at offsets +1..+21.

**Member 3 `visiblePaperdollSlots` (measured).** Vtable `0x1485536b0` (initialised by `0x1466e4b40`); reader `0x142f9cc30`; writer `0x142f89050`. The first byte is a prefix-varint map count. Count 0 enters the compact zero branch `0x142f9d520` -> `0x142f6c2d0`: a strict presence byte (0 or 1), if 1 a prefix-varint64 delta, then a prefix-varint32 count and that many big-endian u32 slot ids (read by `0x14087a3c0` = 4 raw bytes + ntohl). Non-zero count uses count + per-chunk-of-8 mask bytes + entries `[prefix-varint64 key][optional delta][bit-set ? big-endian u32 value]`. Own spawn: prefix 0, presence 1, delta 6, count 8, slots **[0, 27, 2, 4, 24, 1, 3, 25]**. Remote `0x8a`: prefix 0, presence 1, delta 7, count 9, slots **[0, 4, 49, 3, 48, 25, 2, 24, 1]**. It ends at offset +58 (own) / +62 (remote).

**Member 4 `visibleItemVisualData` (measured).** Vtable `0x148553750`; reader `0x146951fc0`; writer `0x146855dc0`. Same map shape: prefix-varint count 0 enters the compact zero branch `0x1469530a0` -> `0x1466a3190`: presence byte, optional prefix-varint64 delta, prefix-varint32 element count, then that many 0x38-byte visual data records read by `0x145cea1a0` (a prefix-varint32 id, a flags byte; bit 0 adds a prefix-varint u16; bit 1 adds 4 raw bytes; then, with the global feature flag set as in this build, a big-endian u32 and 4 raw bytes). Own spawn: prefix 0, presence 1, delta 6, count 8, ids **[17893, 25720, 17655, 12465, 16291, 25729, 18109, 25325]**, each with flags 0 and zero trailing fields; it ends exactly at +156. Remote `0x8a`: prefix 0, presence 1, delta 16, count 9, 9 records, ends exactly at +173. So the 156 vs 173 byte difference is the different item-visual list and visible-slot list, not the three fixed maps.

The full own 156-byte public group:

```
1f0002003f000000000000000000000000000900000000010608000000000000
001b00000002000000040000001800000001000000030000001900010608c52f
02000000000000000000d82303000000000000000000d7270200000000000000
0000b1c2000000000000000000a3fe000000000000000000c124030000000000
00000000dd3502000000000000000000cd1703000000000000000000
```

## Slot aliases and candidates (measured alias values)

`0x145d1b650` registers `PaperdollSlotTypesAlias` names and values: ACTIVE_WEAPON=0x32, ACTIVE_MAIN_HAND_WEAPON=0x34, ACTIVE_OFF_HAND_WEAPON=0x37, TOOL_SLOT=0x3a, ACTIVE_RUNE_SLOT=0x3b (also MAIN_HAND_OPTION_1..3 = 0x18..0x1a, OFF_HAND_OPTION_1..3 = 0x1b..0x1d). `GetActiveSlot` (0x1467eb620) maps ACTIVE_MAIN_HAND_WEAPON over the candidate list at `0x14856d480` = **[24, 25, 26, 9]**, ACTIVE_OFF_HAND_WEAPON over `0x14856d490` = **[27, 28, 29, 10]**, TOOL_SLOT returns 9, ACTIVE_RUNE_SLOT checks bit 0x0d of word at +0x134 (slot 45), and the generic path scans slots 0..49 and returns 0x32 (50) when none is set.

## The short answer

- `itemSlotsAttachmentStatus` decides what is in the hand: bit 24 the first weapon, bit 25 the second, none
  for both on the body (live).
- `sheatheMap` bit set = put away. `activeMap` = the chosen slots. Both are state the scripts read. Neither
  changes what others see (live, six combinations).
- Server: `server/crates/everfall-wire/src/weapon_in_hand.rs` writes the three maps, and
  `server/crates/everfall-world/src/animation/hands.rs` says when a weapon reaches the hand.
- Not known: what both weapon bits set at once do, and an off-hand item such as a shield. Members 3 and 4 are
  still the captured ones, so all players show the same gear.

## Slot table, writers and sheathe polarity

**Exact `PaperdollSlotTypes` values (measured, 0x145d1af70).** The enum registration `0x145d1af70` registers `Javelin::PaperdollSlotTypes`:

| value | name | value | name |
| --- | --- | --- | --- |
| 0x00 | HEAD_SLOT | 0x18 (24) | MAIN_HAND_OPTION_1 |
| 0x01 | CHEST_SLOT | 0x19 (25) | MAIN_HAND_OPTION_2 |
| 0x02 | HANDS_SLOT | 0x1a (26) | MAIN_HAND_OPTION_3 |
| 0x03 | LEGS_SLOT | 0x1b (27) | OFF_HAND_OPTION_1 |
| 0x04 | FEET_SLOT | 0x1c (28) | OFF_HAND_OPTION_2 |
| 0x05 | AMULET_SLOT | 0x1d (29) | OFF_HAND_OPTION_3 |
| 0x06 | TOKEN_SLOT | 0x1e..0x20 | BAG_SLOT_1..3 |
| 0x07 | RING_SLOT | 0x21..0x2d | CHOPPING/CUTTING/DRESSING/MINING/FISHING/AZOTHSTAFF/INSTRUMENT_FLUTE/GUITAR/MANDOLIN/UPRIGHTBASS/DRUMS/THROWABLE_OBJECT/HEART_GEM |
| 0x08 | PAINT_SLOT | 0x2e | MOUNT_BUFF_1 |
| 0x09 (9) | **GATHERABLE_HAND_SLOT** (string alias "main-hand") | 0x2f | MOUNT_BUFF_2 |
| 0x0a (10) | OFF_HAND_SLOT | 0x30 | MOUNT_ATTACHMENT_1 |
| 0x0b (11) | TWO_HAND_SLOT | 0x31 | MOUNT_ATTACHMENT_2 |
| 0x0c..0x13 | ARROW_AMMO, CARTRIDGE_AMMO, QUICK_SLOT_1..6 | | |
| 0x14..0x17 | BACKPACK, MOUTH, SADDLE, BRIDLE | | |

So the active-map bits `{24, 27}` are **MAIN_HAND_OPTION_1 + OFF_HAND_OPTION_1**. Slots 24, 25, 26 are the three main-hand options (first/second/third weapon slots under the enum's own numbering); 27, 28, 29 are the three off-hand options. Slot 9 (GATHERABLE_HAND_SLOT, alias "main-hand") is the tool/main-hand fallback in the ACTIVE_MAIN_HAND_WEAPON candidate list [24,25,26,9]; slot 10 (OFF_HAND_SLOT) is the off-hand fallback in [27,28,29,10]. The live "first weapon key 1 / second weapon key 2" mapping to MAIN_HAND_OPTION_1 vs MAIN_HAND_OPTION_2 was not measured in this session; the enum names and candidate order are measured.

**Who writes the maps.**
- `0x14694d380` (`vtable_14853a220::slot_69`, takes a slot id) toggles the bit at the component's local bitmap (`this+0x1d0 + (slot>>5)*4`) and writes the same bit into the replicated state's `sheatheMap` at `state+0x7d0 + (slot>>5)*4`; it also resets member0's `+0x7c8` marker when the state bit changes. This is the local sheathe toggle/predictor path.
- `0x14683cad0` (`vtable_14853b750::slot_22`) copies `sheatheMap` (member 0, via `0x14692e020(state+0x7c0, source+0x7d0)`) and `itemSlotsAttachmentStatus` (state+0x7f0 from source+0x800) from the local render structure into the replicated state. Its `0x14692e020` helper is called nowhere else.
- `0x146772d80` (the client paperdoll apply path) copies `*(uint64_t *)(state+0x830)` (activeMap member data) into the local component at `+0x1c8` (local active bitmap), then calls the local GetActiveSlot for aliases 0x34 and 0x37 and notifies with `sub_146924030`. So the replicated activeMap is read/applied here; `GetActiveSlot` 0x1467eb620 itself reads the same local bitmap at `this+0x130`.
- The wire path itself is written by the member reader `0x146952a30` for all three fixed members; the writers `0x146856440` serialise the 7 bytes out.

**Sheathe polarity (measured by client API + spawn baseline).** The binding named `IsSheathed` is `0x14684eb80` (request bus registration, vtable `0x14853a6d8` slot `+0xA0`); its return value is the bit of `sheatheMap` for the requested slot (state path at `state+0x7d0`, cached local path at `this+0x138`). Bit 1 therefore means **IsSheathed = true (sheathed)**; bit 0 means not sheathed (drawn/active). The captured spawn baseline, taken with both weapons sheathed, has every main/off-hand option bit 24..29 set in `sheatheMap`, which corroborates 1 = sheathed. The writer `0x14694d380` toggles exactly this bit.

## Live result and static action data (2026-12-24, later)

**LIVE (measured by the parent, private client 97f17f..., build with an experiment that changes only the maps, seen by the other client).** The owner holds the greatsword (key 1):
- `itemSlotsAttachmentStatus = 0` makes the other client show **both weapons put away**, for every combination of `sheatheMap` and `activeMap` tried (all bits, none, minus 24/27, minus 25/28; active 24,27 or 25,28). So neither `sheatheMap` nor `activeMap` decides whether a weapon is visually in the hand.
- `itemSlotsAttachmentStatus` bit 24 makes the **greatsword in the remote player's hands**.
- `itemSlotsAttachmentStatus` bit 25 makes the **greatsword on the back and the musket in the hands**.

So, measured live: `itemSlotsAttachmentStatus` bit `s` = "this slot's mesh is in the hand"; slot 24 = the first weapon (key 1; MAIN_HAND_OPTION_1) and slot 25 = the second weapon (key 2; MAIN_HAND_OPTION_2). The earlier note that the constant blob "always shows the musket in the hands" was wrong: it was the musket in its own place when put away. This resolves the drawn/hand state: it is member 1, not member 0 or 2, and it matches the measured enum names (24 MAIN_HAND_OPTION_1, 25 MAIN_HAND_OPTION_2) and the live key-1/key-2 mapping. `sheatheMap` bit 1 stays the logical IsSheathed result returned by 0x14684eb80 (bit 1 = sheathed); the live test shows that logical sheathe flag is not what drives the remote mesh-in-hand visual. `visiblePaperdollSlots` and `visibleItemVisualData` did not need to change in the live test (both weapons are already in the captured list).

**Exact bytes to send (public group starting at member mask byte 0x1f; add 1 for the 0x04 group mask prefix).** Member 1 `itemSlotsAttachmentStatus` occupies public offsets +8..+14; its word 0 byte 3 is public offset +11.
- Both weapons put away: member 1 `00 00 00 00 00 00 00` (bytes +8..+14), regardless of `sheatheMap`/`activeMap` (live-tested).
- Greatsword (first weapon, slot 24) in the hand: member 1 `00 00 00 01 00 00 00` (bit 24 = word 0 bit 24, byte +11 = 0x01).
- Musket (second weapon, slot 25) in the hand: member 1 `00 00 00 02 00 00 00` (bit 25 = byte +11 = 0x02); the greatsword bit 24 is clear, which the live test reports as greatsword on the back.
- Member 0 `sheatheMap` and member 2 `activeMap` can stay as captured (`00 02 00 3f 00 00 00` and `00 00 00 09 00 00 00`) for the visual switch; to track the logical state, set `activeMap` bit 24/25 to the active main-hand option and `sheatheMap` bit 1 = sheathed.

**STATIC DATA (playeractions_sheathe.actionlist, decoded copy under `...\Temp\opencode\re\al\`, reported and spot-checked; marker times from `animations/mannequin/adb/player/*.adb` copies under `...\Temp\opencode\re\adb\`).** Key 1 sheathes the current weapon at once, then `SheatheWeapon UnSheathe MAIN_HAND_OPTION_1` with `UpdateAttachment=false` and `SetActiveWeapon main-hand-option-1`, both OnEnter; `AttachItemMesh` is only at the mannequin marker `Unsheathe_Weapon`; on exit the item is attached anyway. Marker times given: greatsword draw 533 ms standing, 267 ms crouched; 2H ranged (musket) draw 167 ms standing, 233 ms crouched; put away 2H ranged 733 ms.

**File reading of the decoded ADB copies (measured from the local XML copies, not from code):**
- `player_greatsword.adb` under `Unsheathe_UpperBody`: Fragment `Tags="2H_Melee+Greatsword+Stand"` has `<Name value="unsheathe_weapon"/>` at `Blend ExitTime="0.53333336"` (533 ms); Fragment `Tags="2H_Melee+Greatsword+Crouch"` has it at `0.26666668` (267 ms).
- `player_2h_ranged.adb`: `Tags="2H_Ranged+Crouch+Idle"` has `unsheathe_weapon` at `0.23333333` (233 ms), `Tags="2H_Ranged+Crouch"` also at `0.23333333`, and `Tags="2H_Ranged+Prone"` `Sheathe` has `sheathe_weapon` at `0.73333335` (733 ms). The 167 ms standing 2H ranged value is from the parent's reading of the same copy.
- `player.adb`, put away: `From_Greatsword` 833 ms standing and 1133 ms crouched, `From_2H_Ranged` 733 ms.


## Attachment rule and the slot 25 fault (measured + inferred)

**Correction, 2026-12-24, live:** there is no fault to repair. The musket sits beside the right hand whenever
both weapons are away, on the owner's screen and on the other player's alike, also after it was drawn and put
back (bit 25 went 1 to 0). So the default at creation is not the cause, and priming the bits is not needed. The
conclusion and the experiments below are kept only for the addresses they name.

**What decides the joint (measured from the stock build).**
- `sub_146854490(component, slot, itemVisual, inHand)` is the single attach dispatch: `inHand=1` calls `sub_146852e70` (hand joint), `inHand=0` calls `sub_1468525a0` (body/sheath joint).
- The per-slot in-hand bit lives in the client local bitmap at `component+0x1d8` (word `slot>>5`, bit `slot&31`). The setter `0x1467741e0` (vtable `0x14853a220` slot `+0x248`, the callback used by `0x146772d80`) clears/sets that local bit and calls the mesh object's `+0x2c8` (clear, body) or `+0x2c0` (set, hand).
- Mesh creation/refresh `0x1468fb3e0` reads the local `+0x1d8` bit and calls `sub_146854490(..., bit)`. It only walks entries of the pending-slot map at `component+0x25b0` whose flag byte `+0xc` is non-zero (slots queued as changed by `0x14683a430`).
- On a replicated-state apply, `0x146772d80` compares, for each queued slot only: `sheatheMap` (state+0x7d0) vs local `+0x1d0` → old sheathe setter (vtable `+0x15` + `sub_146920b90`); and `itemSlotsAttachmentStatus` (state+0x800) vs local `+0x1d8` → setter `0x1467741e0`. **It calls the setter only when the state bit differs from the local bit.** `activeMap` only updates the local active map, calls `GetActiveSlot` for aliases 0x34/0x37 and `sub_146924030`; it does not touch attachment.
- `SheatheWeapon` action node (data fields `SheatheOption`, `SlotToSheathe`, `UpdateAttachment` parsed by `0x142bb8970`): its runtime executor was not located in this pass. `AttachItemMesh` is the marker-driven hand path; `UpdateAttachment=true` is expected to call the same `sub_146854490` attach path, while `false` leaves the mesh to the mannequin marker. Marked **partial** (action node runtime not traced).

**Conclusion (inferred from measured code + live facts).** A new weapon-slot mesh defaults to the hand joint at creation, and a slot whose `itemSlotsAttachmentStatus` bit stays 0 from creation is never moved to the body: the local bit (0) equals the state bit (0), so no setter call is made, and the slot never enters the changed-slot path. That is a **default at creation + missing 1→0 transition/event**, not a wrong private member of our owner state: a remote that never had bit 25 set shows the same fault. A remote whose bit 25 went 1→0 is corrected, matching the setter being triggered only on a bit difference. Slot 24 at spawn is on the back because it was active/queued and processed; slot 25 was never active/queued.

**Smallest server change to try first (bytes, public group offsets).** Member 1 `itemSlotsAttachmentStatus` is at public offsets +8..+14; word 0 byte 3 is +11 (add 1 with the 0x04 group mask). Prime the transition for each visible main-hand weapon slot: send an initial state with `itemSlotsAttachmentStatus = 00 00 00 03 00 00 00` (bits 24 and 25 set), then one state update later send the intended `00 00 00 00 00 00 00` (both put away). For "greatsword drawn, musket put away" use `00 00 00 01 00 00 00` (bit 24) after priming bit 25; for "musket drawn, greatsword on back" use `00 00 00 02 00 00 00`. If priming both bits is visually noisy, try only the slot that must move: `00 00 00 02 00 00 00` → `00 00 00 00 00 00 00`.
**Live experiments in order:** (1) remote/owner at spawn: member 1 bit 25 only 1 then 0; expect musket moves from hand to body. (2) both bits 24+25 1 then 0; expect both on body. (3) if (1) works, server should remember the previous attachment bit per slot and emit a 1→0 transition whenever a slot becomes visible with bit 0; if it does not work, check the pending-slot map (`0x14683a430` / `component+0x25b0`) is queued for slot 25 on the same update and test whether a missing `SheatheWeapon`/marker event is needed.
