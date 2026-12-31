---
id: run-20261230-arsenal-smoke
date: 2026-12-30
title: New live arsenal commands enter, go, face and meet; server place moves the body but the owner client takes it back
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: a87affb959cce3d9f42910ff33e45ce0a1367d2a1eb87fc40d24e149fbe2214b
folder: .azoth/logs/runs/run-20261230-arsenal-smoke
findings: []
---

## Question

Do the new `efm` commands `ensure`, `go`, `face`, `meet` and `place` work with a real pair of clients,
and does the world server's body place from `movement-place` give the client controller a usable position?

## Setup

- Debug `efm` and `everfall-worldd` from HEAD `54441033` plus the local edits; gateway was the release build just built.
- Easy Anti-Cheat was not running. Services started with `efm services start`; debug `efm` from `platform/client-manager/target/debug/efm.exe`.
- One pair A/B on the spawn area around (9344, 2786). No world restart between commands.
- Logs and command outputs are in `.azoth/logs/runs/run-20261230-arsenal-smoke/`.

## Result

- `efm ensure A B` started and entered both clients with no manual click: A 58.2 s, B 54.0 s, characters Azoth_Dev (11111111...) and Azoth_Dev_2 (0a3b7422...), no retries. It is sequential; the pair took 112.2 s.
- The server now logs the body place as `movement-place: x= y= z= yaw= pitch= state=` when it changes and every 1.5 s while standing. `efm players` now prefers that fresh body line over the input camera approximation.
- `efm place A 9345 2787` answered `{"ok":true}`; the server logged `control place generation=1 x=9345.000 y=2787.000`, then `movement-place: x=9345.0000 y=2787.0000`. The owner's next input frame (26 ms later) put the body back at `9343.633, 2786.727`. The client does not accept a server-only move yet; place is observable for the other client only while the owner stays put and the owner's camera later wins.
- `efm go A 9346 2787 --tol 0.45` moved 1.55 m in 1.2 s (2 steps); `efm go A 9345.5 2784.5` moved about 1.8 m in 1.2 s. Yaw is closed-loop: mouse `look 500 0` changed camera yaw by -0.4364 rad; `look -3503 0` turned about 3.06 rad in one command. The first test turned with the old wrong sensitivity and was fixed; the final runs succeeded.
- Vision summaries were produced from `capture::preview`: mean luma, dark/bright/sky percentages and an indoor hint. `inside_hint` was true on some dark outdoor steps, so it is only a hint. Jump, detour and backtrack paths were not triggered in these runs.
- `efm face A B` aligned in 0.2 s, error 0.0013 rad, distance 2.56 m.
- `efm meet A B --at 9344,2785 --distance 3 --timeout 15` brought both to the coordinates in 2.8 s, apart 3.14/3.04 m and facing each other; both had `sees=1`. The earlier meet at `spawn` reported apart 3.97 m because stopping lag left both overshooting; the second run was closer.
- `efm close A`, `efm close B` and `efm services stop` left no client or service running.

## Not tested

- `go` against a real wall, ramp, house or obstacle: jump, detour and backtrack recovery were not exercised.
- Named `ramp` and `wall` places from `places.json`.
- Two clients walking to targets in parallel (meet calls `go` one after the other).
- Persistent owner placement (server place taken back by the client's old camera) and `place` with a later `go`.
- Scenario runner / recording reuse; image analysis only classifies brightness and frame change.
