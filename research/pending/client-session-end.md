---
id: pending-client-session-end
title: Find what makes the client end a session on its own
area: protocol
priority: later
state: dropped
blocked_by:
system:
sources: [docs/archive/logs/roadmap.md:545, .azoth/NIGHT-PLAN.md:116]
---

Finished when the caller of the teardown is known and a session can be ended or kept on purpose.

## Notes

- Graceful SM_DISCONNECT seen at 1h06m33s, but another session ran 1h24m06s, so it is no fixed timer. Anchors FUN_146420610, FUN_146444b10, FUN_141004100, FUN_146460240 had zero hits; FUN_14643e4a0 is not the consumer. State when collected: Known gap 4 (line 586) still calls it unexplained; no later answer found. (`docs/archive/logs/roadmap.md:545`)
- The next step was to hook CGame::ActorContainerDisconnect for its caller after exits at exactly 20 minutes. State when collected: ROADMAP refutes a fixed timer (an 84-minute run survived) but still asks what arms the teardown. (`.azoth/NIGHT-PLAN.md:116`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
