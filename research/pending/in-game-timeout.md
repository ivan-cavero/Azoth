---
id: pending-in-game-timeout
title: Stay in the world without the timeout patch
area: world-entry
priority: normal
state: open
blocked_by:
system:
sources: [research/docs/AFTER-INGAME.md:77]
---

Finished when an unpatched client stays in past the limit because of what the server sends.

## Notes

- 2026-12-23: with the Rust server and no memory patch the 58 s watchdog did not fire, but the client
  left by itself at 20 min 0.008 s (`run-20261223-unpatched-soak`).
- 2026-12-24: the same exit at 20 min 0.069 s with chunks really 4 ms apart, so that gap is not the
  cause (`run-20261224-chunk-gap-soak`).
- Confirm that replicated state is what refreshes the timer, then send it from the simulation so patch-timeout-watchdog.py is not needed. State when collected: The private copy still carries the timeout patch, and no unpatched run was found. (`research/docs/AFTER-INGAME.md:77`)
