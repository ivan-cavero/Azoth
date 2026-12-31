---
id: pending-shared-player-state
title: Decide which record-1 state is shared between players
area: replication
priority: later
state: dropped
blocked_by:
system:
sources: [research/docs/state-application.md:153]
---

Finished when the decision is written, and a test covers two players.

## Notes

- Decide whether the record-1 selection and state are shared across peers or owned per peer. State when collected: The doc says 'decide F5b'; commits cover F5a and F5c only. (`research/docs/state-application.md:153`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
