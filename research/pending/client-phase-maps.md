---
id: pending-client-phase-maps
title: Finish the map of each screen, from launch to the world
area: reverse
priority: later
state: dropped
blocked_by:
system:
sources: [research/docs/DECOMP-PLAN.md:45, research/docs/DECOMP-PLAN.md:47, research/docs/DECOMP-PLAN.md:48, research/docs/DECOMP-PLAN.md:49, research/docs/DECOMP-PLAN.md:52]
---

Finished when each of the five phases has its messages, transitions and functions recorded.

## Notes

- Decompile engine startup, services init, the any-key gate and settings bootstrap. Record the message contract, state transitions and function table. State when collected: The campaign manifest lists targets; I found no completion mark. (`research/docs/DECOMP-PLAN.md:45`)
- Steam auth handoff, gateway queue ticket and login RMI chain, with contract and transitions in the atlas. State when collected: HTTP routes are inventoried, but no phase completion mark was found. (`research/docs/DECOMP-PLAN.md:47`)
- Server list request and response, and the selection commit. State when collected: The atlas says worlds/list has no captured body; no completion mark was found. (`research/docs/DECOMP-PLAN.md:48`)
- List, create, delete and appearance data. State when collected: The atlas says the characters list, create and validator bodies are uncaptured. (`research/docs/DECOMP-PLAN.md:49`)
- Movement and physics authority, interaction, menus and zoning. State when collected: Movement validation exists, but interaction and zoning remain partial. (`research/docs/DECOMP-PLAN.md:52`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
