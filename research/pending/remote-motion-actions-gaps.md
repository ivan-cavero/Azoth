---
id: pending-remote-motion-actions-gaps
title: Remote players show wrong gait, drift vertically, flicker, and miss attacks and dodges
area: replication
priority: next
state: open
blocked_by:
system:
sources: [finding-2026-12-24-slayer-state-chooses-the-motion, pending-camera-distance, pending-players-see-each-other]
---

Finished when, with two clients side by side and the camera normal, every player's body matches its
local animation and stays on the ground for standing, slow walk, run, strafe, stop, jump, dodge and
attack, with no visible flicker or vertical drift, measured by a recorded run and pictures.

## Reported by the user, 2026-12-24 (live two clients)

- Attacks are not synchronised. The other client keeps the old pose; the server sees an attack as
  movement and emits steps/run.
- Moving slowly: the remote body runs instead of walking.
- Small steps: the remote body plays a run start/stop or hops without the local player really
  moving that way.
- Fast movement around: the remote body is not glued to the ground; it goes up and down, and with
  continued movement can climb upwards.
- Position flickers: the remote body sometimes recalculates/jumps position.
- Dodge/rolls are not reproduced.

## Likely causes to measure before changing

- `gait.rs` derives the animation only from distance between camera-derived feet and fixed 0.25 u
  steps / time thresholds. It cannot tell slow walk from run, a small step from a run, or an attack
  from moving. It needs the client's own movement mode/action state or keys from the input, not
  only deltas.
- Attacks, dodges and many actions live in other Slayer layers or ActionList state; layer 0 may
  stay Idle/Run. Measure the local body's four layers and frames for attack, dodge, slow walk and
  run, then carry what changes.
- Vertical bob/drift: remote height comes from `camera.feet()` (camera height minus 1.66 minus
  pitch), not from the ground/terrain or the player's real height. When moving or looking the
  camera, the derived height changes and the body sinks or climbs. Need real feet height and terrain
  snap, or the client's own state.
- Flicker/jumps: posição from camera collision/distance and the 250 ms refresh/coalescing; see
  pending-camera-distance.
- Order: first make position and height correct (camera-distance/ground), then gait modes from the
  real client state, then attacks/dodges from the remaining layers; record every run also when the
  result is negative.
