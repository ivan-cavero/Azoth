---
id: pending-third-actor-entry-stuck
title: A client assigned the third actor 1b2c3d4e... stalls at WaitingForPlayerSpawn
area: world-entry
priority: normal
state: done
blocked_by:
system: world-entry
sources: [run-20261226-idle-reentry, run-20261227-actor-guid, run-20261227-actor-guid-parity]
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
- 2026-12-27, [actor-guid live](../runs/run-20261226-third-actor-guid.md): with
  EVERFALL_PEER_ACTORS=1b2c...,0011... fresh A got 1b2c and stalled at WaitingForPlayerSpawn
  120 s (PID 12044), fresh B got 0011 and entered; reversed order, fresh B got 1b2c and
  stalled (PID 15976), fresh A got 0011 and entered. So the GUID itself stops either client,
  not B. Four single-property variants of working 0011 all entered: odd version nibble only,
  last byte high nibble 0 only, both together, and last byte 0a. Which byte/property of 1b2c
  matters is still open; pending not closed.

- 2026-12-27 live ([run](../runs/run-20261227-three-players.md)): V1 variant 00112233445576778899aabbccddeeff entered live as third actor in four sim sessions with A/B in world (session actor=00112233445576778899aabbccddeeff each time); 1b2c not used. A real observer crashed after each simulated leave; B healthy; not closed.

- 2026-12-27 closure note: the observer crashes after sim leave in that run were the shared-character crash
  (sim defaulted to A's character UUID), fixed by 08d88527; third actor V1 itself entered. This pending item
  stays open for 1b2c character/property.

- 2026-12-27 server fix ([run](../runs/run-20261227-actor-guid.md), worktree `actor-guid`,
  uncommitted): actor GUID parity measured as the separator (all known good even first byte; bad
  1b2c and ffeed odd); worldd validates configured GUIDs (rejects odd/zero with clear message) and
  generates unique retail-form even GUIDs per session with no list (N+1 and beyond 16 too), retargeting
  the ladder actor fields only. Workspace tests 656 passed, fmt/clippy clean. Live test pending:
  start worldd without EVERFALL_PEER_ACTORS, two real clients with own characters + four simulated
  own-character clients (6 generated entries) all enter; configured 1b2c on fixed server is rejected
  at start (clear control uses old build for client stall). Pending stays open until live result.


## Closed

- 2026-12-27 ([live parity run](../runs/run-20261227-actor-guid-parity.md), [actor-guid run](../runs/run-20261227-actor-guid.md)): the 1b2c stall is the odd low bit of the actor GUID first byte; its even twin 1a2c... entered live, and six generated even actors (A, B + 4 sims) all entered with no actor list. Server commit 3cad62f5 rejects odd configured GUIDs and emits/generates only even ones; a client still stalls if handed odd 1b2c by an old server.
