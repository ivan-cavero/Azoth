---
id: run-20261225-normal-entry
date: 2026-12-25
title: A normal world entry from launch to visible world, with its loading states, messages and ACKs
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 47d9414f56e61f4022f4fad5a931d3b68c6deb6dcc98b83d7b784ae6733e297e
folder: .azoth/logs/runs/run-20261225-normal-entry
findings: []
---

## Question

What does a normal entry into the world look like from launch to the visible world, as a
baseline for the client stuck at the loading screen (pending-loading-stuck)?

## Setup

Private client against the local Rust server, two clean entries: A (delayed Enter at the
menu) and B (start and enter automatically). Easy Anti-Cheat absent. No memory write, no
Frida, no server change. Full times, message sizes, envelope/ACK accounting, limits and the
comparison checklist are in `.azoth/tmp/prioridad/en-vivo.md`.

## Result

- B: process created 12:56:22.567 UTC, title +22.7 s, menu +32.1 s, queue +33.3 s,
  entering world +34.5 s, registration response 12:56:57.727, `InGame` 12:56:59.142
  (+1.415 s from registration), visible world (`worlds.override.json`) 12:57:06.236
  (+7.094 s after InGame, 43.669 s after launch).
- A repeated the protocol deltas: actor succeeds +0.187 s, spawn point +0.237 s,
  LevelInfoChanged +0.337 s, Initialize +0.487 s, Loading level +0.536 s, InGame +1.314 s,
  visible world +8.402 s after registration.
- Server sent 55 plan records after the heartbeat (keepalive 17 B, heartbeat 25 B, 0x40a
  89 B, 0x1be 89 B, 0x65c 12 chunks, 0x651 17 B, 0xa4 33 B, 0x14f 25 B, 0x18a6 53 B,
  0xa4 33 B, 0x663 123 B, spawn 0x08 28 chunks, emitted state 0x08 7 chunks).
- All 55 plan records were ACKed; max 18 in flight transiently, max latency 108 ms (A) /
  104 ms (B), 0 `resent:`. During the 7.09 s loading screen after `InGame`, the client
  kept ACKing the 7-chunk periodic state stream (~52 ms, max 9/7 in flight, 0 resends).
- `RMIDispatch` could not find the GridTracking facet target once during
  `ProcessPendingReliableMsgQueue` in both entries; it did not prevent entry.

## Not tested

The stuck entry was not reproduced, so the 22 persistent in-flight records remain open.
No Frida/memory read, no stock client, no menu re-entry, no long soak.
