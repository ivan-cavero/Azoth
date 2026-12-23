---
id: finding-2026-10-29-territory-families-enumeration
date: 2026-10-29
title: Territory families: 47 Interactor and 5 Detector wires, with 12+2 layouts decoded
status: current
replaced_by:
evidence: [decompile]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x140876ea0, 0x14087a410, 0x1414dbca0, 0x14150e670, 0x14259f180, 0x1426d64f0, 0x1426ffc00, 0x1429c1f60, 0x1429c2010, 0x1429c31c0, 0x1429c3420, 0x1429d6a30, 0x142db2750, 0x142db2960, 0x142dd8dc0, 0x142de8260, 0x142de85a0, 0x1430c9f70, 0x1430c9fb0, 0x1439e9ea0, 0x1439ea010, 0x143ea65b0, 0x1447e26d0, 0x1447e2770, 0x1447e34a0, 0x1447e35f0, 0x1447e8cb0, 0x1447e9070, 0x1447e9cb0, 0x1447e9ff0, 0x1447ea930, 0x1447eaaf0, 0x1447eba20, 0x1447ee6e0, 0x1447ee800, 0x1447f1890, 0x1447f19f0, 0x145c739d0, 0x145ce8d80]
cards: []
runs: []
source: research/atlas/meanings.md:2528-2570
---

### The Territory families: enumerated wires and the first decoded entry points (2026-10-29)

Enumerated and decoded 2026-10-29 (fresh Ghidra) with the same method; every wire verified `entry-match` in `ClientMessages`. **The registry counts `TerritoryInteractor` = 47 and `TerritoryDetector` = 5** client->server (52 total); the plan's `43` is stale. (`Territory` is a separate facet: `0xa77 UnclaimTerritory`.) All five rows share MARSHAL thunk `0x1414c0730`, the head `FUN_1414dbca0`/`FUN_14150e670`, and a shared **roster-entry sub-codec** `FUN_145c739d0`/`FUN_145ce8d80` (string@`+0x08`, string@`+0x30`, byte@`+0x58`). **No live record**, so each stays `partial`. Evidence: `.azoth/logs/run-20261029-territory-msg/`.

**`TerritoryInteractor` = 47:** `0xf6 0x1ab 0x1b6 0x1c5 0x36e 0x45e 0x550 0x5e1 0x68c 0x6bf 0x74f 0x764 0x7b3 0x86b 0x9d7 0x9fe 0xab2 0xab3 0xab4 0xab5 0xab6 0xab8 0xab9 0xaba 0xabb 0xabf 0xac1 0xac2 0xac3 0xac5 0xaca 0xacf 0xad3 0xad4 0xad7 0xad9 0xadb 0xadd 0xade 0xae0 0xae5 0xae7 0x139b 0x14cc 0x14cd 0x152a 0x17f4`

**`TerritoryDetector` = 5:** `0x8f9 0xa84 0xa88 0x13d9 0x1910`

| wire | message | body | writer / reader |
| --- | --- | --- | --- |
| `0xf6` | `TerritoryInteractorComponentServerFacet_RequestSetRoster` | >= 22 B var: head + 5 raw bytes + varint(<= 10) of `0x90`-byte roster entries | `FUN_1447e26d0` / `FUN_1447e2770` |
| `0x1c5` | `..._RequestStartProject` | **25 B** fixed: head + `u32` BE + bool + `u32` BE | `FUN_1447e34a0` / `FUN_1447e35f0` |
| `0x68c` | `..._RequestMovePlayer` | >= 31 B var: head + roster entry + 3x `u32` BE | `FUN_1447ee6e0` / `FUN_1447ee800` |
| `0x6bf` | `..._RequestSetGroupData` | **24 B** fixed: head + `u32` BE (<= 10) + 4 raw bytes | `FUN_1447ea930` / `FUN_1447eaaf0` |
| `0x74f` | `..._RequestSwapPlayers` | >= 38 B var: head + entryA + 2x `u32` + entryB + 2x `u32` | `FUN_1447f1890` / `FUN_1447f19f0` |

**What the server must do:** parse the head + roster entry/entries + scalars as above, then change the territory roster/project/group replicated state. **Next:** `0xad4 RequestRoster`, `0xae0 RequestLeave`, `0xae7 RequestRemoteInteract`, `0x9d7 SetTaxOrFee`. Client build `30fe6461...`.

**Second batch, 2026-10-29 - five more layouts (plus one bonus) and the updated counts.** Decoded fresh with the same method; the chain walker was calibrated on the two already-decoded controls (`0xf6`, `0x1c5`) and reproduced their atlas rows exactly before walking a new wire, and the object vtable is accepted only when its `+0x08` name accessor equals the `re message-names` string.

| wire | message | body | writer / reader |
| --- | --- | --- | --- |
| `0xad4` | `TerritoryInteractorComponentServerFacet_RequestRoster` | head-only **16 B** | `0x14259f170` / `0x14259f180` |
| `0xae0` | `..._RequestLeave` | **18 B**: head + `u16` BE (`+0x20`) | `0x1430c9f70` / `0x1430c9fb0` |
| `0xae7` | `..._RequestRemoteInteract` | **18 B**: head + `u16` BE (`+0x20`) | same pair as `0xae0` |
| `0x9d7` | `..._SetTaxOrFee` | **23 B**: head + `u16` BE (`+0x28`) + raw byte (`+0x24`) + **`f32` BE** (`+0x20`, reader clamps) | `0x1447e9cb0` / `0x1447e9ff0` |
| `0xeff` | `ObjectivesComponentServerFacet_RequestShareObjectiveWithGroup` | **24 B**: head + `u64` BE (`+0x28`) | `0x1439e9ea0` / `0x1439ea010` (same pair as `0xefc`) |
| `0xa39` | `ObjectivesComponentServerFacet_NotifyOpenUiScreen` | **20 B**: head + `u32` BE (`+0x20`) | `0x1426d64f0` / `0x1426ffc00` (same pair as `0x55`) |

**New primitive named:** `FUN_140876ea0` writes `f32` BE and `FUN_14087a410` reads it. **Counts after this batch:** Objectives 30 with 5 decoded (`0xa95 0x5b2 0xefc 0xeff 0xa39`), Contracts 16 with 2 (`0x814 0x9fc`), TerritoryInteractor 47 with 9 (`0xf6 0x1c5 0x68c 0x6bf 0x74f 0xad4 0xae0 0xae7 0x9d7`), TerritoryDetector 5 with 0. **Still open in these families:** `0xb9f LookupContracts` and `0x8a4 CompleteContractRequest` (both need their sub-codecs `FUN_142dd8dc0`/`FUN_142db2750`/`FUN_142db2960` decoded first). Next best: `0xad3 RequestSignupCount`, `0xacf RequestSignupList`, `0xaca RequestSignup`, then the two non-`DEBUG_` detector wires `0x8f9 AttemptTerritoryUnlock`, `0x1910 AttemptTerritoryExit`. Client build `30fe6461...`.

**Third batch, 2026-10-29 - the signup queries and both detector wires (fresh).** The chain walker was re-calibrated on `0xad4`/`0x1c5` (reproducing their atlas VAs) before any new wire, and the shared sub-codec `FUN_1429d6a30` was decoded first.

| wire | message | body | writer / reader |
| --- | --- | --- | --- |
| `0xad3` | `TerritoryInteractorComponentServerFacet_RequestSignupCount` | **20 B**: head + `u32` BE, range **0..2** | `0x1426d64f0` / `0x143ea65b0` |
| `0xacf` | `..._RequestSignupList` | **20 B**: head + `u32` BE, range **0..100** | `0x1426d64f0` / `0x1447eba20` |
| `0xaca` | `..._RequestSignup` | **22 B**: head + `u32` BE (0..2, `+0x24`) + `u16` BE (`+0x20`) | `0x1447e8cb0` / `0x1447e9070` |
| `0x8f9` | `TerritoryDetectorComponentServerFacet_AttemptTerritoryUnlock` | **54 B**: head + 16 raw token (`+0x38`) + `u64` BE `+0x48` + `u64` BE `+0x50` + `u16` `+0x24` + `u32` `+0x20` | `0x1429c1f60` / `0x1429c2010` |
| `0x1910` | `..._AttemptTerritoryExit` | **50 B**: same as `0x8f9` **minus the trailing `u32`** | `0x1429c31c0` / `0x1429c3420` |

**Sub-codec `FUN_1429d6a30` = 32 B:** raw 16 into `base+0x10` (no swap), `u64` BE into `base+0x20`, `u64` BE into `base+0x28`; with `base = object+0x28` that is `+0x38/+0x48/+0x50`. Ctor defaults: null UUID, `-1`, `0`. **Two measured lessons:** (1) **a shared writer does not imply a shared reader** - `0xad3`/`0xacf` share writer `0x1426d64f0` but differ only by which range validator stores the `u32` (`0x142de8260` 0..2 vs `0x142de85a0` 0..100), so reader-VA matching is not a way to group wire shapes; (2) the **`0..2` enum** (`0x142de8260`) appears at both `0xad3` and `0xaca` - the same C++ type at two wires, so it is a 3-valued signup selector, not a free `u32`. **Counts:** TerritoryInteractor 12/47 decoded; TerritoryDetector 2/5 (the 3 remaining are `DEBUG_` wires; `0xa88` cannot be named unambiguously because its GUID string is shared by two hooks). Client build `30fe6461...`.
