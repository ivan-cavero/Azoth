---
id: finding-2026-10-29-mount-paperdoll-entry-layouts
date: 2026-10-29
title: Mount and Paperdoll entry points: six static layouts, no live record matched
status: current
replaced_by:
evidence: [decompile]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x4e5, 0xacc, 0xf3b, 0x1542, 0x15f3, 0x1677]
functions: [0x1414dbca0, 0x14150e670, 0x1425a3070, 0x1425a30b0, 0x1426d64f0, 0x1426ffc00, 0x142746100, 0x1435f0d20, 0x1438bb2b0, 0x1440f4760, 0x14657a670]
cards: []
runs: []
source: research/atlas/meanings.md:2479-2493
---

### The field layouts of the Mount and remaining Paperdoll entry points (`0x1677`, `0x15f3`, `0xacc`, `0x4e5`, `0x1542`, `0xf3b`), decoded statically

Decoded 2026-10-29 with the same method; all six resolve `entry-match` in trait `ClientMessages` and share the head writer `FUN_1414dbca0` (2x `u64` BE) / reader `FUN_14150e670`. Writer and reader agree; **no live record**, so each row stays `partial`. Evidence: `.azoth/logs/run-20261029-mount-paperdoll-msg/mount-paperdoll-field-layouts.md`.

| wire | message | writer / reader | body |
| --- | --- | --- | --- |
| `0x1677` | `MountComponentServerFacet_DismissMount` | `FUN_1435f0d20` / `FUN_1438bb2b0` | **18 B**: head + `u8` raw (`+0x21`, `<= 17`) + bool (`+0x20`) |
| `0x15f3` | `MountComponentServerFacet_OnRequestChangeMount` | `FUN_1426d64f0` / `FUN_1426ffc00` | **20 B**: head + `u32` BE (`+0x20`) (same pair as `0x55`) |
| `0xacc` | `MountComponentServerFacet_OnEnableMounts` | `FUN_1425a3070` / `FUN_1425a30b0` | **17 B**: head + bool (`+0x20`) |
| `0x4e5` | `PaperdollComponentServerFacet_UnequipAllItems` | `FUN_1425a3070` / `FUN_1425a30b0` | **17 B**: head + bool (`+0x20`) (same pair as `0xacc`) |
| `0x1542` | `PaperdollComponentServerFacet_RequestSwitchToLoadout` | `FUN_142746100` / `FUN_14657a670` | **17 B**: head + `u8` raw (`+0x20`, `<= 30`, **not** a bool) |
| `0xf3b` | `PaperdollComponentServerFacet_ToggleSheath` | `FUN_1426d64f0` / `FUN_1440f4760` | **20 B**: head + `u32` BE (`+0x20`, `<= 51`) |

**What the server must do:** read the head and the one trailing field per message, then change the mount / paperdoll replicated state; a wrong length desynchronizes the stream. Client build `30fe6461...`.
