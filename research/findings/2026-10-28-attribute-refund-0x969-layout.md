---
id: finding-2026-10-28-attribute-refund-0x969-layout
date: 2026-10-28
title: `0x969` Attribute RequestRefundSpentPoints is a 16-byte head-only request
status: current
replaced_by:
evidence: [decompile, static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x969]
functions: [0x1414dbca0, 0x14150e670, 0x14259f180, 0x142749990, 0x142784d30]
cards: []
runs: []
source: research/atlas/meanings.md:2696-2706
---

### The field layout of `0x969` (Attribute RefundSpentPoints), decoded statically

`AttributeComponentServerFacet_RequestRefundSpentPoints` (`0x969`, GUID `9f759be2-2fea-4d9b-8572-366bfd07de70`, type-table index 2409) is decoded with the same method as `0x5de`, `0xf37`, `0xda2`, `0x55` and `0x1676`. `re message-names 0x969` resolves the registration record `0x142784d30`; its accessor stores a codec facet at descriptor+`0x48` with vtable `0x1480b7a40`, whose slot `+0x20` (MARSHAL) is the shared thunk `0x1414c0730` (`mov rax,[rdx]; jmp [rax+0x60]`) and whose slot `+0x28` (UNMARSHAL) is the ctor `0x142749990`. That ctor sets the message object's vtable to `0x1480b6700` (its `+0x08` is the name accessor `0x142745e30`, bytes `48 8d 05 39 09 97 05 c3`, a `lea rax,[rip+0x5970939]` -> `"AttributeComponentServerFacet_RequestRefundSpentPoints"` at `0x1480b6770` = vtable+`0x70`), so the writer is object vtable `+0x60` = `0x14259f170` (a `jmp` thunk, bytes `e9 2b cb f3 fe`, to the shared head writer `FUN_1414dbca0`) and the reader is `+0x68` = `FUN_14259f180`. Writer and reader agree field for field: **both stop after the head**, so this message is head-only.

| # | Field | Codec | Object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x08` |
| 2 | `local_actor_id_word0` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x10` |

The body is 16 bytes: only the shared head (`FUN_1414dbca0`, two `u64` BE) that `0x5de`, `0xf37`, `0xda2`, `0x55` and `0x1676` also use. The writer is the head writer reached through a `jmp` thunk and the reader `FUN_14259f180` calls only the head reader `FUN_14150e670`, with no extra codec; there is no third field on either side. **This differs from its `0x5de` sibling:** `0x5de` (`RequestSpendAttributePoints`) carried two varint-counted `u32` vectors (attribute indices `<= 4`, then points `<= 700`) and its body was 26 bytes, but the refund sibling carries no vectors at all - it is a parameterless 16-byte head-only request. The writer (thunk `0x14259f170`) and reader (`0x14259f180`) are literally the same pair `0x1676` uses. **Evidence word: partial** - the order and the codec come from the writer and the reader independently, but no live record has been matched and the field meanings are unnamed. Client build `30fe6461...`. **What the server must do:** handle inbound `0x969` as a 16-byte body - read the two `u64` BE head fields and nothing else - then refund the spent attribute points in replicated state; the `Attribute` family has zero reply messages, so nothing is sent back.
