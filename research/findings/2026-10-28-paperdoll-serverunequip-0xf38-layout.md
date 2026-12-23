---
id: finding-2026-10-28-paperdoll-serverunequip-0xf38-layout
date: 2026-10-28
title: `0xf38` ServerUnequipItem is a 29-byte body: head, three `u32` BE, one bool
status: current
replaced_by:
evidence: [decompile, live]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0xf38]
functions: [0x140876e70, 0x1408787b0, 0x14087a3c0, 0x1414dbca0, 0x14150e670, 0x141626440, 0x141651260, 0x142d94d20, 0x142d94df0, 0x142e6bae0, 0x146566a10, 0x1465672f0, 0x1465686f0, 0x1465e7d70, 0x1468138b0]
cards: []
runs: []
source: research/atlas/meanings.md:2728-2777
---

### The field layout of `0xf38` (Paperdoll ServerUnequipItem), decoded statically

This is the sibling the plan means by its `0x658` line (see the mis-map note above):
`PaperdollComponentServerFacet_ServerUnequipItem` at wire **`0xf38`** (GUID
`8282246d-7664-4676-a8ce-05e04a9daacd`, type-table index 3896), decoded with the same
method as `0x5de`, `0xf37`, `0xda2`, `0x55`, `0x1676`, `0x1b7` and `0x969`. `re
message-names 0xf38` resolves the registration record `0x1468138b0` (GUID string
`0x148518a28`); it stores a codec facet at descriptor+`0x48` with vtable `0x148518b58`,
whose slot `+0x20` (MARSHAL) is the shared thunk `0x1414c0730` (`mov rax,[rdx]; jmp
[rax+0x60]`) and whose slot `+0x28` (UNMARSHAL) is the ctor `0x1465686f0`. That ctor sets
the message object's vtable to `0x148518918` (its `+0x08` is the name accessor
`0x146567640`, bytes `48 8d 05 89 13 fb 01 c3`, a `lea rax,[rip+0x1fb1389]` ->
`"PaperdollComponentServerFacet_ServerUnequipItem"` at `0x1485189d0`), so the writer is
object vtable `+0x60` = `FUN_146566a10` and the reader is `+0x68` = `FUN_1465672f0`
(reading the tail through `FUN_1465e7d70`). Writer and reader agree field for field.

| # | Field | Codec | Object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x08` |
| 2 | `local_actor_id_word0` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x10` |
| 3 | `field_c` | `u32` BE (`FUN_140876e70` writer / `FUN_14087a3c0` reader), validated by `FUN_142d94d20` | `+0x2c` |
| 4 | `field_d` | `u32` BE (same codec pair), an int in `[-1, 501]` (`FUN_142e6bae0`) | `+0x28` |
| 5 | `field_e` | `u32` BE (same codec pair), validated by `FUN_142d94df0` | `+0x24` |
| 6 | `field_f` | `u8` bool (0/1), raw 1-byte block (writer stream vtable `+0x40`, reader `FUN_1408787b0`), must be `< 2` | `+0x20` |

The body is 29 bytes: the shared 16-byte head (`FUN_1414dbca0`, two `u64` BE) that
`0x5de`, `0xf37`, `0xda2`, `0x55`, `0x1676`, `0x1b7` and `0x969` also use, then three
`u32` BE in the writer's order `+0x2c`, `+0x28`, `+0x24`, then one bool byte. The reader
runs the three `u32` through the same validators and stores them at the same slots in the
same order (`FUN_142d94d20`->`+0x2c`, `FUN_142e6bae0`->`+0x28`, `FUN_142d94df0`->`+0x24`,
bool->`+0x20`), so nothing is swapped; the `u32` reader is `FUN_14087a3c0` and the reader
head is `FUN_14150e670`. Two extra calls in both halves
(`FUN_141626440`/`FUN_141651260`) are a local AZStd copy-construct and destroy of the
message's own `+0x20` member, not wire codec.

**It does NOT share `0xf37`'s shape.** The equip sibling `0xf37` was 45 bytes and carried a
**16-byte raw item-id block** at `+0x40` (written verbatim, no byte swap) plus its bool at
`+0x30`; the unequip sibling has **no raw block**, its bool sits at `+0x20`, and it
identifies what to remove by the three `u32` (its own slots `+0x2c`/`+0x28`/`+0x24`)
rather than by an item id. Both use the same three range validators, but unequip orders
them `FUN_142d94d20`, `FUN_142e6bae0`, `FUN_142d94df0` whereas equip ordered them
`FUN_142e6bae0`, `FUN_142d94d20`, `FUN_142d94df0`. **Evidence word: partial** - the order
and the codec come from the writer and the reader independently, but no live record has
been matched and the field meanings are unnamed. Client build `30fe6461...`. **What the
server must do:** handle inbound `0xf38` as a 29-byte body - the two `u64` BE head fields,
then three `u32` BE, then one bool byte - then remove the identified item in replicated
state, since a wrong length desynchronizes the stream.

**Live attempt, 2026-10-29 (negative on the gesture) - no `0xf38` composed.** One in-world session on build `30fe6461...` opened the inventory (hold TAB 0.6 s), located the equipped weapon slot on the doll at window `(274,233)`, and tried (a) a **double-click on the equipped weapon** and (b) a **drag from that slot to the inventory grid** at `(900,470)`. Neither produced a `0xf38` on the wire and the client sent **no typed message at all** in those windows - unlike the equip double-click, which fires `gate`/`bus`/`builder`/`writer`. (The session also corrected a coordinate: an earlier click at `(276,196)` was ~37 px high and merely closed the panel.) The unequip gesture's UI trigger is therefore **not** the equip sibling's double-click and is still unidentified; evidence word stays **partial**. Evidence: `.azoth/logs/run-20261029c-unequip-0xf38/`.
