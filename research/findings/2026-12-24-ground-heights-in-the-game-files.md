---
id: finding-2026-12-24-ground-heights-in-the-game-files
date: 2026-12-24
title: The game files hold the ground height of the open world, one sample per unit
status: current
replaced_by:
evidence: [static-data, live]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033, 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: []
functions: []
cards: []
runs: [run-20261224-input-timeline]
source: run-20261224-input-timeline
---

## Measured

- `CoatlicueStrm.pak` has `sharedassets/coatlicue/newworld_vitaeeterna/regions/r_+XX_+YY/region.heightmap`
  for 49 regions. Each is a TIFF of 2048 x 2048 16-bit samples, LZW with horizontal differencing.
- A region is 2048 u wide: region = floor(x / 2048), floor(y / 2048). One sample per unit, first
  row at the north edge, height = sample / 32.
- 390 places of a walking player against region `r_+04_+01` (SHA-256
  `62fd15608a55f024e0cba5fb43ede3882f061d9458fb74b3b1e482cfc9ae9638`): the feet are 2 cm from the
  ground in the median. On steps and boards they are 0.15 to 0.86 u above it. The best fit takes
  the sample 0.25 u south of the place.

## What it changes in the server

- `everfall-pak terrain export` writes the heights to `.azoth/terrain/` (411 MB, never in git).
  `everfall-worldd` reads a region when a player first stands in it. `EVERFALL_TERRAIN_DIR`
  names another folder. Without files the height comes from the camera, as before, and the log
  says so.
- Others see a player at the ground height plus what the camera shows above it.

## Not known

- Heights of buildings, rocks and bridges: they are meshes, not in these files.
- Dungeons and other levels have their own files, not exported.
- Only one region was compared with a live player.
