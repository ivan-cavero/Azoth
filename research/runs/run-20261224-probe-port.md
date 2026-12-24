---
id: run-20261224-probe-port
date: 2026-12-24
title: Does the Rust everfall-probe match the Python Frida probes on the private client?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server:
folder: .azoth/logs/runs/run-20261224-probe-port
findings: []
---

## Question

Can one Rust program in `reverse/everfall-probe` replace the Python Frida probes
for call rate, unmarshal logging and the temporary remote-render shim, keeping the
same live measurements, build/EAC checks and orderly teardown?

## Setup

- Private client copy `97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`
  (installed stock build `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`),
  slot B, `EFM_AGENT=probe-port`, services started with
  `efm services start 1a954abc4b3185bfbe37c3d8592618e0`, Easy Anti-Cheat STOPPED.
- Each run went through `efm probe B -- ...` and used the same arguments for both
  programs. Logs and captures are in the `folder` above.
- Python probes used Frida 17.32.2; Rust `everfall-probe` uses `frida 0.17.2`, which
  pins Frida core 17.9.5 (devkit SHA-256
  `21316e63575ca8af3d9baacebc849f8127929645f4522395c947bd52951ca903`, official
  17.9.5 `frida-core-devkit-17.9.5-windows-x86_64.tar.xz` stored in `.azoth/frida/`).
- Commands compared:
  - `call-rate 0x145ee3b90 --seconds 5` vs `python ef.py probe frida-call-rate 0x145ee3b90 --seconds 5`.
  - `unmarshal --timeout 15` vs `python ef.py probe frida-unmarshal --timeout 15`.
  - `remote-render-shim --dry-run --timeout 12 --wait 30 --poll 0.5` vs the same
    arguments to `python ef.py probe frida-remote-render-shim`.

## Result

Confirmed: the three ported probes matched on the live private client.

| Probe | Python | Rust |
| --- | --- | --- |
| call-rate `0x145ee3b90` (5 s) | 10807.5 calls/s; shutdown `teardown+unload+detach` | 10807.6 calls/s; shutdown `teardown+unload+detach` |
| unmarshal (15 s) | 75 calls, 36 distinct shapes; shutdown `teardown+unload+detach` | 75 calls, 36 distinct shapes; shutdown `teardown+unload+detach` |
| remote-render-shim dry-run (12 s) | events=5 facets=0 patches=0 dry_runs=0 skipped=0 list_count=None; ready, render_ctx list count 9, 3 statuses; killed PID 27760 | events=5 facets=0 patches=0 dry_runs=0 skipped=0 list_count=None; ready, render_ctx list count 9, 3 statuses; killed PID 33360 |

The shim kills its client on exit, so its Rust arm ran on a fresh slot-B client
after `efm start B; efm enter B`; all other comparisons ran against the same client
state one after the other.

Failures met and fixed while testing:

- The first Rust call-rate run timed out on its first and second script requests.
  Frida's JavaScript `recv()` callback is one-shot: the prelude now re-registers it
  before handling each request. The first run also waited the 90 s teardown limit
  and then unloaded and detached; the client stayed healthy.
- The first Rust shim run failed `create script: Failed to create the script`.
  `frida 0.17.2` passes `ScriptOption::set_name` to C without a NUL terminator; the
  probe now passes a NUL-terminated copy. After that the shim matched Python.

## Not tested

- The shim's memory-writing branch: with one client in world there were no remote
  facets, so only `--dry-run` and the ready/render-context/status loop ran
  (`facets=0`, `patches=0`, `dry_runs=0`). The two field writes themselves were
  not exercised.
- The six retired probes were not rerun; their questions are answered in
  `research/findings/` and `research/atlas/client-functions.json`.
- Frida core 17.9.5 against the 17.32.2 client-agent version used by Python beyond
  these three probes.
- A timeout for the binding's blocking `script.unload()` and `session.detach()`;
  the teardown RPC is limited to 90 s, and no timeout was hit after the fix.
- The detached-session reason: the crate exposes `is_detached()` only, so
  `client_lost` records `detached` rather than Frida's signal reason.
