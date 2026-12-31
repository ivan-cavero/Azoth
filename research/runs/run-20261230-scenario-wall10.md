---
id: run-20261230-scenario-wall10
date: 2026-12-30
title: efm run wall from a fresh pair verifies identity by jump, reaches the wall and passes the verdict
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: a87affb959cce3d9f42910ff33e45ce0a1367d2a1eb87fc40d24e149fbe2214b
folder: .azoth/logs/runs/run-20261230-scenario-wall10
findings: []
---

## Question

Does `efm run wall` work from a fresh pair: ensure both, verify identity by a jump, meet at spawn,
walk A to the recorded wall, record and pass or report the verdict?

## Setup

- Debug `efm` and `everfall-worldd` from HEAD `54441033` plus local edits; gateway release; debug
  `efm` from `platform/client-manager/target/debug/efm.exe`.
- Services were running; A and B were closed before the run, so ensure launched both fresh.
- Scenario `scenarios/wall.json` with `setup.meet at spawn`, `verify_identity` default true
  (6 s probes, jump after 3.5 s, retried once if needed).
- Probe release built with `BINDGEN_EXTRA_CLANG_ARGS` to the MSVC/Windows SDK headers.
- Outputs: `.azoth/logs/runs/run-20261230-scenario-wall10/` and `.out`.

## Result

- Ensure launched and entered both: A 92.5 s, B 65.4 s (parallel threads, launch lock still
  serializes launches), characters Azoth_Dev and Azoth_Dev_2, no retries.
- Jump calibration found the unique jumping body on both clients and wrote `identity.json`
  (`source: jump`, `ok: true`, own/seen/place bodies). This fixed the bit indexing: probe
  `words` are 32-bit chunks in a u64 vector (bit 184 is `words[5] >> 24`), and the remote
  place was 0.46 m behind the owner's first feet, so the limit is 1.0 m.
- Setup meet at `spawn` (3 m) passed in about 5 s; A 4.1 s (5 steps, 1 jump), B 0.7 s.
- `go A wall` reached the wall in 5.8 s (9 steps, 1 block, 1 backtrack), ending 0.49 m from
  the target; `inside_hint=true`; picture `at-wall.png` saved.
- Verdict: `PASS delay 142 ms; worst moving 2.11 m, height 0.08 m`. Earlier `wall6` at nearly
  the same place failed at 0.94 m height, so the height can depend on where the player stops;
  not investigated here.
- Total run 134.5 s from fresh launch (ensure dominates); everything was written to the folder
  automatically. `result.json`, `identity.json`, `verdict.txt`, `actor.json`, `watcher.json`,
  `cal_actor.json`, `cal_watcher.json`, `at-wall.png` and `steps.csv` exist.
- Services and clients closed after the run.

## Not tested

- Return from the wall with `go` (removed from the scenario; previously timed out against the wall).
- Both directions, ramp, wear/dodge in a scenario, vision jump/detour/backtrack on a real obstacle.
- Identity when the actor's jump key is lost or when both players move during calibration.
