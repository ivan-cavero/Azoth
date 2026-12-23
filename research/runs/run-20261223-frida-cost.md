---
id: run-20261223-frida-cost
date: 2026-12-23
title: What makes the client slow or frozen when Frida is attached?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: 95de1a2a6f5c00db89f83529a54312d368fa62163245c3b3c22921ff69c9cd2c
folder: .azoth/logs/runs/run-20261223-frida-cost
findings: []
---

## Question

Is it attaching that slows and freezes the game, or the work done on every hooked call?

## Setup

One private client (SHA-256 `97f17df3...`) in the world, started with `efm`, Frida 17.32.2,
Easy Anti-Cheat stopped. CPU was read from outside the process, in cores. FPS came from
`efm metrics` and sits near 20 without Frida, which looks like a background limit: a small
slowdown can hide behind it. Other programs were compiling during most of the run, so CPU
differences under 0.2 cores mean nothing.

## Result

It is the work per call. Attaching took 290 to 350 ms, a hook 2 to 8 ms, and a script
without hooks cost nothing measurable.

Counting only, 20 s each:

| Function | Calls per second | No hook | Counter in C | Counter in JavaScript |
| --- | --- | --- | --- | --- |
| `0x1407dd4a0` | 560 | 0.85 | 0.93 | 1.08 |
| `0x145ee3b90` | 10,800 | 0.66 | 0.70 | 0.79 |
| `0x14055f3c0` | 80,000 | 0.66 | 0.98 | 1.09 |

More work per call, with a fresh client for each row:

| Work on every call | Calls per second | CPU without / with | FPS | What happened |
| --- | --- | --- | --- | --- |
| `send()` | 10,800 | 0.87 / 2.32 | 20 | 398,353 messages queued; no answer to a request in 10 s; removing the hook took 62 s |
| `Backtracer.FUZZY` | 10,800 | 1.31 / 1.25 | 20 | Nothing visible |
| `Backtracer.ACCURATE` | 80,000 | 0.78 / 1.09 | 0 to 1 | The game was frozen until the hook was removed |

Of the 70 functions with most references, 64 were never called in 1 s standing in the
world. Being referenced a lot does not mean being called a lot.

Ending the session:

| End | Client 100 s later |
| --- | --- |
| `teardown`, `unload`, `detach` (5 times) | In the world, no crash |
| Bare `detach()` with a hook at 82,000 calls per second (once) | In the world, no crash |

A client killed by force was dropped by the server after 30 s
(`Closed: silent for 30 s`), and a new one entered the world in 49.6 s.

## Not tested

- Why bare `detach()` crashed three clients on 2026-10-12. One good result does not
  show that it is safe.
- Memory watchpoints, Stalker, hooks on allocators or locks, and calling game functions.
- An FPS above the background limit.
- One earlier session chained `send()` and `FUZZY` phases on the same client, and at
  20:43:17 the client left the world for the main menu by itself. Neither did it alone.
  The game log gives no reason, so the cause is unknown.
