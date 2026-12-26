---
id: pending-client-rejoin-crash
title: Find and fix the client crash when a remote actor re-enters the world
area: replication
priority: next
state: open
blocked_by:
system:
sources: [finding-2026-12-24-rejoin-crash, run-20261224-a-rejoin-crash]
---

Finished when a client that stays in the world survives another player leaving and re-entering,
with a fresh run and no `C3DEngine::RegisterEntity` assertion.

## Notes

- 2026-12-24: A crashed 122 ms after remote-actor enter for the returning B (finding-2026-12-24-rejoin-crash).
  Same server and fresh A did not crash.
- The server currently sends remote-actor leave on timeout, then remote-actor enter on reconnect.
  Verify whether a double enter/leave or a client-side network-thread registration is involved.

## Progress (2026-12-25)

- Not changed: the entry state machine analysis (finding-2026-12-25-entry-states-and-limits) places this crash after
  the client was already InGame, 122 ms after remote actor enter; not a rung/order problem. Still open, not tested.

## Progress (2026-12-26)

- Source review of `Sessions::connect/remove`, `sessions/remote.rs::refresh_remote_actors/show`
  and `rep/stream.rs::queue_remote_change`: leave is queued before a returning actor's presence,
  a reconnect before the tick still keeps `Absent` then `Present`, and an unchanged refresh does
  not emit a second enter. No server-side order bug found; behavior not changed blindly.
- Added diagnostic: `PeerState::seen_actors` and a `remote-actor rejoin actor=<hex>` line
  immediately before the unchanged `remote-actor enter` line when an observer sees an actor it
  was shown before. Test `rejoined_actor_is_logged_and_refreshes_do_not_repeat_enter` covers
  first sight, leave before rejoin, rejoin before enter and no repeated enter
  ([run](../runs/run-20261226-close-timeout-and-rejoin-diagnostics.md),
  [finding](../findings/2026-12-26-close-silence-limit-and-rejoin-diagnostics.md)).
- Next live test: keep A in world, let B leave/close, restart B and re-enter; check worldd log for
  `remote-actor rejoin actor=001122...` before `remote-actor enter`. If A crashes again, save A's
  Game.log and crash timestamp next to that line to tell a previously-seen-actor rejoin from a
  first-time enter. Actor reuse after B leaves is verified in `sessions.rs` test
  `reconnect_reuses_the_free_actor_when_the_other_player_stays`.