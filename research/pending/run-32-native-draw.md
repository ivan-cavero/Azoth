---
id: pending-run-32-native-draw
title: Repeat the one time a remote body was drawn without the shim
area: replication
priority: later
state: dropped
blocked_by:
system:
sources: [docs/archive/logs/status.md:59, research/docs/state-application.md:182]
---

Finished when the condition is known and gives the same result three times.

## Notes

- fe77 was drawn in T-pose at position B [9350.46,2752.1614] without writes A/E. Run 46 and four fresh sessions (49/51/52/53) did not reproduce it. State when collected: STATUS says the native condition was not reproduced. (`docs/archive/logs/status.md:59`)
- In run-32 fe77 was drawn in T-pose without the A/E shim, at position B. Four fresh sessions and run-46 did not reproduce the condition. State when collected: The section says the native condition was not reproduced. (`research/docs/state-application.md:182`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
