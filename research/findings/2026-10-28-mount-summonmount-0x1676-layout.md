---
id: finding-2026-10-28-mount-summonmount-0x1676-layout
date: 2026-10-28
title: `0x1676` Mount SummonMount is head-only: a 16-byte body of two `u64` BE fields
status: current
replaced_by:
evidence: [decompile, static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x1676]
functions: [0x1414dbca0, 0x14150e670, 0x14259f180, 0x1438bb7b0, 0x1438ec0b0]
cards: []
runs: []
source: research/atlas/meanings.md:2671-2681
---

### The field layout of `0x1676` (Mount SummonMount), decoded statically

`MountComponentServerFacet_SummonMount` (`0x1676`, GUID `2c1c2135-368d-47c9-b2e9-3fd101b71f67`, type-table index 5750) is decoded with the same method as `0x5de`, `0xf37` and `0xda2`. `re message-names 0x1676` resolves the registration record `0x1438ec0b0`; its accessor stores a codec facet at descriptor+`0x48` with vtable `0x148234c58`, whose slot `+0x20` (MARSHAL) is the shared thunk `0x1414c0730` (`mov rax,[rdx]; jmp [rax+0x60]`) and whose slot `+0x28` (UNMARSHAL) is the ctor `0x1438bb7b0`. That ctor sets the message object's vtable to `0x148237228` (its `+0x08` is the name accessor `0x1438c1ee0`, a `lea rax,[rip+...]` -> `"MountComponentServerFacet_SummonMount"` at `0x148237298`), so the writer is object vtable `+0x60` = `0x14259f170` (a `jmp` thunk, bytes `e9 2b cb f3 fe`, to the shared head writer `FUN_1414dbca0`) and the reader is `+0x68` = `FUN_14259f180`. Writer and reader agree field for field: **both stop after the head**, so this message is head-only.

| # | Field | Codec | Object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x08` |
| 2 | `local_actor_id_word0` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x10` |

The body is 16 bytes: only the shared head (`FUN_1414dbca0`, two `u64` BE) that `0x5de`, `0xf37` and `0xda2` also use. The writer is the head writer reached through a `jmp` thunk and the reader `FUN_14259f180` calls only the head reader `FUN_14150e670`, with no extra codec; there is no third field on either side. **Evidence word: partial** - the order and the codec come from the writer and the reader independently, but no live record has been matched and the field meanings are unnamed. Client build `30fe6461...`. **What the server must do:** handle inbound `0x1676` as a 16-byte body - read the two `u64` BE head fields and nothing else - before summoning the mount, since expecting a longer body would desynchronize the stream.
