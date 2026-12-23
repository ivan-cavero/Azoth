---
id: pending-tick-timer
title: Stop the Windows timer from delaying the 20 ms tick
area: server-core
priority: normal
state: open
blocked_by:
system:
sources: [docs/archive/logs/status.md:29, docs/plans/worldd-restructure.md:94]
---

Finished when late ticks are rare in a run of 10,000, or the remaining delay is explained.

## Notes

- schedule_overruns roughly equals ticks (3000/6000/9000) from about 15.6 ms Windows timer granularity, although overruns=0 and there is no logical drift. State when collected: STATUS says OS granularity is open; no timeBeginPeriod found in server/crates. (`docs/archive/logs/status.md:29`)
- The ~15.6 ms timer makes schedule_overruns roughly equal the tick count, although there is no logical drift. State when collected: The plan said not to fix it there; STATUS still calls OS granularity open. (`docs/plans/worldd-restructure.md:94`)
