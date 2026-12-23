---
id: finding-2026-10-22-walk-speed-and-heading
date: 2026-10-22
title: The 1.460 client walks at 5.39 u/s and its heading is the camera yaw plus a fixed angle per key
status: current
replaced_by:
evidence: [live, capture]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x635]
functions: []
cards: [msg.action-list-receive-input-from-client]
runs: []
source: docs/archive/odd-tasks/remeasure-1460.md, sections L3 and L4
---

## Walk speed

The median is **5.39 u/s**, from 5.21 to 5.59, over nine episodes with W, A and D. Build
1.400 was recorded at 3.83 u/s. Why they differ is not known: the build, the character or the
method. A movement limit taken from 1.400 would be wrong here.

The client sent 20.05 input records per second (2,166 in 108 s). Speed is the path length
divided by the number of intervals at that rate.

## Heading

The camera yaw stayed at -154.04 degrees while each key was held. Angles are the heading of
the movement minus the yaw.

| Key | Angle | Moving intervals at that angle |
| --- | --- | --- |
| W | +90 | 53 of 58 |
| A | +180 | 17 of 37, the rest mostly 190 to 220 |
| D | 0 | 36 of 38 |
| S | +270 | Predicted, not measured: the character did not walk |

So forward is `(-sin(yaw), cos(yaw))`. The first W walk moved 15.77 u forward and 0.17 u
sideways.

## State stream

The Python world sent the player and world records once per second, and the client still
reached `InGame`. Whether a faster player record is needed for the connection warning was not
settled.

## Two mistakes to avoid when reading a log

- That log's timestamps had a resolution of one second. Dividing by them gave a false
  8.5 u/s.
- Two clients in one log, read as one, look like a character jumping 7.071 u back and forth.
  Separate the records by `peer` first.

## Not tested

Sprinting, mounts, and walking backward.

The scripts that measured this were deleted on 2026-12-23. They are in git:
`git show 709b46af:scripts/measure/<name>.py`, with `measure-walk`, `measure-episodes`,
`measure-angle-frame`, `measure-position-field` and `measure-world-log`.
