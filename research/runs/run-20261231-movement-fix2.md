---
id: run-20261231-movement-fix2
date: 2026-12-31
title: Blunderbuss aim uses the walking aim pose on the first run step; dodge recovery was too short at 250 ms
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 7b473ccf745ab6caa525c4e78d2c5f201986faceef317f6886f3c22912175357
folder: .azoth/logs/runs/run-20261231-movement-fix2
findings: [finding-2026-12-31-movement-kit-live-rules]
---

## Question

Does the aim pose fix remove the blunderbuss 45:406 NEVERSHOWN, and does a 250 ms dodge
recovery remove the 25:2793/25:3049 pair in bow-rolls/bow-armed?

## Setup

- Debug server with the walking aim-pose filter (AimPose walk pose during Strafe or RunStart)
  and a 250 ms dodge-recovery window. Fresh pair A/B; B moved to 2.57 m and turned;
  identity verified by jump. Kit `.azoth/logs/runs/run-20261231-movement-fix2/`.
- `bow-rolls`, `bow-armed` (unarmed/bow in hand) and `blunderbuss-aim` after equipping the
  blunderbuss (43:1863 confirmed).

## Result

- `blunderbuss-aim`: PASS 56/0; PHANTOM none, NEVERSHOWN none (old 45:406/45:407 gone);
  place FINAL 0.60 m, worst 0.70 m (within the README's known up-to-0.7 m dodge-out-of-aim).
- `bow-armed`: PASS 2/0; place FINAL 0.00/0.04; still PHANTOM 25:2085 / NEVERSHOWN 25:2034 at
  24.7-24.8 s.
- `bow-rolls`: FAIL 0/0 (no upper-body actions), place 0.00/0.04; still PHANTOM 25:2793 /
  NEVERSHOWN 25:3049 at 24.65-24.80 s.
- Owner dodge recovery was 301 ms, so the 250 ms window was too short; fix was raised to 300 ms
  and checked in `run-20261231-movement-fix3`.

## Not tested

- Other aim/shoot timing edges and full-size pictures.
