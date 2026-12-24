---
id: run-20261224-remote-drawn
date: 2026-12-24
title: Does one client draw the other player, in the right place, with no memory writes?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: 450b9ce668f393ebf0f234a2acd41d8b0c50a16bf38517be6c00091b37e94ca7
folder: .azoth/logs/runs/run-20261224-remote-drawn
findings: [finding-2026-12-24-input-position-is-the-camera, finding-2026-12-24-remote-state-clock]
---

## Question

The server now sends a real height and the player's feet instead of the camera. Is the body drawn,
and does it stand where the other client thinks it stands?

## Setup

Clients A and B, private copy `97f17df3...`, no memory writes. B jumps, then walks with W while A
takes pictures. `call-values 0x140c9d600` read each body's position in both clients.

## Result

- **A draws a body for B** (`g1-still.png` to `g4-after.png`), in another place in each picture of
  the walk. Its gear, name and level are those of the captured template, not B's
  (`run-20261224-remote-walk`).
- Position of B, in units:

| Moment | B in A | B in itself |
| --- | --- | --- |
| before the walk | 9342.327 2780.011 87.580 | 9342.335 2780.019 87.603 |
| after the walk | 9347.153 2770.086 87.530 | 9347.161 2770.094 87.562 |
| after B turns its camera | 9347.152 2770.086 87.530 | 9347.161 2770.094 87.562 |

- In the run before it, `run-20261224-remote-height` (height sent, camera not corrected), the
  ready byte `CCCharInstance+0xd50` of the remote body was already 1 and `cf0` was 5. The body
  was drawn about 1.6 units above the ground.

## Not tested

- Whether the legs play a walk: the pictures show the body in new places, not a sequence.
- What B sees of A, in a picture. Turning B's camera does not turn B's body in A.
- Delay, jumps, running, and the direction the body faces.
