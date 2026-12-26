---
id: pending-third-actor-entry-stuck
title: A client assigned the third actor 1b2c3d4e... stalls at WaitingForPlayerSpawn
area: world-entry
priority: normal
state: open
blocked_by:
system: world-entry
sources: [run-20261226-idle-reentry]
---

Finished when a fresh client process assigned actor 1b2c3d4e5f60718293a4b5c6d7e8f90a completes
spawning to InGame with A in the world.

## Notes

- 2026-12-26: With `EVERFALL_PEER_ACTORS` set to three actors, B re-entry from the menu got
  `session actor=1b2c3d4e5f60718293a4b5c6d7e8f90a` twice and timed out after 120 s:
  PID 28908 at 17:39:33Z -> `17:41:34.384Z State(WaitingForPlayerSpawn) is timeout` and PID 5872
  at 18:32:09Z -> `18:34:09.272Z` timeout. Both logged `LevelInfoChanged ... changing` and
  `Calling clientContext->Initialize` (so the old dedup/null-context fault did not recur),
  `ProcessPendingReliableMsgQueue processing 2 messages`, and never `GDERenderManager Init()`.
- Fresh process too: at 19:34:54Z fresh B PID 6464 got actor 1b2c3d4e..., logged
  `19:34:54.990Z LevelInfoChanged`, `19:34:55.145Z Calling clientContext->Initialize` (context
  id 0 -> 1), and timed out `19:36:55.354Z connection_player_timeout`; black loading screen.
  Same world and A PID 412 alive; A never crashed.
- Ruled out: same-process reuse (fresh PID fails); absence of A (two-actor fresh B with A in
  world worked at 19:16:57Z-19:17:00Z); actor 0011/0a1b ladders (both work fresh and on
  re-entry); the 0x663 dedup key (LevelInfoChanged + Initialize appear, fresh client id 0);
  relay/port mapping (same downstream 27001 -> upstream 57287 succeeded as 0a1b at 19:16:57
  and failed as 1b2c at 19:34:54); WorldId (successes and failures both saw different IDs from
  the gateway).
- Cause unknown; not investigated in the ladder bytes. The default two actors re-entry works
  (run-20261226-idle-reentry). Not fixed.
