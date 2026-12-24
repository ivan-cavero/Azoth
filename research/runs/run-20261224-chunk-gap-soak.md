---
id: run-20261224-chunk-gap-soak
date: 2026-12-24
title: Does a real 4 ms gap between chunks stop the client from leaving after 20 minutes?
result: refuted
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: a6d760c5ffdcaec63512aeb9764d432fe24819071829fc6f9455717c2dcfab55
folder: .azoth/logs/runs/run-20261224-chunk-gap-soak
findings: []
---

## Question

In `run-20261223-unpatched-soak` the chunks of a message left 15.4 ms apart instead of 4 ms,
and the client left the world after 20 minutes. Is the gap the cause?

## Setup

The same as that run: one client started by `efm`, standing still, with no memory patch. The
server now waits without the Windows timer rounding. A second, small difference:
`EVERFALL_INPUT_VERBOSE` was `0` instead of unset.

## Result

| Measured | 23 December | This run |
| --- | --- | --- |
| Gap between chunks, median | 15.4 ms | 4.51 ms (p10 3.52, p90 4.71) |
| `InGame` to `CGame::ActorContainerDisconnect` | 20 min 0.008 s | 20 min 0.069 s |

The client then wrote `CGame exiting to main menu` and ended at the title. So the gap alone
does not decide the exit on this build with this server. The server change stays, because it
sends at the pace the code asks for.

`OnLocalNetworkConnectionWarning` appeared twice, 9 s and 14 min 55 s after `InGame`.

## Not tested

- A client that moves or acts during the 20 minutes. The walk planned for the end came after
  the exit.
- What queues the disconnect inside the client.
