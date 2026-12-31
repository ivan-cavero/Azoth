---
id: run-20261231-wall-probe-stop
date: 2026-12-31
title: wall scenario with early-stop probes did not start; client A left the server after entering the world
result: failed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: a87affb959cce3d9f42910ff33e45ce0a1367d2a1eb87fc40d24e149fbe2214b
folder: .azoth/logs/runs/run-20261231-wall-probe-stop
findings: []
---

## Question

Does `efm run wall` finish its recording probes through `input-timeline --stop-file` right after
the actions, instead of waiting for the full estimated probe duration?

## Setup

- Debug `efm` with the early-stop probe change; release probe rebuilt
  `e8e0e4aab9c615f9815b19572c356a826af565290a5bddc5b0dfff8cdb2fcdA5`; services started.
- `efm run wall --out .azoth/logs/runs/run-20261231-wall-probe-stop`.
- Output: `.azoth/logs/runs/run-20261231-wall-probe-stop/result.json`.

## Result

- Ensure took 284.0 s and failed before setup: `disconnected: Client A lost the server. Run
  `efm restart A``.
- Events: A launched, title/menu/login took 105.7 s to menu, in the world 173.6 s after launch,
  then lost the server 36.5 s later. World log closed port 27000 (A) as silent for 10 s.
- B reached the world 211.3 s after launch. No scenario actions or recording ran, so the early
  probe stop was not exercised.
- Earlier attempt in the same session had already required launching B twice; those clients and
  services were stopped when its shell timed out.

## Not tested

- Early probe stop and wall verdict; retried in `run-20261231-wall-probe-stop2`.
