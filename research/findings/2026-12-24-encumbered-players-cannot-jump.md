---
id: finding-2026-12-24-encumbered-players-cannot-jump
date: 2026-12-24
title: The spawn backpack was too heavy, so the client refused to jump and to dodge
status: current
replaced_by:
evidence: [live, static-data, capture, inference]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x8]
functions: [0x1448dec40]
cards: []
runs: [run-20261224-jump-dodge]
source: run-20261224-jump-dodge
---

## The cause

- The game's `playeractions_dodge.actionlist` and `playeractions_traversal.actionlist` ask for
  `Not IfEncumbered` before `Dodge` and `Jump`.
- The spawn baseline copies a captured player with 341 stacks. The HUD said 136 % of the weight.
- Without the 211 stacks that have a durability, the same client jumps 1.17 u high and dodges 3.5 u.
  Nothing else changed between the two runs.
- The client adds up the weight by itself from the stacks the server sends.

## The backpack in the spawn baseline

Fragment 22 (key 61, type 1755, `ContainerComponentReplicatedState`), offsets from `00 01 08`:

| Offset | What |
| --- | --- |
| 11 | length of all that follows, three-byte prefix varint |
| 12,553 | number of stacks, two-byte prefix varint |
| 12,555 | the stacks |

A stack is: u32 big-endian, u32 big-endian, nine prefix varints, 16 bytes, 12 zero bytes.

- Measured: this reads 341 stacks, and the second varint goes up by one 340 times out of 340.
- Inferred: the first u32 stands for the quantity (it grows by 62,758 per item, encoded), the second
  is the item's name hash, the first varint is the durability (0, 375, 500, 750, 2000 or 3000), the
  next is a serial number, seven are perks, and the 16 bytes are the item's GUID.

## What the server does

`server/crates/everfall-world/src/backpack.rs` leaves out the stacks with a durability after the
identity is sealed. `PostV3Ladder::lighten_backpack` asks for it, so the tests still compare the
captured baseline byte by byte.

## Not known

The weight of each item, and what else the client reads from a stack.
