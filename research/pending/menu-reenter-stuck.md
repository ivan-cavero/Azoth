---
id: pending-menu-reenter-stuck
title: Let a client that returned to the menu enter the world again without restarting the process
area: world-entry
priority: next
state: done
blocked_by:
system: world-entry
sources: [run-20261224-menu-reenter-stuck, finding-2026-12-24-menu-reenter-stuck, finding-2026-12-25-level-context-key-per-connection, run-20261226-idle-reentry]
---

Finished when a client that has left the world by the idle timeout can choose Play in the menu
again, complete loading, move, and appear to another client, with a recorded run and no process
restart.

## Notes

- 2026-12-24: B (PID 27564) registered (Connected, session actor, registration answered) but sent
  no 0x635 input; Game.log repeated ReceiveStateBundle skipped because clientContext == nullptr.
  A in the same world entered fine. See finding-2026-12-24-menu-reenter-stuck.
- Workaround: restart the client process (efm restart B after the person releases it).
- Next: capture the server->client records sent between registration answered and the first the
  fresh vs reused client consumes; find the readiness request the fresh client sends that the
  reused one does not.

## Progress (2026-12-25)

- Done (static, build 30fe6461, [finding](../findings/2026-12-25-menu-reenter-dedup-key.md)): Reset 0x146464800
  clears +0x1A0/+0x1A1/+0x1A2 but not dedup key +0x198 or flag +0x190. Handler 0x663 returns early when the
  key matches +0x198; the server replays the captured key.
- Not checked: a different level_context_key in a second connection; another early return by 0x1463e5570.
- Next question: does a fresh key per session restore "LevelInfoChanged ... changing" and
  "Calling clientContext->Initialize" on re-entry? Live: read base+0x198 before/after Reset and 0x663, and verify
  the log and 0x635 after changing the key.
### Progress round 2 (2026-12-25, static build 30fe6461)

- Confirmed statically: 0x663 handler slot 2 of vtable 0x1484fdb78 through adapter 0x149f69360 (0x14647c2a0
  uses vbtable +0x14, slot +0x10). The 0x65c handler is slot 0 of the same vtable; 0x651 (state 12->13)
  is a separate subobject 0x1484fdb48. Dedup key +0x198 / Reset 0x146464800 remains the working cause;
  live re-entry with a fresh level_context_key still untested.

### Progress round 3 (2026-12-25, server code + tests)

- Done ([finding](../findings/2026-12-25-level-context-key-per-connection.md),
  [run](../runs/run-20261225-world-entry-fixes.md)): `PostV3Ladder::set_level_context_key` re-encodes
  only the `0x663` `level_context_key` field (last 8 body bytes) and replaces its single planned record,
  keeping level name/path/bounds and rung position unchanged. `Sessions::connect` leaves the first
  ladder-connected session's captured key byte-for-byte unchanged (first entry unchanged) and gives
  every later connection a fresh time-seeded counter key. Tests prove only that field changes, the
  first entry keeps `000000c17f9be48f`, and a reconnect gets a different key; full touched-crate tests
  and clippy pass.
- Not tested: live menu re-entry; the client logs `LevelInfoChanged ... changing` and
  `Calling clientContext->Initialize`, first `0x635` and movement after re-entry are unmeasured. The
  other early return at `0x1463e5570` and a still-open client meeting a restarted server's first
  captured key remain untested.
- Next question: live re-entry by the same client process after the idle timeout now sends a fresh
  `0x663` key; capture `Game.log`, `world.log`, `efm status` and a picture, and confirm the changing /
  Initialize lines, a position, `0x635` input and appearance to another client without restarting.

## Closed

- 2026-12-26 (two default actors, B's own actor 0a1b2c3d4e...): B PID 26024 left by its real
  20-minute idle timer at 19:01:35.640Z and chose Play again at 19:02:46.717Z in the SAME
  process. Server assigned `session actor=0a1b2c3d4e5f60718293a4b5c6d7e8f9` at 19:02:48.869Z;
  Game.log `19:02:49.241Z LevelInfoChanged ... changing`, `19:02:49.377Z Calling clientContext->Initialize`,
  `19:02:54.685Z player spawn succeeds, in game`; A in the world saw `remote-actor rejoin` + `enter`
  at 19:03:15.051Z; server got `type=0x635` at 19:03:24.763Z; B walked and A saw the moves from
  19:04:18.018Z. Also A PID 16220 same-process re-entry at 18:06:20.967Z alone. Run:
  [run-20261226-idle-reentry](../runs/run-20261226-idle-reentry.md).
- Caveat: a third actor 1b2c3d4e... (configured only for testing) still stalls in
  WaitingForPlayerSpawn, even in a fresh process: [pending-third-actor-entry-stuck](third-actor-entry-stuck.md).
  Position is reset to the spawn point on return: [pending-reentry-position-not-kept](reentry-position-not-kept.md).
