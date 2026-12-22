---
id: pending-tick-metrics
title: Measure the slowest ticks and the bytes per player
area: server-core
priority: normal
state: open
blocked_by:
system:
sources: [reports/Plan para acelerar Everfall.md:36]
---

Finished when p99 tick time and bytes per player appear in the server's summary.

## Notes

- Record p99 simulation time, ticks over 20 ms and bytes per player while keeping the 4 and 30 ms transport deadlines. State when collected: The tick summary reports max, average and overruns only; no p99 or bytes per player was found. (`reports/Plan para acelerar Everfall.md:36`)
