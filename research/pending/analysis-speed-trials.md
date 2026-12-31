---
id: pending-analysis-speed-trials
title: Measure which way of analysing the binary is fastest
area: reverse
priority: later
state: dropped
blocked_by:
system:
sources: [docs/archive/acceleration-plan-2026-12-19/report.md:44, docs/archive/acceleration-plan-2026-12-19/report.md:46, docs/archive/acceleration-plan-2026-12-19/xunlei.md:43]
---

Finished when the three trials have results, or are dropped because Zword already answers in seconds.

## Notes

- 30-minute trial: three queries per mode on a known function, with startup, total time, peak memory, errors and matching output. Keep serve mode only if it pays off. State when collected: estatica.md says the protocol was not run; no results were found. (`docs/archive/acceleration-plan-2026-12-19/report.md:44`)
- Compare ten lookups reloading xrefmap.json each time (about 281 ms per load) with one load for all ten. State when collected: Only the load time was measured; the full comparison is pending. (`docs/archive/acceleration-plan-2026-12-19/report.md:46`)
- Compare with the current method: time to validation, human minutes, errors and cost, separating cache from generation. State when collected: Proposed only; no result was found. (`docs/archive/acceleration-plan-2026-12-19/xunlei.md:43`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
