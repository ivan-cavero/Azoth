---
id: run-20261230-wall-both
date: 2026-12-31
title: wall --both-ways swaps clients and both follow wall-return back from the wall; B passes, A reports a place gap
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: a87affb959cce3d9f42910ff33e45ce0a1367d2a1eb87fc40d24e149fbe2214b
folder: .azoth/logs/runs/run-20261230-wall-both
findings: []
---

## Question

Does `efm run wall --both-ways` run both actors, and does the named `wall-return` route bring each
client back from the wall to spawn?

## Setup

- Debug `efm` and `everfall-worldd` with local edits; release gateway; services started.
- Scenario `wall.json` with steps `go A wall`, `go A spawn route=wall-return`; identity jump
  calibration and recording enabled.
- Outputs: `.azoth/logs/runs/run-20261230-wall-both/` with `a/` and `b/`.

## Result

- Ensure launched A 47.7 s and B 68.1 s in parallel; first run total 121.0 s including calibration,
  setup, go, return and 35 s probes.
- Direction A: `go A wall` 3.8 s (1 block, 1 backtrack); `go A spawn route=wall-return` 9.0 s
  (1 block, 1 jump), returned 0.45 m from spawn. Jump identity verified. Verdict FAIL delay 138 ms,
  height 0.50 m, at rest 1.37 m apart at end.
- Direction B (swapped clients and actor): `go B wall` 3.6 s; `go B spawn route=wall-return`
  4.0 s, returned 0.67 m from spawn. Jump identity verified. Verdict PASS delay 113 ms, worst
  moving 0.38 m, height 0.09 m. Second run 53.7 s with clients reused.
- Total 174.8 s; exit 1 because direction A failed the verdict. Both directions exercised the
  same route and actions.
- Services and clients closed after the run.

## Not tested

- Why A's remote copy was 1.37 m off at rest while B passed; not the route.
- Return with a route from other wall positions; ramp/actions inside `--both-ways`.
