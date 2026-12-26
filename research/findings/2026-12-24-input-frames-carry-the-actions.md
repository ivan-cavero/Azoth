---
id: finding-2026-12-24-input-frames-carry-the-actions
date: 2026-12-24
title: Each 0x635 input frame carries the player's actions as bits, with the camera, and every frame can be read
status: current
replaced_by:
evidence: [decompile, live, capture]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033, 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x635]
functions: [0x142a26320, 0x142a26340]
cards: [msg.action-list-receive-input-from-client]
runs: [run-20261224-input-timeline]
source: run-20261224-input-timeline
---

## The layout

A body is a 16-byte head, a run of members without a known meaning, a count, and up to five
frames, newest first. A frame has a 3-byte mask, a u16 step number, options, up to 19 words of
action bits, axes, camera yaw and pitch, and the camera's place. It carries what differs from the
frame before it **in the same message**; the first frame, what differs from zero. So no
earlier message is needed. `server/crates/everfall-wire/src/input_frame.rs` has every member.

## Measured

- 1992 of 1992 different payloads of two clients were read to the last byte.
- One step lasts 50 ms. A message repeats the steps of the ones before it.
- Bits found by pressing one key at a time:

| Action | Bit | Kind |
| --- | --- | --- |
| Forward, back, left, right | 542, 250, 288, 540 | held |
| Attack pressed, attack held | 168, 191 | press, held |
| Block | 126 | held |
| Crouch, inventory | 56, 371 | press, toggles |
| Draw or sheathe | 428 | press |
| First weapon, second weapon | 456, 205 | press |
| Wheel in, wheel out | 237, 219 | press |

- The owner's body changes its animation one step after the bit does.
- The bytes an open panel adds are the option members of the frames, not a block of their own.

## What it changes in the server

The animation others see comes from these bits, through tables measured on the owner's body
(`server/crates/everfall-world/src/animation.rs`). In a replay of about 3,500 steps at least
96 % of the steps of each scene play the owner's sequence.

## Not known

- The head, the options and the unnamed bits. Three lists that look like hits were always empty;
  the server refuses a frame that fills one and logs `input-frames unread`.
- Jump and dodge bits, and the sequences of other weapons.
