---
id: pending-time-of-day-unit
title: Find the unit and origin of time_of_day (0x1096)
area: protocol
priority: later
state: dropped
blocked_by:
system:
sources: [docs/archive/logs/carrier-inbound.md:296, research/atlas/meanings.md:4631, research/atlas/meanings.md:4641, research/findings/2026-11-09-time-syncs-0x1096-0x1097.md]
---

Finished when a client read or a second sample fixes both, and its relation to the 0x14f counter is measured.

## Notes

- L18: 0x1096 time_of_day has no measured unit or epoch (ns since about 2000-06-02 is only arithmetic). WorldClock uses the captured origin as a chosen value. State when collected: meanings.md:4631 and 4654 still say the axis is not established and the field is layout-only. (`docs/archive/logs/carrier-inbound.md:296`)
- 0x1096 time_of_day u64 (sample 830808248302084279) is layout-only. Nanoseconds from about 2000-06-02 is a hypothesis. Needs a client-side read or a second sample. State when collected: everfall-sim clock.rs still says the unit and epoch are not measured. A second official sample would help but is not the only route. (`research/atlas/meanings.md:4631`)
- The 0x14f 48-bit counter is uptime-like (155479.881 s at first sample). Its relation to 0x1096 time_of_day is not measured. State when collected: The section states no relation between the two is measured. (`research/atlas/meanings.md:4641`)
- Open question from `finding-2026-11-09-time-syncs-0x1096-0x1097`: The 0x1096 field names are based on measured values, not on client struct member names that were read.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
