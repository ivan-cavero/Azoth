---
id: finding-2026-10-28-trading-post-transaction-0x1b7-layout
date: 2026-10-28
title: `0x1b7` trading-post transaction request is 25 bytes: head, two `u32` BE, one bool
status: current
replaced_by:
evidence: [decompile, static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x1b7]
functions: [0x140876e70, 0x1408787b0, 0x14087a3c0, 0x1414dbca0, 0x14150e670, 0x142cd4180, 0x142e6bbb0, 0x1437bffe0, 0x1437c1f20, 0x14381f420]
cards: []
runs: []
source: research/atlas/meanings.md:2682-2695
---

### The field layout of `0x1b7` (Auction ExecuteTransaction), decoded statically

`CurrencyConversionComponentServerFacet_RequestExecuteTradingPostTransaction` (`0x1b7`, GUID `ac7d4486-80bc-48cf-9e22-aabcc5652f77`, type-table index 439) is decoded with the same method as `0x5de`, `0xf37`, `0xda2`, `0x55` and `0x1676`. `re message-names 0x1b7` resolves the registration record `0x14381f420`; its accessor stores a codec facet at descriptor+`0x48` with vtable `0x1482240d8`, whose slot `+0x20` (MARSHAL) is the shared thunk `0x1414c0730` (`mov rax,[rdx]; jmp [rax+0x60]`) and whose slot `+0x28` (UNMARSHAL) is the ctor `0x1437c1f20`. That ctor sets the message object's vtable to `0x148223810` (its `+0x08` is the name accessor `0x1437c0130`, bytes `48 8d 05 49 37 a6 04 c3`, a `lea rax,[rip+0x4a63749]` -> `"CurrencyConversionComponentServerFacet_RequestExecuteTradingPostTransaction"` at `0x148223880` = vtable+`0x70`), so the writer is object vtable `+0x60` = `FUN_142cd4180` and the reader is `+0x68` = `FUN_1437bffe0` (the same pointer the ctor calls). Writer and reader agree field for field.

| # | Field | Codec | Object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x08` |
| 2 | `local_actor_id_word0` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x10` |
| 3 | `field_c` | `u32`, big-endian (`FUN_140876e70`, reader `FUN_14087a3c0`) | `+0x28` |
| 4 | `field_d` | `u32`, big-endian (`FUN_140876e70`, reader `FUN_14087a3c0`), validated `<= 100000000` by `FUN_142e6bbb0` | `+0x24` |
| 5 | `field_e` | `u8` bool (0/1), raw 1-byte block (writer stream vtable `+0x40`, reader `FUN_1408787b0`), must be `< 2` | `+0x20` |

The body is 25 bytes: the shared 16-byte head (`FUN_1414dbca0`, two `u64` BE) that `0x5de`, `0xf37`, `0xda2`, `0x55` and `0x1676` also use, then two `u32` BE in the order `+0x28` then `+0x24`, then one bool byte. The writer takes its two `u32` from the message object's `+0x28` and `+0x24` in that order and the reader stores them at the same two slots in the same order, so the two are not swapped; the `u32` reader is `FUN_14087a3c0` and the reader head is `FUN_14150e670`. **Evidence word: partial** - the order and the codec come from the writer and the reader independently, but no live record has been matched and the field meanings are unnamed. Client build `30fe6461...`. **What the server must do:** handle inbound `0x1b7` as a 25-byte body - the two `u64` BE head fields, then two `u32` BE, then one bool byte - before applying the trading-post transaction, since a wrong length desynchronizes the stream.
