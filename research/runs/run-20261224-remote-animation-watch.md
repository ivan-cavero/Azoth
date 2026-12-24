---
id: run-20261224-remote-animation-watch
date: 2026-12-24
title: Which code writes helper+0x240, who calls it, and what gates it for remote bodies?
result: inconclusive
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server:
folder: .azoth/logs/runs/run-20261224-remote-animation-watch
findings: [finding-2026-12-24-animation-counter-writer]
---

## Question

Which code writes the CCCharInstance helper+0x240 counter at runtime, who calls it,
and what condition keeps it from running for remote bodies? The writer and caller
chain were the main goal; live remote branch inputs were also requested.

## Setup

- Stock build `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`
  read with Zword (`reverse/builds/...` not written); live private copy
  `97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`,
  client slot A, `EFM_AGENT=anim-a`, Easy Anti-Cheat stopped.
- Services were already running (worldd PID 7052, started 2026-12-24
  05:03:15Z) and were not stopped or restarted. Its log shows
  `session actor=(none)` and `aoi radius=50 nearby_actors=0 ready_actors=0` for
  both peer 27000 and peer 27001; the client's log has no `remoteplayer` slice
  warning and the probe saw zero 61-component remote entities.
- Writes to helper+0x240 were watched on the local body after the new
  `everfall-probe watch-write` command was built (release), via `efm probe A`.
  Static caller names came from Zword callers/xrefs/decompiles on the stock exe;
  one 75 s local world-entry trace used the temporary entry-path probe (removed
  after the run; its output is in this folder).

## Result

Writer and caller chain are confirmed; the remote live gate is not confirmed
because this server instance had no remote bodies.

- Writer: `inc dword ptr [rbx+240h]` at `0x146e65983` in `0x146e65660`
  (`vtable_1485c2850::slot_30`, offset 0xf0), the cold chained range
  `0x146e657a4`.
- Local watch: one writer, next-PC RVA `0x6e65989` (the six bytes before it are the
  `inc`), count 5, 1064 ms, h240 8923 -> 8930, 198 threads armed, 4 non-watch
  exceptions passed through, unset errors 0, shutdown `teardown+unload+detach`.
  File: `watch-local.json`.
- Static candidate `0x146c01800` measured 0.0 calls/s over 3 s while control
  `0x14486e6f0` measured 20.0 calls/s; it is not the writer.
- Call chain from stack: `0x146e65983` <- `0x140d696b6` in `0x140d69080` <-
  `0x140cd936e` in `0x140cd9340` <- `0x14710f12f` in `0x14710ef10`
  (call rax at `0x14710f12d`) <- `0x14715a323` <- ... (job/task chain).
  Static callers of `0x140d69080`: `0x140cd9340`, `0x140cdd7e0` (manager update),
  `0x140ce5a30` tail.
- Entry path trace: `0x140cd2f30` emits event `0x1405715dc` through
  `0x14092fc40`; handler `0x140cdbf90` received 28 calls (27 unique helpers);
  `0x140b050e0` 27 calls, `0x140b04c20` 80 calls, `0x140cd9340` 697 calls.
  File: `anim-a-entry.json`.
- Local branch inputs: node+0x229=0, node+0x22e=0, node+0x22b=1; helper+0x10
  owner+0x1c0 animation database `objects/characters/player/male/player_male.chr`
  7058 elements; helper+0x2f0/+0x920/+0xd18 non-null. File:
  `anim-a-inspect-local.json`.
- Remote-target watch never ran: `watch-write --target remote` returned
  `found=false` with `nodes_seen=8`, `roles_seen={local:1, other:7, remote:0}`
  (the 7 other helpers have comps 9/14, not 61). File:
  `anim-a-watch-remote.json`.

## Not tested

- Live branch inputs, memory edit, counter movement and before/after efm captures
  for several remote bodies. Blocker: current worldd started with no trial actor
  list; restarting services was prohibited. The remote gate is therefore an
  inference from Zword (add guard animation-database count, and update branch
  node+0x229/node+0x22e), not a live remote measurement.
- Stock client; non-4 byte watch fields; remote target successful resolution.
- A clean restart of the client after the killed-probe incident was done; the
  incident and the prior run-49 watchpoint failure are recorded in the finding.
