---
id: pending-gathering-depletion
title: Make a gathered resource run out
area: world-content
priority: later
state: dropped
blocked_by:
system:
sources: [docs/archive/logs/roadmap.md:533]
---

Finished when the node stops being gatherable because the server says so.

## Notes

- Reflect depletion through GatherableControllerComponentReplicatedState / GatheringComponentReplicatedState. Acceptance: a gathered node stops repeating because the server reflected the state back. State when collected: No later completion found in STATUS.md or the commit list reviewed. (`docs/archive/logs/roadmap.md:533`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
