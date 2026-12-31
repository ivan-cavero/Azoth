---
id: pending-time-reply-actor
title: Put the player's own actor in the time replies
area: protocol
priority: later
state: dropped
blocked_by:
system:
sources: [research/docs/AFTER-INGAME.md:74]
---

Finished when 0x1096 and 0x1097 carry the session's actor, with a test.

## Notes

- The 0x1096/0x1097 replies use the constant TIME_ACTOR_WORD0 0xbf85314bbc4a951a instead of the peer's own actor. State when collected: The constant is still in everfall-worldd (now `outbound.rs`), although actors are now assigned per peer. (`research/docs/AFTER-INGAME.md:74`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
