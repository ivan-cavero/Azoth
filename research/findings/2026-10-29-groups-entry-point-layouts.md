---
id: finding-2026-10-29-groups-entry-point-layouts
date: 2026-10-29
title: Groups entry points `0x967`, `0xd9e`, `0xda3` and `0xdac` have static layouts but no live match
status: current
replaced_by:
evidence: [decompile]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x967, 0xd9e, 0xda3, 0xdac]
functions: [0x140876e10, 0x140876ea0, 0x140877b10, 0x1408787b0, 0x14087a410, 0x14087b760, 0x1414dbca0, 0x14259f180, 0x1432739d0, 0x1433f9170, 0x1433fc730, 0x143417390, 0x1434403e0, 0x1434405e0, 0x143444fe0, 0x143445be0]
cards: []
runs: []
source: research/atlas/meanings.md:2412-2440
---

### The field layouts of the Groups entry points (`0x967`, `0xd9e`, `0xda3`, `0xdac`), decoded statically

Decoded 2026-10-29 with the same method as `0xda2`/`0x55` (registration accessor -> codec facet at descriptor+`0x48` -> MARSHAL `+0x20` (shared thunk `0x1414c0730`) / UNMARSHAL `+0x28` -> object-vtable writer `+0x60` / reader `+0x68`). Writer and reader agree field for field and slot for slot in every case; **no live record matched**, so each row stays `partial`. All four resolve `entry-match` in trait `ClientMessages`. Evidence: `.azoth/logs/run-20261029-groups-msg/groups-field-layouts.md`.

**`GroupsComponentServerFacet_RequestPing` `0x967`** (record `0x143444fe0`, facet `0x1481d1410`, writer `FUN_143417390` / reader `FUN_1433f9170`) - **body 30 B**

| # | field | codec | object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64` BE (shared head `FUN_1414dbca0`) | `+0x08` |
| 2 | `local_actor_id_word0` | `u64` BE (shared head) | `+0x10` |
| 3 | `field_c` | `u8` raw (`FUN_140876e10`/`FUN_14087a330`), asserted `<= 0x0e` | `+0x40` |
| 4 | `field_d` | `u32` BE (`FUN_140876ea0`/`FUN_14087a410`) | `+0x50` |
| 5 | `field_e` | `u32` BE | `+0x54` |
| 6 | `field_f` | `u32` BE | `+0x58` |
| 7 | `field_g` | `u8` bool `< 2` (`FUN_1408787b0`) | `+0x60` |

**`GroupsComponentServerFacet_CancelPing` `0xd9e`** (record `0x1434403e0`, facet `0x1481d1878`, writer `0x14259f170` / reader `FUN_14259f180`) and **`GroupsComponentServerFacet_CancelTargetPing` `0xda3`** (record `0x1434405e0`, facet `0x1481d20b0`, same writer/reader pair) - **both head-only, body 16 B**: `local_facet_id` `u64` BE `+0x08`, `local_actor_id_word0` `u64` BE `+0x10`.

**`GroupsComponentServerFacet_RequestRemoveRaidMember` `0xdac`** (record `0x143445be0`, facet `0x1481d5200`, writer `FUN_1433fc730` / reader `FUN_1432739d0`) - **body `16 + 1 + N`, N <= 40 -> 17..57 B**

| # | field | codec | object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64` BE (shared head) | `+0x08` |
| 2 | `local_actor_id_word0` | `u64` BE (shared head) | `+0x10` |
| 3 | `field_c_len` | prefix-varint length (`FUN_140877b10`/`FUN_14087b760`), bounded `< 0x29` | vector size (`+0x48`-`+0x20`) |
| 4 | `field_c_data` | `field_c_len` raw bytes (`FUN_140876e10`/`FUN_14087a330` loop) | inline buffer `+0x20..+0x48` |

**What the server must do:** `0x967` read the head + `u8` + three `u32` BE + `bool`, then change the Groups ping state; `0xd9e`/`0xda3` read the 16-byte head and nothing else, then cancel the (targeted) ping in replicated state; `0xdac` read the head + prefix-varint length (<= 40) + that many bytes (the raid-member id), then remove the member. A wrong length desynchronizes the stream in every case. Client build `30fe6461...`.
