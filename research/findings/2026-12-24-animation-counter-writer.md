---
id: finding-2026-12-24-animation-counter-writer
date: 2026-12-24
title: The remote-body pose counter helper+0x240 is incremented by CCCharInstance vtable slot_30 (0x146e65660)
status: current
replaced_by:
evidence: [decompile, live, static-data, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033, 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: []
functions: [0x146e65983, 0x146e65660, 0x140d69080, 0x140d694cf, 0x140cd9340, 0x140cdd7e0, 0x140cd2f30, 0x14092fc40, 0x140cdbf90, 0x140b050e0, 0x140b04c20, 0x146e3a4a0]
cards: [flow.presence]
runs: [run-20261224-remote-animation-watch]
source: run-20261224-remote-animation-watch
---

## Measured

Client build: stock `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`
for static reads; live private copy `97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`,
private 1.460 client slot A, Easy Anti-Cheat stopped.

- **Runtime writer:** `inc dword ptr [rbx+240h]` at RVA `0x6e65983` (VA `0x146e65983`),
  in the chained once-cold part `0x146e657a4` of function `0x146e65660`
  (`vtable_1485c2850::slot_30`, offset `+0xf0` of the CCCharInstance vtable).
  The pseudocode shows `rcx[0x90] = rcx[0x90] + 1` (uint32_t indexing = byte 0x240).
- **Live catch (local):** `watch-write --target local --offset 0x240 --seconds 4 --hits 5`
  returned one writer at next-PC RVA `0x6e65989` (instruction ends at 0x146e65989; the
  `inc` is the 6 bytes before it), count 5 in 1064 ms, with `rbx = helper`, sample stacks
  `d696b6, cd936e, 710f12f, 715a323, ...`, and `h240` 8923 -> 8930 across 198 armed
  threads. Shutdown was `teardown+unload+detach`, unset errors 0. Evidence:
  `.azoth/logs/runs/run-20261224-remote-animation-watch/watch-local.json`.
- **Static candidate rejected:** `call-rate 0x146c01800 0x14486e6f0 --seconds 3` measured
  0.0 calls/s at `0x146c01800` and 20.0 calls/s at the control `0x14486e6f0`. FUN_146c01800
  is `vtable_148596aa0::slot_3`; it is not the live writer.
- **Local call stack (recorded in the same 5 hits):**
  writer `0x146e65983` <- return `0x140d696b6` in `0x140d69080` (chained cold part
  `0x140d694cf`, call `[rax+0xf0]` at `0x140d696b0`) <- return `0x140cd936e` in
  `0x140cd9340` (`vtable_147f6c628::slot_1`, call at `0x140cd9369`, passes `node = rcx-0xf0`)
  <- return `0x14710f12f` after `call rax` at `0x14710f12d` in `0x14710ef10` <- `0x14715a323`
  <- `0x146dbe786` <- `0x14646e1f5` <- `0x14646e685` <- `0x141044f22` <- `0x14720d120`
  <- `0x14721981d` <- `0x147aa88de`.
- **Other callers of `0x140d69080`:** `0x140cd9340` (at 0x140cd9369), manager update
  `0x140cdd7e0` (`vtable_147f6c760::slot_3`, at `0x140cddc74`), and tail caller
  `0x140ce5a30`. Zword static callers and xrefs agree.
- **Entry-path trace (local world entry, 75 s):** renderNode slot_7 `0x140cd2f30`
  emits event `0x1405715dc` through event-bus dispatcher `0x14092fc40` (call site
  `0x140cd3836`); registered handler `0x140cdbf90` (`vtable_147f6c748::slot_0`) received
  28 calls (27 unique helpers, one twice), return RVA `0x92fe5b` (dispatcher
  `call rax` at `0x14092fe59`). It calls default ctor `0x140b050e0` 27x and copy ctor
  `0x140b04c20` 80x; job callback `0x140cd9340` ran 697x (one object). Evidence:
  `.azoth/logs/runs/run-20261224-remote-animation-watch/anim-a-entry.json`.
- **Local branch inputs (live):** helper+0x10 owner -> owner+0x1c0 is the
  `player_male.chr` animation database object (vtable `0x85c6750`, asset string
  `objects/characters/player/male/player_male.chr`, 7058 elements). The local node
  passed to `0x140d69080` has node+0x229 = 0, node+0x22e = 0, node+0x22b = 1;
  all 17 sampled animated node objects had node+0x229 = 0 and node+0x22e = 0.
  `0x140d69080` tests `[node+0x220]` (helper) non-null and helper vtable+0x98
  (slot_19, `0x1464fe1d0`, returns helper+0x2a8). The writer path at `0x140d694cf`
  requires node+0x229 == 0 AND node+0x22e == 0; otherwise it goes through
  `sub_140d6ffe0` and skips `slot_30`.
- **Add guard:** `0x140cdbf90` calls helper vtable+0xd8 (`0x146e3a4a0`) =
  owner->slot1 (`0x146087200`) returning `*(owner+0x1c0)`; if non-null, calls its
  vtable slot1 (`0x145f0e110`) returning `(end-start)>>4` element count and returns 0
  when the count is zero, before creating/inserting the animation node.
- **Probe command (reusable):** `efm probe A -- reverse/everfall-probe/target/release/everfall-probe.exe watch-write (--target local|remote [--offset 0x240] | --address 0xRUNTIME) [--size 4] [--seconds 4] [--hits 5] [--out FILE]`.
  It arms Frida hardware write watchpoints on every thread, re-arms new threads,
  reports distinct next-PC writers with counts and short FUZZY stacks, filters only
  `single-step` exceptions, stops after `--hits` or `--seconds`, unsets the
  watchpoints and tears down in order. The ready note is
  `.azoth/logs/runs/watch-write-ready.txt`.

## Inferred

- Remote bodies with frozen helper+0x240 need an animation manager node created by
  `0x140cdbf90` and then the `0x140d69080` branch with node+0x229 == 0 and
  node+0x22e == 0. The add guard rejects a helper whose `owner+0x1c0` animation
  database exists with zero elements; local has 7058 elements. Which of the two
  gates the remote body actually fails was not measured live because the current
  `everfall-worldd` had no trial actors and therefore no remote bodies (see run).

## Not tested

- Remote-body branch inputs for several remotes: the running worldd had
  `session actor=(none)` and `aoi nearby_actors=0 ready_actors=0`; client A saw
  8 CCCharInstance helpers (1 local, 7 other comps 9/14) and zero 61-component
  remote bodies. No remote write experiment, memory edit or before/after animation
  capture was possible.
- Why the previous run-49 watchpoint was recorded as failed: run-49's exception
  handler counted every exception type and only logged the first 4 non-game
  system/breakpoint exceptions; run-50 had already captured the writer RVA
  `0x6e65989` (8 single-step hits) but no summary was written. Also killing a
  probe mid-RPC leaves Interceptor patches in the client (live bytes at
  `0x146ba39e0` became a trampoline) and needs a client restart.
- Changing a single remote node/add value and seeing the counter move and the body
  animate; walking animation; stock client.
