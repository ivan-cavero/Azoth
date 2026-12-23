---
id: finding-2026-10-29-entitlement-store-entry-layouts
date: 2026-10-29
title: Five Entitlement/Store entry points have static field layouts, but no live record matched
status: current
replaced_by:
evidence: [decompile]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x382, 0xc2e, 0xc30, 0xc36, 0x1914]
functions: [0x14259f180, 0x143010b00, 0x143010e60, 0x143016080, 0x143016200, 0x1430186f0, 0x143018790, 0x146591280, 0x146591ea0]
cards: []
runs: []
source: research/atlas/meanings.md:2441-2454
---

### The field layouts of the Entitlement/Store entry points (`0xc36`, `0x382`, `0xc2e`, `0xc30`, `0x1914`), decoded statically

Decoded 2026-10-29 with the same method (registration accessor -> codec facet `+0x48` -> MARSHAL/UNMARSHAL -> object-vtable writer `+0x60` / reader `+0x68`); all five land on the shared marshal thunk `0x1414c0730`. Writer and reader agree field for field; **no live record**, so every row stays `partial`. The `re decompile` calls fell back to the identical cached corpus (`status=ok`, same build) because a concurrent job held the Ghidra project lock - run one Ghidra job at a time for fresh pseudocode. Evidence: `.azoth/logs/run-20261029-entitlement-msg/REPORT.md`.

| wire | message | writer / reader | body |
| --- | --- | --- | --- |
| `0xc36` | `EntitlementComponentServerFacet_InitializeTransaction` | `FUN_1430186f0` / `FUN_143018790` | variable: head (2x `u64` BE) + inline `transaction` container at `+0x40` (15 sub-fields: byte strings, `u32` `+0x78`, 16 raw bytes `+0x80`, bool `+0x90`, `u32` `+0x138`, three varint vectors, one varint list) + `u8` bool `+0x30` |
| `0x382` | `EntitlementComponentServerFacet_ClientInitializeTransaction` | `FUN_143010b00` / `FUN_143010e60` | variable: head + three byte strings <= 8 (`+0x50/60/70`) + `u32` BE <= 4 (`+0x80`) + 16 raw bytes (`+0x90`) + three byte strings <= 38 (`+0xa0/d0/100`) + one byte string <= 256 (`+0x130`) + `u32` BE (`+0x238`) + `u8` bool (`+0x30`) |
| `0xc2e` | `EntitlementComponentServerFacet_RequestServerGetEntitlements` | `FUN_143016080` / `FUN_143016200` | `17 + len`: head + `u8` bool (`+0x48`) + varint-prefixed byte string <= 25 (`+0x20..+0x40`) |
| `0xc30` | `EntitlementComponentServerFacet_RequestServerSyncEntitlements` | `0x14259f170` / `0x14259f180` | head-only **16 B** (same pair as `0x1676`/`0x969`) |
| `0x1914` | `PlayerAppearanceComponentServerFacet_PurchaseAppearanceChange` | `FUN_146591280` / `FUN_146591ea0` | head + twelve `u8` enum bytes in slot order `+0x29, +0x2a, +0x28, +0x2b..+0x33` (validated <= 100 / <= 2 / <= 100) -> **28 B** |

**What the server must do:** parse each body exactly (strings and vectors are varint-length prefixed), then apply the transaction/change to the replicated entitlement/store state; a wrong length desynchronizes the stream. Client build `30fe6461...`. **Unknown:** all field semantics (names are positional) and the `0xc36` nested-container element shapes beyond the list above.
