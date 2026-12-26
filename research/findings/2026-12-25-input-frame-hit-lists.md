---
id: finding-2026-12-25-input-frame-hit-lists
date: 2026-12-25
title: The three lists of hits inside an input frame, and the second one is a shot
status: current
replaced_by:
evidence: [decompile, live, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x635]
functions: [0x142a26320, 0x142a26d30, 0x142a1b2b0, 0x142a1b070, 0x142a1ae00]
cards: []
runs: [run-20261225-weapon-animations]
source: subagent everfall-internals, read-only
---

## What it means

A client that shoots tells the server where its projectile starts and where it goes, inside its own
input. The server read these lists as empty and stopped at the first shot.

## Measured

Each list is a count (prefix varint) and then its own entries, before the count of the next list.
No entry is coded against the one before it. Numbers are big-endian; `raw16` is 16 bytes.

| List | Bytes per entry | Members in order | Decoder |
| --- | --- | --- | --- |
| 1 | 104 | f32 x3, f32 x3, raw16, u64, u64, raw16, u64, u64, u32 x4 | `0x142a1b2b0` |
| 2 | 192 | f32 x3 four times, raw16, u32, raw16, u64, raw16, u64, u64, raw16, u64 x3, f32 x3, u32 x3, u8 x4 | `0x142a1b070` |
| 3 | 96 | u32, raw16, u64, raw16, u64, u64, f32 x3 three times | `0x142a1ae00` |

One body of 560 bytes with one entry in list 2 reads to its last byte. Its first three floats are a
place in the world, the next three a direction of length one, and one id is the shooter's actor.
With these sizes in `input_frame.rs`, the server read every input of two more rounds, with attacks of
the void gauntlet and the life staff.

## Inferred

List 2 is a shot: its encoder `0x142a29470` also writes `FireProjectile` (`0x63d`).

## Not known

What lists 1 and 3 are for, and the meaning of the other members of list 2.

## Server

The server steps over the entries and does nothing with them. Shots by the server
([server-side-shots](../pending/server-side-shots.md)) must check the start and the direction, never trust them.
