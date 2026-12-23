---
id: finding-2026-10-28-chat-addsubscription-0x55-layout
date: 2026-10-28
title: `0x55` Chat AddSubscription is a 20-byte body: shared 16-byte head plus one `u32` BE
status: current
replaced_by:
evidence: [decompile, static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x55]
functions: [0x140876e70, 0x14087a3c0, 0x1414dbca0, 0x14150e670, 0x1426d64f0, 0x1426ffc00, 0x143e61850, 0x143e7ab60]
cards: []
runs: []
source: research/atlas/meanings.md:2659-2670
---

### The field layout of `0x55` (Chat AddSubscription), decoded statically

`ChatComponentServerFacet_AddSubscription` (`0x55`, GUID `4b8ff2a2-0b01-4a13-9808-8eae117ad2d9`, type-table index 85) is decoded with the same method as `0x5de`, `0xf37` and `0xda2`. `re message-names 0x55` resolves the registration record `0x143e7ab60`; its accessor stores a codec facet at descriptor+`0x48` with vtable `0x1482cfe60`, whose slot `+0x20` (MARSHAL) is the shared thunk `0x1414c0730` (`mov rax,[rdx]; jmp [rax+0x60]`) and whose slot `+0x28` (UNMARSHAL) is the ctor `0x143e61850`. That ctor sets the message object's vtable to `0x1482d03f8` (its `+0x08` is the name accessor `0x143e62d00`, a `lea rax,[rip+...]` -> `"ChatComponentServerFacet_AddSubscription"` at `0x1482d0468`), so the writer is object vtable `+0x60` = `FUN_1426d64f0` and the reader is `+0x68` = `FUN_1426ffc00`. Writer and reader agree field for field.

| # | Field | Codec | Object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x08` |
| 2 | `local_actor_id_word0` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x10` |
| 3 | `field_c` | `u32`, big-endian (`FUN_140876e70`, htonl `FUN_146166830`) | `+0x20` |

The body is 20 bytes: the shared 16-byte head (`FUN_1414dbca0`, two `u64` BE) that `0x5de`, `0xf37` and `0xda2` also use, then one `u32` BE. The writer takes its third field from the message object's `+0x20` and the reader stores its third field at the same `+0x20`; the u32 reader is `FUN_14087a3c0` and the reader head is `FUN_14150e670`. **Evidence word: partial** - the order and the codec come from the writer and the reader independently, but no live record has been matched and the field meanings are unnamed. Client build `30fe6461...`. **What the server must do:** handle inbound `0x55` as a 20-byte body - read the two `u64` BE head fields, then one `u32` BE - before changing the chat-subscription state, since a wrong length desynchronizes the stream.
