---
id: finding-2026-10-26-channel1-body-shape-tracks-ui
date: 2026-10-26
title: Channel-1 body shape tracks the UI, not the key: 283 bytes idle, 298 with a panel open
status: corrected
replaced_by:
evidence: [capture, inference]
builds: []
wires: []
functions: []
cards: []
runs: []
source: research/atlas/meanings.md:2889-2944
---

### The channel-1 body changes SHAPE with the UI, not with the key

The one structural positive. The ALC body (`0x635`,
`ActionListComponentServerFacet_ReceiveInputFromClient`) is **not a fixed layout**. Its
length and its position-marker offset take a small set of stable values that track what the
player is looking at:

| Player state | Body length | `3d 4c cc cd` at | Share in its window |
| --- | --- | --- | --- |
| idle, walking, combat, any key press | **283** | **91** | 100% of every idle window |
| inventory open | **298** | **94** | 99/99 |
| skills panel open | **298** | **94** | 100/100 |
| panel being opened (burst) | 298..370 | 94 | 22/61 |
| panel being closed (burst) | 293..323 | 91 | 60/80 |

The 15-byte growth is inserted **before** the position marker, so every absolute offset
after it shifts by 3 — and the tail stays anchored to the end of the body. That single fact
explains the trap the first pass fell into: a naive byte-by-byte map reported **133
offsets** as "different with a panel open", and they were one shifted region, not 133
fields. Any tool that compares `0x635` bodies without grouping by shape is measuring its
own misalignment.

**What the two panel segments differ in.** Comparing only bodies of the *same* width — the
only valid comparison, and the one the tool did not make at first — the two panel-open
segments (`inventory-open-idle` and `skills-open-idle`, both 298 B, 99 and 100 bodies) differ
at **14** offsets. Five of them carry a clean two-valued pattern:

| Absolute offset | From-end (298 B) | inventory open | skills open |
| --- | --- | --- | --- |
| `0x059` | `b[-209]` | `0x04` | `0x00` |
| `0x09c` | `b[-142]` | `0x04` | `0x00` |
| `0x0c8` | `b[-98]` | `0x04` | `0x00` |
| `0x0f4` | `b[-54]` | `0x04` | `0x00` |
| `0x120` | `b[-10]` | `0x04` | `0x00` |

Five offsets in lockstep is one field repeated at a stride (the gaps are 67, 44, 44, 44
bytes), not five independent fields — the same shape as the position marker's repetition. So
the reading is a **per-slot record** whose flag is `0x04` for the inventory, and the skills
panel sets `0x00` in every slot.

**This corrects the first version of this section**, which reported *two* from-end offsets
(`b[-10]`, `b[-54]`) and concluded that the skills panel had no separating offset at all.
That test compared from-end offsets across bodies of **different widths**, where an absolute
offset is a different field in each width, so it excluded `0x59`, `0x9c` and `0xc8` — the
same field, read at the wrong anchor. The equal-width comparison recovers all five. The two
originally reported offsets are two of the five, so nothing that was reported was wrong;
what was wrong was the count and the conclusion drawn from it.

Validated on two windows that are **not** part of the plan (the ad-hoc manual clicks at
20:58): 120/120 and 180/180 bodies carried `(298, 94)` with `0x04` at those offsets,
reproducing the signature independently.

Evidence word: **measured** for the shapes, the offsets and the `0x04`/`0x00` pattern;
**unknown** for what the 15 inserted bytes mean, for the field's width (one byte of a
bitfield, or an enum), and for what the other nine differing offsets are.

## Correction

The first version reported two from-end offsets (`b[-10]`, `b[-54]`) and concluded the skills panel had no separating offset; equal-width comparison recovers five offsets, so the count and that conclusion were wrong.
