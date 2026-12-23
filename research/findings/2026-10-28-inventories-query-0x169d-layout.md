---
id: finding-2026-10-28-inventories-query-0x169d-layout
date: 2026-10-28
title: `0x169d` QueryInventories is variable-length: head, `u32` BE, then a nested container
status: current
replaced_by:
evidence: [decompile, static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x169d]
functions: [0x140876e70, 0x140876f20, 0x140877b10, 0x14087a3c0, 0x14087a570, 0x14087b760, 0x1414dbca0, 0x14150e670, 0x1415a4920, 0x141725e20, 0x1417af5b0, 0x1417b2e70, 0x1435f0110, 0x1435f4700, 0x1435f47a0, 0x143617b30]
cards: []
runs: []
source: research/atlas/meanings.md:2778-2820
---

### The field layout of `0x169d` (Inventories QueryInventories), decoded statically

`InventoriesComponentServerFacet_QueryInventories` (`0x169d`, GUID
`5042e9de-567c-45eb-a112-829e68a7c263`, type-table index 5789) is decoded with the same
method as `0x5de`, `0xf37`, `0xda2`, `0x55`, `0x1676`, `0x1b7` and `0x969`, and
`re message-names 0x169d` confirms the name (entry-match). It resolves the registration
record `0x143617b30` (GUID string `0x148201738`); that record stores a codec facet at
descriptor+`0x48` with vtable `0x148200370`, whose slot `+0x20` (MARSHAL) is the shared
thunk `0x1414c0730` (`mov rax,[rdx]; jmp [rax+0x60]`) and whose slot `+0x28` (UNMARSHAL)
is the ctor `0x1435f0110`. That ctor sets the message object's vtable to `0x148201650`
(its `+0x08` is the name accessor `0x1435f48d0`, bytes `48 8d 05 29 ce c0 04 c3`, a
`lea rax,[rip+0x4c0ce29]` -> `"InventoriesComponentServerFacet_QueryInventories"` at
`0x148201700`), so the writer is object vtable `+0x60` = `FUN_1435f4700` and the reader is
`+0x68` = `FUN_1435f47a0`. Writer and reader agree field for field.

| # | Field | Codec | Object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x08` |
| 2 | `local_actor_id_word0` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x10` |
| 3 | `field_c` | `u32` BE (`FUN_140876e70` writer / `FUN_14087a3c0` reader) | `+0x88` |
| 4 | `field_d` | nested container (see below): presence byte, prefix-varint vector of `0x58`-byte string pairs, one string, one `u32` BE | `+0x20` |

`field_d` is **not a scalar**, which is why this body is variable-length while every other
decoded sibling so far is fixed-size. The writer `FUN_141725e20(msg+0x20)` and the reader
`FUN_1417af5b0(msg+0x20)` agree on its shape: (a) one byte via the stream vtable `+0x40`
telling whether an AZStd ref-object pointer is present (`FUN_1415a4920` / `FUN_1417b2e70`;
the reader's byte must be `< 2`); (b) a **prefix-varint count** (`FUN_140877b10` writer /
`FUN_14087b760` reader) of `0x58`-byte items, each carrying two length-prefixed byte
strings at item+`0x08` and item+`0x30` (`FUN_140876f20` writer / `FUN_14087a570` reader, a
prefix-varint length then raw bytes); (c) one length-prefixed byte string at container+
`0x38`; (d) one `u32` BE at container+`0x60`. The count is bounded by `0x2000001` on both
sides, and the empty/overflow branch writes a zero count.

The shared 16-byte head (`FUN_1414dbca0`, two `u64` BE) is the same one `0x5de`, `0xf37`,
`0xda2`, `0x55`, `0x1676`, `0x1b7` and `0x969` use; the `u32` writer is `FUN_140876e70`
and the reader head is `FUN_14150e670`. **Evidence word: partial** - the order and the
codec come from the writer and the reader independently, but no live record has been
matched and the field meanings are unnamed. Client build `30fe6461...`. **What the server
must do:** handle inbound `0x169d` by reading the two `u64` BE head fields, then one `u32`
BE, then the nested container (one presence byte, a varint count of `0x58`-byte string
pairs, one string, one `u32` BE), then change the inventory replicated state; a wrong
length desynchronizes the stream.
