---
id: pending-camera-distance
title: Find the player's real position, or the camera's distance, in the input
area: replication
priority: next
state: open
blocked_by:
system:
sources: [run-20261224-remote-run, finding-2026-12-24-input-position-is-the-camera]
---

Finished when a player who runs with the camera close to a wall or another body stays within
0.1 units of the right place for others, and shows no wrong animation.

## Notes

- 2026-12-24: `CameraToFeet` assumes 3 units between the camera and the player. In
  `run-20261224-remote-run` the derived place jumped 2.5 units, and the runner showed a `Strafe`.
  Do not hide it with another limit in `gait.rs`: the position itself is wrong.
- First place to look: the input frames of `0x635` that are still unread
  (`finding-2026-11-09-0x635-delta-input-container`). The keys may be there too, which would
  give the direction without deriving it.

- 2026-12-24, user report: opening the inventory makes the other client see the body sink
  underground. `feet()` derives height from the camera height and pitch; if the inventory changes
  the camera offset or height, the remote body sinks with it. Reproduce with a probe of the
  player's real feet vs `camera.feet()` while the inventory is open before changing the formula.
