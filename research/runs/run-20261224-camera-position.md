---
id: run-20261224-camera-position
date: 2026-12-24
title: Does the position the client sends change when only the camera turns?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: 1438437664ff6e7d3b4d7af07a183ee1529f702e6868829412fbc7a807a51cab
folder: .azoth/logs/runs/run-20261224-camera-position
findings: [finding-2026-12-24-input-position-is-the-camera]
---

## Question

Another player's body was drawn too high and to one side. Is the point in `0x635` the player or
the camera?

## Setup

Client A, private copy `97f17df3...`, standing still. `efm look` turned the camera six times.
After each, `call-values 0x140c9d600` read the player's own position from memory, and the world
log gave the point the client had sent.

## Result

The player stayed at (9350.184, 2773.256, 87.59) in all seven rows. The sent point moved:

| yaw | pitch | x | y | height |
| --- | --- | --- | --- | --- |
| -2.6885 | 0 | 9348.4209 | 2775.7349 | 89.250 |
| -2.9503 | 0 | 9349.1221 | 2776.1067 | 89.250 |
| 3.0711 | 0 | 9349.8955 | 2776.2839 | 89.250 |
| 2.8094 | 0 | 9350.6895 | 2776.2554 | 89.250 |
| 2.8094 | 0.1309 | 9350.6807 | 2776.2312 | 89.636 |
| 2.8094 | -0.1309 | 9350.6807 | 2776.2312 | 88.847 |
| 2.5476 | 0 | 9351.4482 | 2776.0222 | 89.250 |

A test kept these rows until `server/crates/everfall-world/src/body.rs` replaced the fixed distance.

## Not tested

- Aiming, crouching, a mount, or a wall behind the player.
