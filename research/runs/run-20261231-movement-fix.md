---
id: run-20261231-movement-fix
date: 2026-12-31
title: Spear walk leaves the chain before the next swing and charged great-axe heavy plays 2991; both scenes clean
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 38f59206f1766c5733fa505b2138f9362969c27c2ec177d625b8cd2b280afe64
folder: .azoth/logs/runs/run-20261231-movement-fix
findings: [finding-2026-12-31-movement-kit-live-rules]
---

## Question

Do the fixes for the movement-kit run of 2026-12-31 remove the spear-lunge drift/NEVERSHOWN and
the greataxe heavy_1 sequence difference?

## Setup

- Debug server from the working tree after two changes: walking key ends a light swing before
  the next chain attack; everfall-pak heavy_1 resolves `Attack_Heavy_Charged_C2` and
  `.azoth/animations/server-sequences.tsv` was regenerated (great_axe heavy_1 2991).
- Kit copy `.azoth/logs/runs/run-20261231-movement-fix/` (y=210, check.ps1 empty-layer guard);
  one pair A/B from fresh launch, distance 2.49 m, identity verified by jump.
- Scenes: `spear-lunge` by B, `greataxe-lunge` by A, default positions and fresh bag cells;
  draw probes confirmed 43:3180 (spear) and 43:3189 (great axe).

## Result

- `spear-lunge`: identity verified; animation PASS 4/0; PHANTOM none, NEVERSHOWN none (old
  `25:2089`, `26:3246`, extra `9:4293` gone); place FINAL apart 0.01 m, worst at rest 0.40 m
  (was 1.07/1.08). Sample gaps flagged 3 frames owner max 155 ms, watcher max 105 ms.
- `greataxe-lunge`: identity verified; animation PASS 4/0; PHANTOM none, NEVERSHOWN none (old
  swing 9:2991 gone); place FINAL apart 0.18 m, worst at rest 0.25 m (was 0.21/0.34).
- Both clients closed and services stopped after the scenes.

## Not tested

- Other weapons' heavy_1 rows after the C2 table change; only great axe live.
- A clean run of the other eight movement-kit scenes on this server build (done separately in
  the earlier 2026-12-31 run or not affected).
