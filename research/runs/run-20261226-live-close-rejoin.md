---
id: run-20261226-live-close-rejoin
date: 2026-12-26
title: Does a clean A exit remove only A before silence timeout and allow re-entry?
result: refuted
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: 9e4966eb6f52c5c7351b2a63f96ee8c1867a60afc994661835894bc7f7270d98
folder: .azoth/logs/runs/run-20261226-live-close-rejoin
findings: []
---

## Question

Does B receive leave for A before 10 s of silence and stay in world after A returns?

## Setup

46797cae, private 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c.
EAC stopped, no existing clients or services. Rebuilt gateway release. Debug manager and worldd.

## Result

Preflight: GPU 99%, 3179 MiB VRAM free, 2558144 KiB physical memory available.

EFM_AGENT=everfall-close-check. efm services start, start/enter A then B.
A 29044 entered in 65.2 s, B 16056 in 62.3 s (ports 27000 and 27001).
Initial overlap made before.png inconclusive. Separate with key 0x11 950,
0x20 350, rotate with look 1050 0 repeated and compare-now. A look command
without arguments printed usage and had no effect. Full-size sheets reviewed.

UTC, measured from invoking efm close to server log, not network latency:
- Close A 10:24:42.7820567. Control generation 1 removed 10:24:45.0614458;
  leave logged for B 0.442 ms later. B still drew A at 10:24:53.229 (+8.17 s).
- Move B and turn toward spawn. A 28812 returned on 27000 in 58.4 s.
  B survived and saw A strafe. Both names and bodies visible before closing B.
- Close B 10:26:54.3506555. Generation 2 removed 10:26:56.9194598;
  leave logged for A 0.190 ms later. A kept drawing B including name at
  10:27:35.666 (+38.75 s), while B was stopped and A continued sending input.
- B 26036 returned on 27001 in 73.3 s. A saw B move after re-entry.
  Both still in world for final-pair. Closed both and stopped our three services.

Server-side removal succeeded twice. Logging leave does not demonstrate
delivery, client processing or visual removal. Trace that path before
changing timeouts. Neither re-entry reproduced the prior crash.

Observer cross-check: count world.log input: verbose lines by peer from
10:27:00 inclusive to 10:27:35 UTC exclusive (observer-input-counts.txt).
There are 700 for A (27000), zero for B (27001). The HUD clock advances
from 10:26:59.217 in alone-A-2.png to 10:27:35.666 in after-30.png.
Comparing decoded RGB pixels at x=620..709, y=350..484 around B, 1743
of 12150 pixels differ by more than 60 summed absolute channel units.
The captures are different frames. This does not establish whether the
remote entity was active, vulnerable, or still receiving server updates.

## Photos

- mutual.png: both visible before first close (8 ms skew).
- alone-B-stable.png: A remains visible after closing A.
- returned-moving.png: B sees A run after re-entry (10 ms).
- before-B-exit.png: both visible after first return (44 ms).
- after-30.png: B still visible to A after 38.75 s.
- B-running.png: A observes B moving after second return (40 ms).
- final-pair.png: both visible after second return (7 ms).

## Not tested

Forced crash, AFK menu return, stock build, endurance and packet delivery.
No probes. No upper bound on ghost lifetime before returning.
