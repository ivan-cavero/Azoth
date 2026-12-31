---
id: pending-input-focus-messages
title: Find which focus messages the camera needs
area: client-manager
priority: later
state: dropped
blocked_by:
system:
sources: [research/atlas/meanings.md:4791]
---

Finished when each message has been removed on its own and the result recorded.

## Notes

- Determine whether WM_ACTIVATE (0x14713686C), WM_SETFOCUS (0x1471368E4) or both are needed, and whether the GetForegroundWindow redirect is still needed with them. State when collected: The section says this was not separated. (`research/atlas/meanings.md:4791`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
