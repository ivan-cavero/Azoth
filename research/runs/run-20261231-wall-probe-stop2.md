---
id: run-20261231-wall-probe-stop2
date: 2026-12-31
title: wall scenario passes with early-stop recording probes; auto identity fallback used
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: a87affb959cce3d9f42910ff33e45ce0a1367d2a1eb87fc40d24e149fbe2214b
folder: .azoth/logs/runs/run-20261231-wall-probe-stop2
findings: []
---

## Question

Does `efm run wall` pass with recording probes stopping through `input-timeline --stop-file` as
soon as the scenario actions finish, instead of waiting for the full estimated probe time?

## Setup

- Debug `efm` with the place-reload wait and early-stop probe changes; services running;
  release probe rebuilt `e8e0e4aab9c615f9815b19572c356a826af565290a5bddc5b0dfff8cdb2fcdA5`.
- `efm run wall --out .azoth/logs/runs/run-20261231-wall-probe-stop2`.
- Scenario `wall.json`: jump identity calibration, setup meet at spawn, `go A wall`,
  `go A spawn route=wall-return`, pictures, recording and verdict.
- Output folder: `.azoth/logs/runs/run-20261231-wall-probe-stop2/`.

## Result

- Ensure launched both clients: A 226.4 s, B 229.2 s (B retried twice); setup meet ok at 2.99 m.
- Actions total 12.0 s: `go A wall` 3.8 s (7 steps, ended 0.03 m from wall), `wait 500`,
  `picture at-wall` 264 ms, `go A spawn route=wall-return` 6.7 s (1 block, 1 detour, ended
  0.50 m from spawn), `wait 400`, `picture back` 348 ms.
- Probes recorded 267 actor frames / 266 watcher frames over 13.3 s; stop files were written at
  action end, and each probe exited about 3 s later after orderly Frida shutdown.
- Jump calibration did not confirm identity on its two attempts (auto fallback used:
  median off 0.41 m, ok true). Not known whether the 1.6 s post-jump stop window contributed;
  `verify_jump` also requires a unique jumping body on both clients.
- Verdict PASS: delay 142 ms; worst moving 2.43 m, height 0.35 m; result `ok: true`.
- Scenario run 266.1 s including ensure; the action/probe part was ~37 s including two calibration
  attempts, versus earlier full-length probe waits (~54 s scenario after reuse).
- Pictures `at-wall.png` and `back.png` saved in the run folder.

## Not tested

- A clean jump-verified identity with the shortened calibration stop window.
- Early-stop probe behavior when a probe fails to start or a client reloads mid-recording.
- Retrying the same output folder with stale stop files.
