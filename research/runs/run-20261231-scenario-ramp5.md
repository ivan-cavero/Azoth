---
id: run-20261231-scenario-ramp5
date: 2026-12-31
title: ramp scenario reaches the ramp by the recorded route and runs dodge, wear and aim actions
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: a87affb959cce3d9f42910ff33e45ce0a1367d2a1eb87fc40d24e149fbe2214b
folder: .azoth/logs/runs/run-20261231-scenario-ramp5
findings: []
---

## Question

Does the declarative `ramp` scenario walk the actor along the recorded route to the ramp and run
the `dodge`, `wear` and `aim` actions without per-run scripts?

## Setup

- Debug `efm` with the scenario/guide refactor; services running; pair A/B in the world from the
  previous ramp run. Easy Anti-Cheat not running.
- `scenarios/ramp.json`: setup meet at `spawn` 3 m; `go A ramp route=ramp-walk`; `dodge A forward`;
  `wear B blunderbuss cell 1`; `aim B 700`; `dodge B back`; pictures `dodge`, `aim`, `end`;
  `record: false`.
- `ramp-walk` waypoints come from `run-20261228-final-live/scenes/ramp/actor.json`.
- Outputs: `.azoth/logs/runs/run-20261231-scenario-ramp5/`.

## Result

- Setup meet at spawn: A 1.5 s, B 8 ms; apart 3.22 m.
- `go A ramp route=ramp-walk`: 12.2 s, 27 steps, ended 0.38 m from ramp; blocked 0, jumps 0.
- `dodge A forward` 354 ms; `wear B blunderbuss 1` 3.80 s; `aim B 700` 703 ms;
  `dodge B back` 214 ms; pictures `dodge.png`, `aim.png`, `end.png` written.
- Total run 22.4 s with clients already in the world; result ok true. No recording/verdict because
  the ramp actor is 15 m from the watcher and auto identity was unclear in `ramp3`.
- Earlier `ramp3` recorded the same actions with `record: true`; verdict was unclear
  (auto identity median 1.57 m), so the scenario keeps recording off for the action check.
- Services and clients closed after the run.

## Not tested

- A verdict for the ramp action scene; moving both clients to the ramp first.
- Wear with other items/cells, aim with other weapons, dodge load classes in a scenario.
- `ramp` under `--both-ways`.
