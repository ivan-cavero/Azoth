---
id: finding-2026-12-24-input-position-is-the-camera
date: 2026-12-24
title: The position in the client's input 0x635 is the camera, and the height is a u16 in both 0x635 and worldPosAbs
status: current
replaced_by:
evidence: [decompile, live, capture, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033, 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x635]
functions: [0x142a44370, 0x140c9d600]
cards: [codec.alc-replicated-state, msg.action-list-receive-input-from-client]
runs: [run-20261224-camera-position, run-20261224-remote-drawn]
source: run-20261224-camera-position
---

## The rule

`0x635` carries x, y (f32) and a height (u16) after the camera yaw and pitch. That point is the
camera. The player's feet are at:

- forward = `(-sin yaw, cos yaw)`, right = `(cos yaw, sin yaw)`
- feet x, y = camera + 3.0 * cos(pitch) * forward - 0.5 * right
- feet height = camera height - 1.66 - 3.0 * sin(pitch)

The height is `value / 65535 * 1100 - 100`. `worldPosAbs`, the position in the state other
players receive, uses the same form and holds the feet.

## Correction

- 2026-12-24: 3.0 is not a constant. It is the distance the player sets with the wheel, 2 to 5, and
  1.66 is for a standing player on flat ground (`finding-2026-12-24-others-play-a-player-late`).
  The speed check now takes the feet.

## Measured

- Live: a still player at (9350.184, 2773.256, 87.59) and seven camera angles. The rule gives the
  same feet within 0.02 units for all seven.
- Live: sending the camera as the feet put the other player's body about 1.6 units too high and
  3 units off. With the rule, A holds B's body within 0.04 units of where B holds itself.
- Capture: the height `0x2a84` in `0x8a_T0x8_R.bin` is 82.69; the client put that body at 82.73.

## Read in the pseudocode only

- `0x142a44370` reads `worldPosAbs`: two f32, then a quantized height with the range -100..1000.

## Inferred

- `worldPosRel` is one byte per axis added to `worldPosAbs`, 127 being zero and one step about
  2/127 of a unit. One live body fits it. The server now sends 127 on every axis.

## Not known

- The distance while aiming, with a wall behind the player, crouched or mounted. The offset was
  measured only for the normal camera on a standing player.
- The server's speed and teleport check still measures the camera point, so turning the camera
  counts as movement: see `pending-movement-check-uses-camera`.
