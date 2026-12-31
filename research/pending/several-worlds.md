---
id: pending-several-worlds
title: Run several worlds and choose one for each client
area: gateway
priority: later
state: dropped
blocked_by:
system:
sources: [docs/plans/client-manager.md:230]
---

Finished when two servers with their own port and data run together, and each session goes to the chosen one.

## Notes

- P1: several everfall-worldd processes with their own port, data and logs. All five worlds in worlds.json point to 9000 and AZOTH_REP_ADDRESS is global, so assignment must be per session. State when collected: registry.py still applies the global AZOTH_REP_ADDRESS override. (`docs/plans/client-manager.md:230`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
