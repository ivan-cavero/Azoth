---
id: finding-2026-10-29-vitals-aoi-appearance-entitlement-families
date: 2026-10-29
title: Vitals, Aoi, PlayerAppearance and Entitlement families: 49 wires verified, nine pinned by five decodes
status: current
replaced_by:
evidence: [decompile, static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x1414cce00, 0x1414ccef0, 0x1414dbca0, 0x1414dbd10, 0x141512090, 0x141512130, 0x1415ad690, 0x14259f180, 0x1425a28b0, 0x1425a28f0, 0x1425f2530, 0x1425f2590, 0x1425f5e20, 0x1426d64f0, 0x1426ffc00, 0x1427d3210, 0x1427d3270, 0x14294ef30, 0x14294ef60, 0x142959860, 0x1429598a0, 0x143013b80, 0x143013fb0, 0x143016720, 0x143016780, 0x14326f6c0, 0x1432812b0, 0x1447ec4c0, 0x1465894b0, 0x146589590, 0x14659a3f0, 0x14659a4e0, 0x1465b0240, 0x1466a1630]
cards: []
runs: []
source: research/atlas/meanings.md:2615-2658
---

### The Vitals / Aoi / PlayerAppearance / Entitlement families (2026-10-29)

Enumerated and decoded 2026-10-29 (fresh Ghidra) with the same method; **49/49 wires verified `entry-match`**. Counts: **Vitals 25, Aoi 4, PlayerAppearance 2, Entitlement 18** (the plan's `Vitals (21)` is stale; Aoi/PlayerAppearance/Entitlement match). Five decodes pin **nine** wires because four are shared writer/reader groups. **No live record**: a scan of every `inbound-typed` line (141 distinct inbound wires) contains none of the 49, so every row stays `partial`. Evidence: `.azoth/logs/run-20261029-vitals-aoi-msg/`.

**`Vitals` = 25:** `0x5c 0x160 0x377 0x3f5 0x43d 0x561 0x837 0xd7a 0xeef 0xf39 0xfb3 0x1010 0x10cd 0x10ce 0x10cf 0x10d6 0x10d8 0x10d9 0x10db 0x10dc 0x10dd 0x14b2 0x180e 0x1885 0x1b77`

**`Aoi` = 4:** `0x120 0x283 0x406 0x7e5` · **`PlayerAppearance` = 2:** `0x190c 0x1914` · **`Entitlement` = 18:** `0x382 0xc28 0xc2e 0xc30 0xc36 0xc38 0xc39 0x12d5 0x138d 0x13f3 0x1485 0x1633 0x169e 0x1879 0x1a0a 0x1a0b 0x1a0c 0x1a29`

| wire | message | body | writer / reader |
| --- | --- | --- | --- |
| `0x1885` | `VitalsComponentServerFacet_RequestSetCurrentHealth` (+ `0x10d9`) | **20 B**: head + `f32` BE (`+0x20`) | `FUN_1425a28b0` / `FUN_1425a28f0` |
| `0x837` | `VitalsComponentServerFacet_RequestSetStatValue` (+ `0x10cd`) | **21 B**: head + `u8` (`+0x24`) + `f32` BE (`+0x20`) | `FUN_1447ec4c0` / `FUN_1465b0240` (tail `FUN_1466a1630`) |
| `0x43d` | `VitalsComponentServerFacet_RequestDamageSelf` | **32 B**: head + `u32` (`+0x2c`) + `f32` (`+0x28`) + `u32` (`+0x24`) + `f32` (`+0x20`) | `FUN_1465894b0` / `FUN_146589590` |
| `0x10d6` | `VitalsComponentServerFacet_RegisterListener` (+ `0x10d8`) | **40 B**: head + 16 raw (`+0x30`) + `u64` BE (`+0x40`) | `FUN_1427d3210` / `FUN_1427d3270` |
| `0x7e5` | `AoiComponentServerFacet_RequestDebugGridData` (+ `0x120`) | **52 B**: head + `u32` (`+0x28`) + 16 raw (`+0x2c`) + 16 raw (`+0x3c`) | `FUN_1414cce00` / `FUN_1414ccef0` (tail `FUN_1415ad690`) |

**What the server must do:** set the stat/health in replicated vitals state (clamp against the max), run self-damage through the damage pipeline once, add/remove the listener subscription, and answer (or empty-answer) the AOI debug grid query; the parse must never desynchronize the stream. **Next best:** `0x13f3 RequestClaimEntitlement` (its pair `0x1426d64f0`/`0x1426ffc00` is already the atlas `0x55` pair, so it costs no new codec), `0x190c DebugSetAppearance`, `0x283 DebugAssignGridLayer`, `0x561 RequestDoAfflictionDamage`, `0xf39 RequestSuicide` + `0x10ce` (asymmetric pair). The 11 head-only Vitals wires need no decode (the `0x14259f170`/`FUN_14259f180` pair, 16 B). Client build `30fe6461...`.

**Cheap rows, 2026-10-29 (fresh; six wires).** Calibration reproduced the `0x55` chain exactly before any new address was trusted.

| wire | message | body | writer / reader |
| --- | --- | --- | --- |
| `0x13f3` | `EntitlementComponentServerFacet_RequestClaimEntitlement` | **20 B**: head + `u32` BE (`+0x20`) - the `0x55` pair, byte for byte | `0x1426d64f0` / `0x1426ffc00` |
| `0xf39` | `VitalsComponentServerFacet_RequestSuicide` | **18 B**: head + bool (`+0x21`) + bool (`+0x20`) | `0x1425f2530` / `0x14326f6c0` |
| `0x10ce` | `VitalsComponentServerFacet_DebugRequestSuicide` | **18 B**, identical to `0xf39` | `0x1425f2530` / `0x1425f2590` |
| `0x561` | `VitalsComponentServerFacet_RequestDoAfflictionDamage` | 24 + varint + n: head + string (`+0x28`) + `f32` BE (`+0x24`) + `u32` BE (`+0x20`) | `0x14659a3f0` / `0x14659a4e0` |
| `0x283` | `AoiComponentServerFacet_DebugAssignGridLayer` | **222 B** + two strings: head + three 36-byte cell sub-heads + 2 strings + scalars (27 fields, container at `+0x30`) | `0x141512090` / `0x141512130` |
| `0x406` | `AoiComponentServerFacet_DebugResetAoiTracking` | head-only **16 B** | `0x1414dbca0` (the head writer itself, not the `0x14259f170` thunk) / `0x1414dbd10` |

**`0xf39`/`0x10ce` asymmetry, stated exactly:** one shared writer, two different readers whose inlined bool helpers (`FUN_1432812b0` vs `FUN_1425f5e20`) are instruction-for-instruction identical apart from one pointer load and both enforce `byte < 2`. The field order, codec and 18-byte body are the **same** for both: the asymmetry is in generated code and intent (the `DEBUG_` variant), **not on the wire**. Client build `30fe6461...`.

**Entitlement second pass, 2026-10-29 (fresh; 5 decodes pinning 6 wires).** Of 13 candidates, 6 were skipped as `DEBUG_` variants (`0xc28 0xc38 0xc39 0x1485 0x169e 0x1879`); the control `0x13f3` reproduced its atlas VAs before any new wire was walked.

| wire | message | body | writer / reader |
| --- | --- | --- | --- |
| `0x12d5` | `EntitlementComponentServerFacet_RequestResetEntitlements` | head-only **16 B** | `0x14259f170` / `0x14259f180` |
| `0x1a29` | `EntitlementComponentServerFacet_RequestMutePenaltyExpired` | head-only **16 B** (same pair) | `0x14259f170` / `0x14259f180` |
| `0x1633` | `..._ConfirmTransactionWithClientTransactionId` | **32 B** fixed: head + 16 raw bytes (no swap, `+0x30`) | `0x142959860` / `0x1429598a0` |
| `0x138d` | `..._RequestSyncPrimeGaming` | **16 + varint + len**, variable: head + one byte string (**no writer-side bound**) | `0x14294ef30` / `0x14294ef60` |
| `0x1a0a` | `..._ClientConfirmTransaction` | **17..55 B**: head + varint byte string, len **<= 38** (guarded both ways, `0x26`) | `0x143013b80` / `0x143013fb0` |
| `0x1a0c` | `..._ClientDeleteTransaction` | same as `0x1a0a` (one decode pins both) | same pair |

**What the server must do:** read the head only for `0x12d5`/`0x1a29`, then reset the entitlement set / clear the mute penalty; for `0x1633` match the 16 raw bytes to the open transaction before confirming; for `0x138d` push the opaque blob to the Prime Gaming path (**cap its length defensively** - the client does not); for `0x1a0a`/`0x1a0c` resolve or delete that client transaction (len <= 38). **Not decoded:** `0x1a0b ClientTransactionCancelled` (`0x143016720`/`0x143016780`) - the cheapest remaining row. Client build `30fe6461...`.
