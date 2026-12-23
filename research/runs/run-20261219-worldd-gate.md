---
id: run-20261219-worldd-gate
date: 2026-12-19
title: Does the client enter and stay in the world with everfall-worldd?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: f8775660d754f24ded8362edb1979ab49a92db84c0e6a4ab445b3996a4865ec4
folder: .azoth/logs/runs/run-20261219-worldd-gate
findings: []
---

## Question

Does the restructured server (one session per peer, fixed 20 ms tick) still take the client into the world?

## Setup

One private client (SHA-256 `97f17df3...`). `everfall-worldd` on 127.0.0.1:9000 with six objective ids and a 70-record ladder.

## Result

- One connection, one registration answered, 2,370 ladder and stream sends.
- The client logged `WaitingForPlayerSpawn -> InGame` and `player spawn succeeds`. World and HUD were visible.
- No closes, panics or decode errors on the server. No unmarshal errors in the client.
- One known `RMIDispatch GridTracking` error before the spawn.

## Not tested

- A stock client.
- `private-run.py` reports a failure here: it looks for a `Slice:` line that this build does not write.

## Photos

- shot-worldd.small.jpg: World and HUD rendered
