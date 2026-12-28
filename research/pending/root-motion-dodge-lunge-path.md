---
id: pending-root-motion-dodge-lunge-path
title: Make the remote feet follow root motion during dodges and melee lunges, not the camera guess
area: movement
priority: normal
state: open
blocked_by:
system: movement
sources: [research/findings/2026-12-28-input-velocity-field-and-root-motion.md, run-20261228-weapon-observer-live2, user request 2026-12-28]
---

Finished when a remote player stays within 0.1 units of the owner's feet in dodges (all
directions and load classes), melee lunges and while the camera is against a wall or the
inventory is open, with the correct sequence, in a recorded two-client run.

## Notes

- The input frame now has a named 3 x f16 velocity at element 0x100 (field.input.velocity),
  what is left of a run when an attack begins (23 of 233 moving attack frames, 0 of 481
  dodge frames in run-20261228-weapon-observer-live2). Standing attacks and all dodges move
  the owner 1.3-3.0 m with the field zero.
- Dodges: per load class the actionlist picks the fragment and scales the CAF root motion
  (Fast 1.15, Normal 1.28/1.1, Slow 1.43). Live distances: Fast ~4.0 m, Slow ~2.3-2.4 m,
  Normal ~3.5 m.
- Lunges: attack clip names per weapon are in .azoth/animations/sequences.tsv; the CAF root
  motion is the same source (chunk1+0x58; file offset 0x520 in extracted CAFs) but the
  per-attack CAF values were not read.
- 0x140 (mask bit 8) and 0x110 were not recorded by the input-timeline probe and are absent
  in all decoded payloads so far; add them only if a dodge capture shows them non-empty.

- 2026-12-28 (code and tests, **not seen live**): the server follows measured paths for dodges with a fast or normal load and for the attacks of
  greatsword, great axe and spear, and reads the velocity ([finding](../findings/2026-12-28-owner-path-in-moves.md)). Clip distance times
  the factor of the action list does not match the measured dodges.

## Left

- The attacks of every other melee weapon follow the camera. Read the whole curve of each clip, or record each attack once.
- A slow load per step, and a normal one sideways.
- A dodge back into a wall: the server has no walls and the input does not tell.

## Next measurement

Capture the raw 0x635 payload bytes of a W-held greatsword attack (3 x f16 velocity) and one
dodge with the frame memory at 0x110/0x140, plus the owner's feet in one probe; then replay
the existing dodge/lunge scenes through Body with the velocity field and per-load path and
assert 0.1 u.
