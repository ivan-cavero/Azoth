---
id: pending-local-player-state
title: Build the local player's state from the simulation
area: replication
priority: normal
state: open
blocked_by:
system:
sources: [research/docs/AFTER-INGAME.md:77]
---

Finished when the 0x08 stream no longer uses captured variants.

## Notes

- The 0x08 stream runs at 4 Hz by rotating four captured record-1 variants. The plan wants it authored every tick from everfall-sim. State when collected: ladder.rs still rotates captured variants 0x98/0x9a/0x9c/0x9e; only trackedObjectives is replaced. (`research/docs/AFTER-INGAME.md:77`)
