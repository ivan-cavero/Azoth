---
id: run-20261224-remote-run
date: 2026-12-24
title: Does the other player run when the server sends the pose it derives?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: dd631e4703510e8d1e7b474f904e51f53f3a5d04e190bd1dc72ccb098d9a75f1
folder: .azoth/logs/runs/run-20261224-remote-run
findings: [finding-2026-12-24-slayer-state-chooses-the-motion]
---

## Question

The server derives an animation and a heading from how B moves, and sends them to A. Does B's
body run in A? A body that slides while standing would refute it.

## Setup

Clients A and B, private copy `97f17df3...`, no memory writes. Keys were held in B. In A,
`everfall-probe call-values 0x14608b2b0 --every 60` read B's body, and `efm capture` took pictures.
The first part ran on server `5ed7f800...`, the second on the one above, with a steadier gait.

## Result

- **B runs in A.** `near.png`, pictures 4, 6 and 7: full strides, turned towards where it goes.
- B's body in A went through start, run, stop and stand, in the order and with the lengths of the
  local player (`run-20261224-local-pose-timeline`). `tl-A.json` is the last reading.
- S played `Strafe`, its stop, and stand, on the first server.
- On the first server a sideways run changed animation six times in a second: each short step was
  read alone, and a gap of 150 ms counted as a stop. The second one reads steps of 0.25 units.
- **Still wrong:** two of three sideways runs on the second server showed a `Strafe` in the middle.
  B's derived place jumped 2.5 units between two reports (`moves.txt`), nearly along the camera's
  heading. The server assumes a camera always 3 units behind the player, so a camera that comes
  closer looks like a player who moves (inferred: the camera's distance was not read).

## Not tested

- Jumping, walking slowly, dodging, weapons, and turning in place.
- A video: pictures show strides, not how smooth they are.
- How the head follows the camera.
