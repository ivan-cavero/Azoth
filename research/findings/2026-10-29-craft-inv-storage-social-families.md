---
id: finding-2026-10-29-craft-inv-storage-social-families
date: 2026-10-29
title: Crafting, Inventories, GlobalStorage and Social: 87 wires, with five decodes pinning 12 wires
status: current
replaced_by:
evidence: [decompile]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x141788630, 0x142d49390, 0x142d94df0]
cards: []
runs: []
source: research/atlas/meanings.md:2571-2584
---

### The Crafting / Inventories / GlobalStorage / Social families (2026-10-29)

Enumerated and decoded 2026-10-29 (fresh Ghidra) with the same method; 87/87 wires verified `entry-match` in `ClientMessages`. Counts: **Crafting 11, Inventories 11, GlobalStorage 15, Social 50** (the plan's `Social (45)` is stale; surface joins are Inventory(tab) 11, CraftingTreeExpandCollapse 11, inventario-storage 36). Five decodes pin **12 wires** because three of them are shared writer/reader groups. **No live record**, so each stays `partial`. Evidence: `.azoth/logs/run-20261029-craft-inv-social-msg/`.

| wire | message | body | group |
| --- | --- | --- | --- |
| `0xbb7` | `CraftingComponentServerFacet_CancelCrafting` | head-only **16 B** | 1 |
| `0x6c5` | `CraftingComponentServerFacet_InitiateSalvage` | **48 B** fixed (validators `FUN_141788630` <= 4, `FUN_142d49390` [-1,65535], `FUN_142d94df0` <= 10000) | 1 |
| `0x169f` | `GlobalStorageComponentServerFacet_ReadyGlobalOwnerData` | head + string vector + `u64` + 16 raw | 2 |
| `0x183` | `GlobalStorageComponentServerFacet_SetReplicateStorage` | **32 B measured**: head + 16 raw | shared by **5** GlobalStorage wires |
| `0x103f` | `SocialComponentServerFacet_RequestRemoveAllFriendInvites` | **17 B** | shared by **3** wires |

**What the server must do:** parse each body and change the crafting / storage / social replicated state. **Next:** `0xbb5 SetCraftingDetails`, `0x167b GetItems`, `0x1b84 RequestSearchStorage`, `0x9cb RequestSetChattingState`. Client build `30fe6461...`.
