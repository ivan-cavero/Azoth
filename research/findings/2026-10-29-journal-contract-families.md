---
id: finding-2026-10-29-journal-contract-families
date: 2026-10-29
title: Journal families: 30 Objective and 16 Contract wires, with six layouts decoded
status: current
replaced_by:
evidence: [decompile]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x140877b10, 0x14087b760, 0x1414dbca0, 0x14150e670, 0x142d9e5d0, 0x142d9e7a0, 0x142da5db0, 0x142da5f90, 0x142da8760, 0x142da8890, 0x142da9aa0, 0x142da9c10, 0x142db2750, 0x142db2960, 0x142db4910, 0x142db4a40, 0x142db8a20, 0x142dd8dc0, 0x1439e9ea0, 0x1439ea010, 0x1439f0870, 0x1439f0910, 0x1439f2c00, 0x1439f2c60]
cards: [msg.objectives-set-objective-auto-pinning, msg.objectives-update-tracked-objectives]
runs: []
source: research/atlas/meanings.md:2494-2527
---

### The Journal families: enumerated wires and the first decoded entry points (2026-10-29)

Enumerated and decoded 2026-10-29 (fresh Ghidra) with the same method; every wire verified `entry-match` in `ClientMessages` via the registration hook (not the adjacency table). **The registry now counts Objectives = 30 and Contracts = 16** (Journal surface join = 46); the plan's `27 / 14` (and an old `Journal | 41` line) are **stale**. All five rows below share MARSHAL thunk `0x1414c0730` and the head `FUN_1414dbca0` / `FUN_14150e670` (2x `u64` BE, 16 B); **no live record**, so each stays `partial`. Evidence: `.azoth/logs/run-20261029-journal-msg/`.

**Objectives = 30:** `0xefd 0xa4d 0xb69 0xefc 0xf02 0xcdf 0x716 0x961 0xf06 0xf09 0xd9c 0x59c 0x17d5 0x1ace 0x17f1 0xf0a 0x1a4d 0x1a4e 0xf07 0x19fa 0x1376 0x1d3 0x17d4 0xf01 0xa39 0xeff 0x15e0 0xa95 0xf03 0x5b2`

**Contracts = 16:** `0x814 0x8a4 0x4c9 0xb9c 0x440 0xba2 0x1487 0xb9f 0x9fc 0x340 0x1459 0x145c 0xba1 0x1623 0x1609 0xba0`

| wire | message | body | writer / reader |
| --- | --- | --- | --- |
| `0xa95` | `ObjectivesComponentServerFacet_SetObjectiveAutoPinning` | 17..53 B: head + varint(len <= 36) + N bool bytes | `FUN_1439f0870` / `FUN_1439f0910` |
| `0x5b2` | `ObjectivesComponentServerFacet_UpdateTrackedObjectives` | 17..81 B: head + varint(len <= 8) + N `u64` BE | `FUN_1439f2c00` / `FUN_1439f2c60` |
| `0xefc` | `ObjectivesComponentServerFacet_AbandonSingleObjective` | **24 B**: head + one `u64` BE | `FUN_1439e9ea0` / `FUN_1439ea010` |
| `0x814` | `ContractsComponentServerFacet_AcceptContractRequest` | **52 B**: head + raw 16 + raw 16 + `u32` BE | `FUN_142da5db0` / `FUN_142da5f90` |
| `0x9fc` | `ContractsComponentServerFacet_LookupContractsByParticipant` | **72/74 B measured**: head + 16 raw + 3x `u32` + blob64 (prefix varint, cap 64) + blob256 (prefix varint, cap 256) + `u32` + `u32`-vec (prefix varint, cap 3) + `u16`-vec (prefix varint, cap 25) + 16 raw last | `FUN_142d9e5d0` / `FUN_142d9e7a0` |

**What the server must do:** parse each body and change the objectives/contracts replicated state (`AbandonSingleObjective` has no reply; `AcceptContractRequest`/`LookupContractsByParticipant` expect one). **Next in these families:** `0xeff`, `0xa39`, `0xb9f`, `0x8a4`. Client build `30fe6461...`.

**Contracts closed, 2026-10-29 - the two wires that were blocked on nested sub-codecs.** The sub-codecs were decoded first, then the messages; writer and reader agree field for field and the two copy-ctors reproduce the field lists from the ctor side. Evidence: `.azoth/logs/run-20261029-contracts-subcodecs/`.

| sub-codec | writer / reader | layout | cap | over-cap behaviour |
| --- | --- | --- | --- | --- |
| A | `FUN_142dd8dc0` / `FUN_142db4a40` | `varint(n)` + n x 1 raw byte | 64 | writer emits length **0**; reader returns status 4 |
| B | `FUN_142db2750` / `FUN_142db4910` | `varint(n)` + n x 1 raw byte | 256 | same |
| C | `FUN_142db2960` / `FUN_142db8a20` | `varint(n)` + n x `u32` BE | 5 | same |

Prefix-varint widths (`FUN_140877b10`/`FUN_14087b760`): 1 B `< 0x80`, 2 B `< 0x4000`, 3 B `< 0x200000`, 4 B `< 0x10000000`, else 5 B.

**`0xb9f LookupContracts`** (writer `0x142da9aa0` / reader `0x142da9c10`) - **47..384 B**: head; `varint(<= 1)` + n x 16 raw bytes (`+0x40`); two `u32` BE 0..3 (`+0x60`, `+0x64`); sub-codec A <= 64 (`+0x68`); sub-codec B <= 256 (`+0xb0`); `u32` BE 0..100 (`+0x1b8`); 16 raw bytes **last** (`+0x30`).

**`0x8a4 CompleteContractRequest`** (writer `0x142da8760` / reader `0x142da8890`) - **75..95 B**: head; 16 raw (`+0x80`) then 16 raw (`+0x70`); `u32` BE 0..2 (`+0x38`, the same 3-way enum as `0xad3`/`0xaca`); `u32` 0..10000 (`+0x3c`); `u32` 0..4 (`+0x40`); `u32` **no range check** (`+0x44`); `u32` 0..10000 (`+0x48`); `u16` 0..10000 (`+0x4c`); sub-codec C <= 5 (`+0x50`); `u32` 0..5 **last on the wire, first in the object** (`+0x30`).

**Measured warning for any encoder:** an over-cap vector is **silent** on the write side (length 0, no error) while the reader rejects it with status 4 and clears the object, so over-running a cap produces a wrong answer rather than a visible failure. Client build `30fe6461...`.
