---
id: run-20261230-scenario-wall6
date: 2026-12-30
title: efm run wall reaches the recorded wall, records both clients and finds a 0.94 m height gap at rest
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: a87affb959cce3d9f42910ff33e45ce0a1367d2a1eb87fc40d24e149fbe2214b
folder: .azoth/logs/runs/run-20261230-scenario-wall6
findings: []
---

## Question

Can the new declarative runner `efm run wall` ensure a pair, bring both to the wall approach, walk
A to the recorded wall, record both input timelines and write a verdict without a per-run script?

## Setup

- Debug `efm` and `everfall-worldd` from HEAD `54441033` plus local edits; release gateway;
  debug `efm` from `platform/client-manager/target/debug/efm.exe`.
- `efm services start`; Easy Anti-Cheat was not running. Pair A/B was left in the world from the
  previous arsenal smoke for the last run; earlier runs started it through `efm ensure`.
- Scenario `platform/client-manager/scenarios/wall.json`; place `wall-approach` in
  `platform/client-manager/places.json`. Recording through `everfall-probe input-timeline`.
- The probe release was built with `BINDGEN_EXTRA_CLANG_ARGS` pointing at the MSVC and Windows SDK
  headers because the MinGW clang on PATH gave frida-sys a different enum type.
- Main output: `.azoth/logs/runs/run-20261230-scenario-wall6/`; earlier attempts are in
  `run-20261230-scenario-wall` to `-wall5` and their `.out` files.

## Result

- Earlier runs: `run wall` on `wall2` took 49.9 s with clients already in the world, auto-identified
  A and gave `PASS delay 117 ms`, but both `go` steps failed (the wall walk moved along the wall to
  4.05 m away; the return timed out). After changing `go` progress to require getting closer to the
  target, `wall6` reached the wall in 3.4 s (6 steps, `inside_hint=true`) and took `at-wall.png`.
- `wall6` took 25.4 s from already-running clients: setup meet 0.6 s, go 3.4 s, wait 0.5 s, picture
  0.3 s, recording/verdict the rest. `efm run` wrote `result.json`, `actor.json`, `watcher.json`,
  `steps.csv`, `identity.json` and `verdict.txt`.
- Auto identity chose the busiest body of each recording and the watcher's nearest other body
  (median off 0.21 m, `ok=true`); this is a heuristic, not a jump-verified identity.
- Verdict: `FAIL delay 104 ms; worst moving 0.62 m, height 0.98 m` and at rest at 5077 ms owner
  height 87.66 m, other 88.60 m, 0.94 m apart. The wall place has a structure height our server
  does not know; the runner reported it without a bespoke `place.js`.
- `ensure` ran A and B in parallel: A 55.8 s, B 76.6 s in the first run (the launch lock still
  serializes starts), both in the world; reuse took 34/25 ms. The `wall` return step was removed
  from the scenario because it timed out against the wall geometry; `go` still has no route around
  a sliding wall.
- Services and clients closed after the run (`close A`, `close B`, `services stop`).

## Not tested

- Jump-verified identity; auto identity may pick a wrong body when both players act similarly.
- `go` around corners or back from a wall; vision jump/detour/backtrack recovery live.
- `--both-ways`, wear/weapon steps live and scenarios with more than a `go`/picture.
- Ramp scenario.
