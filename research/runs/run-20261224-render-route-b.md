---
id: run-20261224-render-route-b
date: 2026-12-24
title: Does the render-visibility setter code run while client B is in world, and does the current two-client session replicate remote actors?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server:
folder: .azoth/logs/runs/run-20261224-render-route-b
findings: [finding-2026-12-24-render-visibility-handlers]
---

## Question

1. On the private 1.460 client in world, do the static setter candidates for
   `renderNode+0x40 bit 0x10` and `CCCharInstance+0xcf0 bit 0x2000` run in
   steady state, and does the new `everfall-probe watch-write` command work?
2. With the two clients already in world (A held by `anim-a`, B by `render-b`),
   does the current server session deliver remote actors to each other, and what
   does the server send when B moves?

## Setup

- Client B: private copy `97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`
  (installed stock build `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`),
  `EFM_AGENT=render-b`, locked B, probes through
  `efm probe B -- .azoth/tmp/render-b-probe.exe` (copy of
  `reverse/everfall-probe/target/release/everfall-probe.exe`, 2026-12-24 06:15:50).
- Easy Anti-Cheat STOPPED; worldd, gateway and Caddy already running since
  `05:03:15Z`; services were not restarted. Client A was never touched.
- Commands:
  - `call-rate 0x140d59030 0x140d5a0f0 0x140cd2f30 0x140bbabd0 0x140d54c80
    0x140d5be90 0x140d590f0 0x140bba960 0x14486e6f0 --seconds 12`
    (`callrate-candidates.json`), then a second run including the event chain and
    `0x146e5e740`, `0x146ba39e0` (`callrate-candidates-2.json`).
  - `watch-write --target local --offset 0xcf0 --size 4 --seconds 5 --hits 6`
    (`watch-local-cf0.json`); `watch-write --address <rn+off> --offset 0 --size 1|4|8 --seconds 1 --hits 1`
    for reads; `watch-local-b2.json`, `resolve-local-now.json`, `read-rn588.json`.
  - `efm key B 0x11 2000`, capture B, `world.log` slice 05:32:04-19Z
    (`world-slice-w.jsonl`).

## Result

- **Measured: setters are event-driven, not steady.** On B in world (20 fps frame
  counter) every setter/handler candidate measured **0 calls/s**:
  `0x140d59030` (slot 3), `0x140d5a0f0` (slot 2), `0x140cd2f30`,
  `0x140bbabd0`, `0x1409e08c0`, `0x14485ea40`, `0x1448659e0`, `0x1448560f0`,
  and the sibling-class `0x140d54c80`/`0x140d5be90`/`0x140d590f0`/`0x140bba960`.
  In the same window the render gate `0x146ba39e0` ran **300.5/s**, the raw
  helper setter `0x146e5e740` **680/s** (per-frame 0x4000/0x5 toggles), and
  `0x14486e6f0` **20/s**.
- **Measured: watch-write works on the live client.** On local B it resolved
  `helper=0x21104e8d000`, `rn=0x20fbac9e1c0`, entity 126 components, cf0=0x5,
  armed 197 threads with no arm/unset errors, and recorded 6 writes at RVA
  `0x6e5e746` (after `mov [rcx+0xcf0],edx` inside `0x146e5e740`) from the
  per-frame stacks (`6eaa4f1`, `6e667a9`). Fresh B resolved
  `helper=0x20a40116c00`, `rn=0x208394c99c0`, and a read at rn+0x588 returned
  **1** for the local body (rn+0x550/558 read `0xb25852ca62b40dff` /
  `0x8782ba4c999653a7`).
- **Two-client flow: not delivered in this server session (server was started
  without actors).** `world.log` since 05:03:15Z shows `session actor=(none)` for
  both `127.0.0.1:27000` and `27001`; both connected (05:03:51Z, 05:04:43Z),
  both got `registration answered: character_id=0a3b7422-70d3-439f-838b-90f1e1971e2a`,
  and every 10 s `aoi: radius=50 nearby_actors=0 ready_actors=0 entered=0 moved=0
  left=0` with `world-state: peers=2`. The full world log has **0** `remote-actor`
  lines. B's W hold (05:32:04.9-05:32:06.9Z, `efm key B 0x11 2000`) moved B from
  (9341.871, 2789.203) to (9346.697, 2779.278) = 11.17 u; server log shows
  `state=moving` 0x635 input accepted for peer 27001 and
  `movement-simulation-summary ... position=(9346.697, 2779.278) samples=6162
  adopted=6162`; **no remote-actor enter/move** was sent to either peer, and AOI
  stayed `nearby_actors=0 ready_actors=0`. Capture: `capture-b-after-w.png`.
- **Workflow incident.** During the 5 rapid `watch-write --address` probes B
  stopped acknowledging; `world.log` shows massive resends to peer 27001 and
  `Closed: silent for 30 s (peer 127.0.0.1:27001)` at 05:25:58Z, and B was no
  longer running. `efm start B; efm enter B` restored it in 49.5 s. Cause was not
  isolated; the five watchpoint attaches/wrong-address reads precede it.
  A tool quirk: `watch-write --address X` still adds the default `--offset 0x240`
  unless `--offset 0` is passed, so the first read batch landed at X+0x240.

## Not tested

- No remote entity existed in this session, so remote `watch-write`/call-rate and
  the remote boolean value were not measured live here; run-22 trace supplies the
  remote cf0 0x5 -> 0x2005 observation.
- `0x140d59030` (slot 3) and `0x14485ea40` were not captured running for local or
  remote; they are 0/s in steady state.
- Stock client not run; services not restarted with actors (forbidden here);
  remote-actor delivery with `EVERFALL_PEER_ACTORS` remains to be tested.
- The client B screen was not read as an image in this run; capture saved.
