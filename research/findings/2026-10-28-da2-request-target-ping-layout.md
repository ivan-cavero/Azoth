---
id: finding-2026-10-28-da2-request-target-ping-layout
date: 2026-10-28
title: `0xda2` RequestTargetPing is a 24-byte body: a shared 16-byte head plus one `u64` BE
status: current
replaced_by:
evidence: [decompile]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0xda2]
functions: [0x140877280, 0x14087af30, 0x1414dbca0, 0x14150e670, 0x142e915a0, 0x1432dfd50, 0x1433fca50, 0x1434471e0, 0x1461668a0]
cards: []
runs: []
source: research/atlas/meanings.md:2400-2411
---

### The third field layout: `0xda2`, decoded statically

`GroupsComponentServerFacet_RequestTargetPing` (`0xda2`, GUID `2559b6d7-06e9-4d69-8796-ee00b9d97df4`, type-table index 3490) is the plan's third target. Same method as `0x5de` and `0xf37`, and it lands on the same generic marshal thunk. `re message-names 0xda2` resolves record `0x1434471e0`; its accessor `FUN_1434471e0` stores the codec facet at descriptor+`0x48` with vtable `0x1481d1c48`, whose slot `+0x20` (MARSHAL) is the shared thunk `0x1414c0730` (`mov rax,[rdx]; jmp [rax+0x60]`) and whose slot `+0x28` (UNMARSHAL) is the ctor `0x1433fca50`. That ctor sets the message object's vtable to `0x1481d30e8` (the message name string `"GroupsComponentServerFacet_RequestTargetPing"` sits at `0x1481d3158`), so the writer is object vtable `+0x60` = `FUN_142e915a0` and the reader is `+0x68` = `FUN_1432dfd50` (reading the head through `FUN_14150e670`). Writer and reader agree field for field.

| # | Field | Codec | Object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x08` |
| 2 | `local_actor_id_word0` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x10` |
| 3 | `field_c` | `u64`, big-endian (`FUN_140877280`, htonl64 `FUN_1461668a0`) | `+0x20` |

The body is 24 bytes: the shared 16-byte head (`FUN_1414dbca0`, two `u64` BE) that `0x5de` and `0xf37` also use, then one more `u64` BE. The writer takes its third field from the message object's `+0x20` and the reader stores its third field at the same `+0x20`; the u64 reader is `FUN_14087af30`. **Evidence word: partial** - the order and the codec come from the writer and the reader independently, but no live record has been matched and the field meanings are unnamed. Client build `30fe6461...`. **What the server must do:** handle inbound `0xda2` as a 24-byte body - read the two `u64` BE head fields, then one `u64` BE - before sending anything back, since a wrong length desynchronizes the stream.
