---
id: pending-camera-distance
title: Find the player's real position, or the camera's distance, in the input
area: replication
priority: normal
state: open
blocked_by:
system:
sources: [run-20261224-remote-run, finding-2026-12-24-input-position-is-the-camera, finding-2026-12-26-camera-input-local-evidence, finding-2026-12-26-delta-frame-fields-camera-only, run-20261228-final-live, user request 2026-12-28]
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

- 2026-12-26, local evidence check (`finding-2026-12-26-camera-input-local-evidence`): the
  logged `0x635` payloads of `run-20261224-camera-position` contain no literal feet x/y/z or
  feet height in 119 payload records (peer 27000: 55 records/50 marker bodies; peer 27001:
  64/59); the seven stationary rows are peer 27000 only. The client's `0x140c9d600` local
  object is stable at (9350.1836, 2773.2563, 87.5899) across r0..r6. Absence of literal bytes
  did not rule out encoded fields. The frame analysis below resolves the baseline.
  Next: capture per peer with `0x635` and `0x140c9d600` against a wall and with inventory open.

- 2026-12-26, delta-frame decode (`finding-2026-12-26-delta-frame-fields-camera-only`): all 119 logged `0x635` payloads parse with the measured 0x490-element writer/reader (mask + fields): 55 peer 27000, 64 peer 27001, 109 marker bodies, 575 frames, 109/109 newest x/y/yaw/pitch match the verbose lines. In the seven stationary camera rows only the camera yaw/pitch, x/y and height move; fixed fields are flags 0x020404f0, 0x08=15, 0x0c=1, 0x2c=167 (0.02548), axes 128/128/128/128, 0x35c=1, 0x470=1, 19 action words toggling bits. Walking changes x/y, 0x2c (254..335) and the action words; the rest is identical. The 0x110 subobject is empty (0x03) in every frame, the three vectors are empty, and mask bit8 (0x140) never appears, so no feet position or boom distance is in the observed wire fields; untouched fields remain possible. The existing "movement buffer" is the x/y of the five delta frames, not a separate track. Still no wall/inventory capture; do not change `CameraToFeet`.

- 2026-12-28 (code and tests, **not seen live**): the server knows how far each step goes and takes the camera distance from that
  ([finding](../findings/2026-12-28-owner-path-in-moves.md)). In 253 replayed scenes a standing player is over 0.5 m off at most 0.4 % of the
  time. Left: three scenes in which a wall holds the camera to one side, up to 0.65 m.
