---
id: run-20261231-movement-fix3
date: 2026-12-31
title: Dodge recovery 300 ms removes the last run-start sequence difference; bow-armed ends within 0.5 m
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 1341888f2776959f96ccbf18a9d2837fbac8fa09eb59450e9b99e3d2167de2ad
folder: .azoth/logs/runs/run-20261231-movement-fix3
findings: [finding-2026-12-31-movement-kit-live-rules]
---

## Question

Does a 300 ms dodge-recovery window remove the remaining bow-rolls/bow-armed run-start
sequence difference without breaking other moves?

## Setup

- Debug server as fix2 with `DODGE_RECOVERY_MS = 300`; kit copy
  `.azoth/logs/runs/run-20261231-movement-fix3/`; fresh pair A/B, identity verified by jump.
- `bow-rolls` and `bow-armed` were first run from a bad position (yaw 2.58, near the other
  body) and show 26:1404/26:1369 and place 0.62-0.65 (kept as `*-first`). B was moved and
  turned; the final takes are `bow-rolls` and `bow-armed`.

## Result

- `bow-armed` final: PASS 2/0; PHANTOM none, NEVERSHOWN none; place FINAL 0.45 m, worst 0.45 m.
- `bow-rolls` final: FAIL 0/0 expected (no upper-body actions); PHANTOM none, NEVERSHOWN none;
  place FINAL 0.42 m, worst 0.77 m. The first dodge ahead was 4.32 m on the owner and 3.13 m
  seen (0.77 m apart) because the test spot had something in front; later moves track.
- The 25:3049 vs 25:2793 and 26:1369 vs 26:1404 pairs are gone.

## Not tested

- A clean open spot for bow-rolls place (worst 0.77 m), and the full 10-scene kit on this build.
