---
id: pending-mounts
title: Enable mounts and confirm the order of the messages
area: world-content
priority: later
state: dropped
blocked_by:
system:
sources: [research/docs/INTERACTION-DECOMP-PLAN.md:91]
---

Finished when a player summons and dismisses a mount.

## Notes

- Send client-facet OnEnableMounts 0xabd, then read SummonMount 0x1676 (head-only, 16 B). DismissMount 0x1677 and change 0x15f3 also lack live records. State when collected: The atlas decodes the client requests statically only; no mount enable was found in the server. (`research/docs/INTERACTION-DECOMP-PLAN.md:91`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
