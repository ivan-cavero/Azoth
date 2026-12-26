---
id: finding-2026-12-26-camera-input-local-evidence
date: 2026-12-26
title: The logged 0x635 payloads contain no literal feet position; separate the two peers and read the frames before changing the camera rule
status: current
replaced_by:
evidence: [capture, decompile, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033, 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x635]
functions: [0x142a26320, 0x142a29250, 0x140c9d600]
cards: [msg.action-list-receive-input-from-client]
runs: [run-20261224-camera-position]
source: run-20261224-camera-position
---

## What was checked

Local replay of `run-20261224-camera-position/world.log` and `r0..r6.json`, with no live test.

- The log contains two peers: `127.0.0.1:27000` (actor `00112233445566778899aabbccddeeff`) and
  `127.0.0.1:27001` (actor `0a1b2c3d4e5f60718293a4b5c6d7e8f9`). It has 119 `input: payload`
  records (55 for peer 27000, 64 for peer 27001); 50 and 59 bodies carry the `3d4ccccd` marker.
  The verbose input lines are 5,286 and 4,277. The seven stationary camera rows of
  `finding-2026-12-24-input-position-is-the-camera` occur only on peer 27000: verbose samples
  1,345 + 149 + 147 + 145 + 146 + 147 + 144 = 2,223. Filter by peer; mixing the two gives a
  misleading stream.
- In `r0..r6.json`, `call-values 0x140c9d600` has an object with fields `4bc/4cc/4dc` = BE f32
  (9350.1836, 2773.2563, 87.5899) in all seven files (calls 245, 245, 265, 265, 265, 265, 265).
  In r2..r6 the highest-call object (345 calls, 9350.0, 2780.0, 87.6118) is a different object;
  identify the local player by the stable coordinate, not by call count.
- Literal scan of all 119 payload records (full payload and body after the 28-byte prefix) for
  the exact BE f32 feet bytes `461218bc`, `452d541a`, `42af2e04` and the u16 height `0x2ba8`
  (11,176): 0 hits. The camera block still matches the camera rows (marker+4 yaw, +8 pitch,
  +12 x, +16 y, +20 height).

## Limits

- This does not show that no encoded field carries the feet or the camera distance. The frames
  are delta-encoded and opaque: `FUN_142a26320` writes the 3-byte presence mask and fields,
  `FUN_142a29250` (called at `0x142a264ae`) serializes a sub-vector, and the delta reference
  baseline is unread. Relative, quantized or delta-encoded fields and keys remain possible.
- No measured field for the camera boom/collision distance or player feet is recorded in the
  input. `CameraToFeet` still assumes the normal 3.0/0.5/1.66 camera.
- No local run with a wall, another body or the inventory open exists; only the user report in
  `pending-camera-distance`.

## Server consequence

`0x635` is C2S, client-owned, roughly 20 Hz and fire-and-forget. The server currently derives feet
with a fixed camera offset, which is wrong when the camera is close to a wall or the inventory
changes the camera. A correct server must not take the camera point as the feet and must keep the
feet invariant when the camera moves; it needs a measured distance/feet field or input keys and
simulation. The regression is a stationary player with the camera close to a wall and the
inventory open: the server's feet must stay within 0.1 u of the client's `0x140c9d600` reading.
Not run in this phase. Blocks `pending-camera-distance`.
