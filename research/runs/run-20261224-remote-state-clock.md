---
id: run-20261224-remote-state-clock
date: 2026-12-24
title: Does a remote body start to animate when its states carry a fresh id and the client's own time?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: d0b3c1ddfa8496695ef7e5ee11c9985ddd266f47375c04bc0ff20480b8608cea
folder: .azoth/logs/runs/run-20261224-remote-state-clock
findings: [finding-2026-12-24-remote-state-clock]
---

## Question

The server repeated one captured id and time in every remote state. If it writes an id that
advances by one and the observer's own clock, does the client apply the states?

## Setup

Clients A and B, private copy `97f17df3...`, no memory patches. The server repeats the state of
a still actor every 250 ms. W for 1.5 s in B, then `call-values` and `watch-write` in A and B.

## Result

- Stale path `0x144873260`: 0 calls in 4 s (before: 40 in 2 s).
- Remote state in A: id 35150, applied id 35149, gap 0.
- Remote `helper+0x240`: 5 writes caught in each client, value 420 in A and 546 in B
  (before: 0 writes, value 2).
- **The body is still not drawn.** `cf0=0x2005` in both clients, and `a.png` does not show B.
  The ready byte `+0xd50` is 0 and `0x146e62ec0` did not run for it in 3 s.

## Not tested

- Whether the remote walk looks right: the body is hidden.
- What happens when `0x14f` is lost and sent again.
