---
id: pending-camera-distance
title: Find the player's real position, or the camera's distance, in the input
area: replication
priority: normal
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
  The position itself is wrong, not the animation.
- First place to look: the input frames of `0x635` that are still unread
  (`finding-2026-11-09-0x635-delta-input-container`). The keys may be there too, which would
  give the direction without deriving it.

- 2026-12-24, user report: opening the inventory makes the other client see the body sink
  underground. `feet()` derives height from the camera height and pitch; if the inventory changes
  the camera offset or height, the remote body sinks with it. Reproduce with a probe of the
  player's real feet vs `camera.feet()` while the inventory is open before changing the formula.

- 2026-12-24, `run-20261224-input-timeline`: the feet now follow the player's actions, and the
  camera only tells its distance. Others see the place within 0.09 units in 95 % of the steps, 0.24
  at most, and the inventory no longer moves the body. Left: in the replay of a lunge with the
  camera held close, the place is up to 1.1 units off until the player stops. No run along a wall
  was measured live.
- 2026-12-24, `run-20261224-jump-dodge`: running back into a wall was 1.9 units off in 95 % of the
  steps, now 1.1: the wall holds the camera before the player. Still 2 units off: a player who enters
  the world beside a wall, because the held distance is taken for the one the player set. Taking only
  whole distances made it worse: a client can enter with 2.2.
