---
id: pending-movement-check-uses-camera
title: Check the player's feet and not the camera in the movement policy
area: server-core
priority: next
state: open
blocked_by:
system:
sources: [finding-2026-12-24-input-position-is-the-camera]
---

Finished when turning the camera does not count as movement in `PeerMovement`, with a test.

## Notes

- 2026-12-24: `0x635` carries the camera. A half turn on the spot moves that point about 6 units,
  so a fast turn can look like speed or a teleport, and the accepted position is 3 units off.
  `CameraToFeet` in `server/crates/everfall-world/src/camera.rs` already gives the feet; today only
  the state sent to other players uses it.
