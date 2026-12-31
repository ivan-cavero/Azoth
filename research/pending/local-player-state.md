---
id: pending-local-player-state
title: Build the local player's state from the simulation
area: replication
priority: later
state: dropped
blocked_by:
system:
sources: [research/docs/AFTER-INGAME.md:77, research/findings/2026-10-28-local-only-gde-send-gate.md]
---

Finished when the 0x08 stream no longer uses captured variants.

## Notes

- The 0x08 stream runs at 4 Hz by rotating four captured record-1 variants. The plan wants it authored every tick from everfall-sim. State when collected: ladder.rs still rotates captured variants 0x98/0x9a/0x9c/0x9e; only trackedObjectives is replaced. (`research/docs/AFTER-INGAME.md:77`)
- Open question from `finding-2026-10-28-local-only-gde-send-gate`: Does delivering the record-1 metadata bundle clear `entity+0x159`? No non-zero-to-zero transition was captured because the hook attached after spawn.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
