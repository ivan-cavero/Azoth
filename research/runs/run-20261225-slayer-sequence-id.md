---
id: run-20261225-slayer-sequence-id
date: 2026-12-25
title: Which sequence table record does a slayer sequence id select, and what is its name hash?
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server:
folder: .azoth/logs/runs/run-20261225-slayer-sequence-id
findings: [finding-2026-12-25-slayer-sequence-id-is-a-table-index]
---

## Question

Is the wire `slayerSequenceId` an index into a runtime table, and is the record's +0x10 u32 a CRC32 of a fragment name?

## Setup

Read-only ReadProcessMemory from PowerShell against private client A (pid 29616 at the scan, in world,
held by another agent; Easy Anti-Cheat absent; no Frida, debugger or writes). Scanned private RW memory
for relocated SlayerScriptInstance vtable 0x1484bb6d8, picked the 4-layer instance whose layer 0
candidate record had field_0 1080 / state 30, then read `data_obj+0x108`, `+0x180`, `+0x1a0` and the
candidate vectors of entries 34 (Idle), 450 (Sprint), 256 (Jump_Standing). Output copied by hand to
`probe-output.txt`.

## Result

- `data_obj+0x108 = 5059` records; `data_obj+0x1a0..0x1a8` has 992 candidate lists.
- Record fields: `+0` u32 equals its table index (1080, 3049, ...), `+0x10` u32 = IEEE CRC32 of the
  lowercase canonical name (table above in the finding).
- The resolver 0x146086300 picks a candidate whose required-tag bytes (+0x90..) are a subset of the
  active tag bitmask, longest list first, then field_0 = sequence id. Candidate entry 450 (Sprint)
  contains id 3049 (tags []), 1843 ([4a 5f]), 1566 ([5e]), 1583 ([6f]); entry 256 (Jump_Standing)
  contains 685 ([]), 1586 ([4a 5f]), 1842 ([5e]), 3214 ([6f]).
- Canonical name = lowercased `fragmentID` or `fragmentID + "_" + Tags("+"→"_")`; CRC32s verified for
  1080 idle (0xdc24b515), 3049 sprint (0xef8055b7), 2793 sprint_start (0xad9afbc3), 2421 strafe
  (0xb67a0835), 685 jump_standing (0x436b89af), 1296 idle_exhausted (0x221b7501), 1843
  sprint_2h_melee_greatsword (0x11e71fdf), 1586 jump_standing_2h_melee_greatsword (0xfd28b1a1), 1566
  sprint_1h_melee (0x1006eea5), 1583 sprint_2h_ranged (0xa9712deb), 1842 jump_standing_1h_melee
  (0x39d54ee7), 3214 jump_standing_2h_ranged (0x318adef7).
- Record 1566 (stance.rs Run "Musket") is named sprint_1h_melee; record 1842 ("Musket" Jump_Standing)
  is named jump_standing_1h_melee. The table's 2H_Ranged records are 1583 (Run) and 3214 (Jump_Standing).
- The table order/builder (why 1080=idle etc.) was not found; rank over player fragment CRC32s did not match.

## Not tested

- Rebuilding or dumping the whole 5059-record table.
- Which weapon the client had in that live session (another agent held it); no keys were sent.
- NPC scripts' data objects and the candidate tag-index mapping relative to PlayerMaleTags.
