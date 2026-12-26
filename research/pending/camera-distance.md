---
id: pending-camera-distance
title: Find the player's real position, or the camera's distance, in the input
area: replication
priority: next
state: open
blocked_by:
system:
sources: [run-20261224-remote-run, finding-2026-12-24-input-position-is-the-camera, finding-2026-12-26-camera-input-local-evidence, finding-2026-12-26-delta-frame-fields-camera-only]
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

- 2026-12-26, local evidence check (`finding-2026-12-26-camera-input-local-evidence`): the
  logged `0x635` payloads of `run-20261224-camera-position` contain no literal feet x/y/z or
  feet height in 119 payload records (peer 27000: 55 records/50 marker bodies; peer 27001:
  64/59); the seven stationary rows are peer 27000 only. The client's `0x140c9d600` local
  object is stable at (9350.1836, 2773.2563, 87.5899) across r0..r6. Absence of literal bytes
  does not rule out encoded fields: the delta frames are opaque (`FUN_142a26320`/`0x142a29250`),
  the reference baseline is unread, and no wall/inventory capture exists. Blocker: read the
  frame fields and delta baseline, then capture per peer with `0x635` and `0x140c9d600` while
  the camera is against a wall and while the inventory is open; do not change `CameraToFeet` yet.

- 2026-12-26, delta-frame decode (`finding-2026-12-26-delta-frame-fields-camera-only`): all 119 logged `0x635` payloads parse with the measured 0x490-element writer/reader (mask + fields): 55 peer 27000, 64 peer 27001, 109 marker bodies, 575 frames, 109/109 newest x/y/yaw/pitch match the verbose lines. In the seven stationary camera rows only the camera yaw/pitch, x/y and height move; fixed fields are flags 0x020404f0, 0x08=15, 0x0c=1, 0x2c=167 (0.02548), axes 128/128/128/128, 0x35c=1, 0x470=1, 19 action words toggling bits. Walking changes x/y, 0x2c (254..335) and the action words; the rest is identical. The 0x110 subobject is empty (0x03) in every frame, the three vectors are empty, and mask bit8 (0x140) never appears, so no feet position or boom distance is in the observed wire fields; untouched fields remain possible. The existing "movement buffer" is the x/y of the five delta frames, not a separate track. Still no wall/inventory capture; do not change `CameraToFeet`.
