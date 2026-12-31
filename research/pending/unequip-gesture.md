---
id: pending-unequip-gesture
title: Find what the player does to send an unequip (0xf38)
area: inventory
priority: later
state: dropped
blocked_by:
system:
sources: [research/docs/INTERACTION-DECOMP-PLAN.md:162]
---

Finished when a live 0xf38 has been recorded with the action that caused it.

## Notes

- The 29-byte layout is static only. Double-clicking the equipped weapon and dragging it to the grid composed nothing. State when collected: Atlas line 2776: the UI trigger is still unidentified; evidence is partial. (`research/docs/INTERACTION-DECOMP-PLAN.md:162`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
