---
id: finding-2026-10-29-ability-progression-entry-layouts
date: 2026-10-29
title: Ability and Progression requests `0xb29`, `0xa8d` and `0x458` have static layouts only
status: current
replaced_by:
evidence: [decompile]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x458, 0xa8d, 0xb29]
functions: [0x14259f180, 0x143ccbb30, 0x143ccbb60, 0x1465a8bb0, 0x1465a9810]
cards: []
runs: []
source: research/atlas/meanings.md:2455-2466
---

### The field layouts of the Ability/Progression entry points (`0xb29`, `0xa8d`, `0x458`), decoded statically

Decoded 2026-10-29 with the same method. Writer and reader agree field for field and slot for slot; **no live record**, so each row stays `partial`. `Ability` has one reply message (`MasteryTreeRespecResponse 0xb2a`) but none of these expects one; `ProgressionPoint` has zero replies. Evidence: `.azoth/logs/run-20261029-ability-msg/ability-field-layouts.md`.

| wire | message | writer / reader | body |
| --- | --- | --- | --- |
| `0xb29` | `AbilityComponentServerFacet_RequestApplyAbilityPoints` | `0x14259f170` / `0x14259f180` | head-only **16 B** (same pair as `0x1676`/`0x969`/`0xc30`) |
| `0xa8d` | `AbilityComponentServerFacet_RequestChangeMappedAbility` | `FUN_1465a8bb0` / `FUN_1465a9810` | **26 B**: head + `u16` BE (`+0x28`) + two `u32` BE (`+0x24` then `+0x20`; first `<= 2`) |
| `0x458` | `ProgressionPointComponentServerFacet_RequestAssignPoolPoints` | `FUN_143ccbb30` / `FUN_143ccbb60` | **28 B**: head + three `u32` BE (`+0x28`, `+0x24`, `+0x20`; last `<= 0x1000`) |

**What the server must do:** read the head and the fields in the order above, then apply the pending ability-point / mapped-ability / pool-point change in replicated state; a wrong length desynchronizes the stream. Client build `30fe6461...`.
