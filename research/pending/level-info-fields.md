---
id: pending-level-info-fields
title: Name the unknown fields of LevelInfo (0x663)
area: world-entry
priority: later
state: dropped
blocked_by:
system:
sources: [research/atlas/meanings.md:83]
---

Finished when the four floats and the 18 bytes without a consumer have a name, or proof that nothing reads them.

## Notes

- 0x663 floats 2048, 16, 12272, 10250 are consumed by Javelin::SectorDataManager vtable +0x18 via FUN_146449f90. Candidate: sector/level extent rectangle. Its body is not statically reachable. State when collected: They have a consumer but no name; the rectangle is only a candidate. (`research/atlas/meanings.md:83`)
- 0x663 record: u64 at 0x48, 4 bytes at 0x50 and 6 bytes at 0x5c have no consumer found. State when collected: Row says no consumer found and they remain unnamed. (`research/atlas/meanings.md:83`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
