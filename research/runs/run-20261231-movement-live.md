---
id: run-20261231-movement-live
date: 2026-12-31
title: Owner-path fixes seen live with the movement kit; greataxe, greatsword and aims track, spear-lunge still drifts 1.1 m
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: a87affb959cce3d9f42910ff33e45ce0a1367d2a1eb87fc40d24e149fbe2214b
folder: .azoth/logs/runs/run-20261231-movement-live
findings: []
---

## Question

Do the weapon-action and owner-path fixes that were only seen in replay on 2026-12-28 hold with
two live clients in the movement kit: does the watcher see runs, dodges and swings within 0.5 m of
the owner's feet at rest, with the owner's animations, one second after each move ends?

## Setup

- Copy of the 8.8-minute kit in `.azoth/logs/runs/run-20261231-movement-live/`, run from
  `D:\Dev\Azoth` with PowerShell 7. Server: debug `everfall-worldd.exe` at commit `f49196df`
  (`a87affb9...`), installed by the kit's `setup`; one pair of clients A and B, no restarts until
  the idle kick described below. Both clients draw 20 pictures/s and were sampled every 50 ms.
- Kit adapted to the current tools: debug `efm` and `EFM_AGENT=movement-live`; inventory icons
  at y=210 in the 1280x720 capture (the old kit clicked y=262 and missed); `check.ps1` tolerates
  empty layer arrays at the end of a recording. The bag reorders on a swap, so the spear scene
  used `wear -Client B -Item spear -Cell 2` and was confirmed with a short draw probe (43:3180).
- Both clients were kicked to the menu while the run paused for analysis; they were re-entered,
  jumped to verify identity again, and the last three scenes were taken at clean positions.
  Extra folders from corrected takes are beside the canonical scenes.

## Result

Main fixes are seen live; the run is not a clean pass for spear-lunge (1.07 m apart at the end).

| Scene | Owner/watcher place, final (worst at rest) | 2026-12-28 | Animations now |
| --- | ---: | ---: | --- |
| `bow-run` | 0.01 m (0.05) | 0.02 m (0.02) | PASS 2/0 |
| `bow-rolls` | 0.14 m (0.27) | 0.46 m | one phantom/nevershown, layer 1 |
| `bow-armed` | 0.14 m (0.24) | 0.46 m | one phantom/nevershown, layer 1 |
| `fire-wall` | no body follows; ramp run, no wall met | 3.70 m (no wall) | FAIL 0/0 expected, no upper-body action |
| `bow-aim` | 0.02 m (0.02) | 0.69 m, 18 % off | PASS 53/0 |
| `musket-aim` | 0.02 m (2.25 carry-over) | 0.02 m | PASS 64/0 |
| `blunderbuss-aim` | 0.04 m (0.37) | 0.09 m (0.29) | PASS 56/0; one NEVERSHOWN 45:406 |
| `greatsword-lunge` | 0.01 m (0.24) | 0.38 m (0.38) | PASS 4/0 (was 3 differences) |
| `greataxe-lunge` | 0.21 m (0.34) | 3.70 m, 65 % off | PASS 4/0; one NEVERSHOWN swing 9:2991 |
| `spear-lunge` | 1.07 m (1.08) | 2.79 m, 59 % off | PASS 4/0; one NEVERSHOWN 26:3246 |

- All 10 scenes verified owner/watcher identity by jump; the last three after re-entry.
- Great axe after the old roll-in-swing fault now ends 0.21 m apart (0.34 m worst at rest) instead
  of 3.70 m. Greatsword ends 0.01 m apart and draws/plays its four sequences with no differences.
- `bow-aim` no longer shows the 0.69 m dodge from body facing (worst 0.02 m). `bow-rolls` and
  `bow-armed` no longer have the 0.46 m offset from a roll ahead.
- `musket-aim`'s 2.25 m worst is carry-over from `fire-wall`, which the kit does not restore;
  its own moves and its final place are 0.02 m. The last two scenes were taken at clean positions
  (greatsword/lunge start 3.5 m apart; spear at the recorded start).
- `spear-lunge` still exceeds 0.5 m in several rests: dodges end 0.52 m apart, a put-away
  `away` moves the watcher 0.61 m while the owner stands, and the final place is 1.07 m apart.
  The old 2.79 m jump after a roll in a swing is gone. `NEVERSHOWN 26:3246` at 24.0 s.
- One phantom/nevershown pair remains in each of `bow-rolls` and `bow-armed` (25:3049/25:2793 and
  25:2034/25:2085 at about 24.6 s). `blunderbuss-aim` and `greataxe-lunge` each show one
  nevershown layer sequence at 42.8 s and 15.5 s.
- Pictures in each scene folder were captured with `compare-now`; they were not judged full size
  in this run (no user was at the screen).
- `fire-wall` still met no wall: behind A is the ramp again, and the scene is the old ramp-run
  case (place.js cannot follow it). `blunderbuss` was initially the bow until the wear cell was
  corrected (`blunderbuss-aim-bow`); the first pre-re-entry spear/greatsword take with reordered
  bag cells is kept as `greatsword-lunge-spear` and `blunderbuss-aim-bow`.

## Not tested

- Full-size picture comparison of any scene, and the user's own view of the new fixes.
- An actual wall for `fire-wall`, and the spear put-away 0.61 m drift and 1.07 m final offset.
- Normal/slow load dodges, stairs, and swimming.
- The weapon-observer-live2 kit (12-minute scene set) with the current raw probe/efm layout;
  its kit still expects the 2026-12-28 release `efm` and server binary.
