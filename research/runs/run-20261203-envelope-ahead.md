---
id: run-20261203-envelope-ahead
date: 2026-12-03
title: Does the client enter the world when data envelopes stay ahead of the client's?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: 
folder: .azoth/logs/runs/run-20261203-envelope-ahead
findings: []
---

## Question

ACKs reused the client's envelope number, so later data looked like a duplicate. Does `next_out = max(next_out, inbound + 1)` fix it?

## Setup

One private client (SHA-256 `97f17df3...`). Rust server at commit `e84731d0`, binary hash not written down. A probe counted the `0x65c` and `0x663` handlers.

## Result

- The client went through `WaitingForSpawnPoint` and `WaitingForPlayerSpawn` to `InGame`.
- The `0x65c` and `0x663` handlers ran once each, as with the Python server.

## Not tested

- The duplicate filter itself was not hooked: the cause is inferred, and the fix agrees with it.
- A stock client. The log also has four `State(InGame) is timeout` lines.
