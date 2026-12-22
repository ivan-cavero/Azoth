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

- Confirm that replicated state is what refreshes the timer, then send it from the simulation so patch-timeout-watchdog.py is not needed. State when collected: The private copy still carries the timeout patch, and no unpatched run was found. (`research/docs/AFTER-INGAME.md:77`)
