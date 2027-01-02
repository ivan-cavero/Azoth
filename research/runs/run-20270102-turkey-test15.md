---
id: run-20270102-turkey-test15
date: 2027-01-02
title: Death sets the turkey to the r_Death pose, then Dead loop, and reset stands
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: ed178f2d38939064f91591622cddf5d634ddfbee3dcde9d6fe1599ba76b0df4d
folder: .azoth/logs/runs/run-20270102-turkey-test15
findings: [finding-2027-01-02-turkey-death-pose]
---

## Question

Can the turkey's death pose be played by its ALC full-body pose sequence, and does the server switch
to it on death and restore the standing pose on reset?

## Setup

- Added a temporary `efm creature pose STATE SEQUENCE` control to test raw ALC full-body states and
  sequences on the live test creature.
- Extracted the creature slice, `turkey.grid`, `BaseAI_Death.actionlist`, the critter
  controllerdefs and `turkey_anims.adb`; the fragment list gives `r_Death` index 3 and `Dead`
  index 5.
- Client A entered, faced the turkey at the origin with the camera centered from the probe, and
  captured `pose3-30-3.png` (sequence 3), `pose3-30-5.png` (sequence 5) and `pose3-30-1080.png`
  (standing).

## Result

- Sequence 3 with full-body state 30 collapses the turkey to the ground (tail flat, body low);
  sequence 5 holds the dead loop; sequence 1080/4/0 stay standing.
- `damage 100` triggers the death pose path (`death-just*.png`, blue death VFX visible); after
  the one-shot the pose moves to the Dead loop. Reset returns the turkey standing with full health
  at the origin.
- Server tests cover death pose selection, the 1.2 s Dead transition and reset.

## Not tested

- A clean second-client capture of the death pose; automatic respawn timer.
