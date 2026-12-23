---
id: pending-remote-animation
title: Find what moves remote bodies out of the T-pose
area: replication
priority: next
state: open
blocked_by:
system:
sources: [docs/archive/logs/status.md:63, research/docs/state-application.md:184]
---

Finished when the writer of helper+0x240 is known and a remote body plays a walk.

## Notes

- Use a bounded MemoryAccessMonitor or watchpoint to capture the writer. Static candidate is FUN_146c01800, with no direct callers. Remote value is frozen at 2 while local runs 353 to 714; then test animation. State when collected: Next (a); docs/archive/logs/status.md:59 says the watchpoint failed and no runtime VA was captured. (`docs/archive/logs/status.md:63`)
- Remote bodies stay in bind/T-pose with helper+0x240 stuck at 2. Static writer candidate FUN_146c01800 has no direct callers, and the watchpoint failed. State when collected: STATUS Next (a) lists it. (`research/docs/state-application.md:184`)
