---
id: finding-2026-12-24-backpack-and-equip-request
date: 2026-12-24
title: The backpack holds the same item record as the paperdoll, and the equip request names place, slot and item
status: current
replaced_by:
evidence: [capture, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x8, 0xf37, 0xf38]
functions: []
cards: [codec.worn-item, codec.worn-item-list, msg.server-equip-item]
runs: []
source: research/fixtures/wire/wire-bodies.json, wire 8 and wire 0xf37, parsed 2026-12-24
---

## The backpack (measured)

Fragment key 61, type 1755, `ContainerComponentReplicatedState`, 17,173 bytes in the spawn baseline:

| Bytes | What |
| --- | --- |
| `01` | group mask |
| `15` | member mask: members 0, 2 and 4 |
| member 0 | `00 01 06`, the count (341), then that many item records. The list of `codec.worn-item-list` |
| member 2 | u32 big-endian, 10,395 |
| member 4 | one byte, 0 |

This corrects [the earlier reading](2026-12-24-encumbered-players-cannot-jump.md): there is no name hash and no
separate quantity. Both are one packed u64, as in a worn item.

- The number after the item in `packed` (`q % 502`), -1 for all worn items, is **the place in the backpack**: it is
  0 to 340 for the 341 stacks, in order, 341 of 341.
- The maximum durability in `packed` equals the durability left in 341 of 341. With 5 added to the item number the
  durability of the item table fits in 338, so this list has the numbers of the other game version too.
- All zero bytes of the record are zero in all 341. The six bits below the quantity are 17 in all.

Inferred: 10,395 is the base weight limit in tenths, 1039.5. The client shows 1239.5, 200 more, with three bags.

## The equip request, 0xf37 (measured on the four stored bodies)

| Field | Meaning | Values |
| --- | --- | --- |
| `field_c` | place in the backpack | 327, 330, 322, 288 |
| `field_d` | paperdoll slot | 24, 27, 27, 25 |
| `field_e` | quantity (inferred) | 1 |
| `item_id` | the item's instance | the same 16 bytes as the stack at that place, 4 of 4 |

The items at those places fit the slot asked for: a life staff in 24, two shields in 27, a greatsword in 25.
`field_g` is 0 in all and has no name.

0xf38, the unequip request, has the same three numbers in another order: paperdoll slot, place in the backpack
(-1 to 501), quantity. Inferred from the shared validators; no record was seen.

## For the server

- One item type serves both lists: place -1 when worn.
- An equip request is right when the instance is at the place it says, and the item goes in the slot.
