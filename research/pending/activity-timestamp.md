---
id: pending-activity-timestamp
title: Find what writes the in-game activity time
area: protocol
priority: later
state: dropped
blocked_by:
system:
sources: [research/docs/AFTER-INGAME.md:93]
---

Finished when the writer of the slot at +0xd0 is named, with evidence.

## Notes

- Object at GameConnection+0x1000, slot +0xd0, supplies the InGame activity time aged by FUN_1464470d0. Find the constructor or writer, or probe the slot live. State when collected: The section is partial; I found no later naming of the slot. (`research/docs/AFTER-INGAME.md:93`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
