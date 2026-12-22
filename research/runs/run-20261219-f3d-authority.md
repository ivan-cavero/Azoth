---
id: run-20261219-f3d-authority
date: 2026-12-19
title: Does the server pause and resume a player's stream after an impossible position?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: d9edce1a23d9a0a92814931fac459e8b03ca03d122bc25a08cee254bb46d315d
folder: .azoth/logs/runs/run-20261219-f3d-authority
findings: []
---

## Question

When a client claims a position it cannot have reached, does the server hold it, freeze
its state stream, and resume once the claims are plausible again?

## Setup

One private client (DTLS and world patches, SHA-256 `97f17df3...`), `everfall-worldd`
with `EVERFALL_INPUT_VERBOSE=1` and `EVERFALL_MOVEMENT_FORCE_FILE`, 70-record ladder.

## Result

| Step | Measured |
| --- | --- |
| Control, W held 4.5 s | moved 22.9939 u, 1001 samples adopted, 0 violations |
| Position forced for 609 ms | held at once, 84.775 u away from the server's position |
| 5 implausible claims | stream frozen, 0.514 s without record-1 chunks |
| 3 plausible claims | stream resumed, 12 violations in total, no disconnect |

## Not tested

- A stock client, or a client that really cheats: the position was forced on the server.
- Other players or entities.
- Free walking after recovery: the character was wedged on scenery and moved about 0.065 u.

## Photos

- shot-control-before.small.jpg: Before the control walk
- shot-control-during.small.jpg: During the control walk
- shot-control-after.small.jpg: After the control walk, 22.99 u away
- shot-frozen.small.jpg: Inside the frozen window
- shot-resumed.small.jpg: After the stream resumed
