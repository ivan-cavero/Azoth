---
id: pending-peer-close-ghost
title: Remove a crashed client from other players without a 74-second ghost
area: replication
priority: next
state: done
blocked_by:
system:
sources: [run-20261224-a-rejoin-crash, finding-2026-12-24-rejoin-crash, run-20261226-peer-close-ghost]
---

Finished when a client process that dies without close notify disappears from other players within
a few seconds (or the server closes its transport), with a measured run.

## Notes

- 2026-12-24: A fatal error at 09:56:41.284Z; server closed the peer only at 09:57:55.871Z
  (`Closed: silent for 30 s peer 127.0.0.1:27001`) and sent `remote-actor leave actor=0a1b...`
  to B at 09:57:55.882Z, 74.6 s later. B kept drawing A until that leave.
- Investigate why the server needed 74.6 s (fatal dialog/process lifetime plus the 30 s silence
  window) and whether transport close or shorter timeout can be used without dropping live clients.

- 2026-12-24: closing A cleanly from the manager (`Close requested` at 1798107758342) also left
  it visible to B until `Closed: silent for 30 s` at 1798107788847 (30.5 s). `SILENCE_LIMIT` in
  `server/crates/everfall-net/src/server.rs` is 30 s because live clients were measured silent up
  to 13.7 s under load; a peer that sends `close_notify` is removed immediately. Next: find why
  the closed client sends no `close_notify`, or lower the fallback with a measured margin.

## Progress (2026-12-26)

- Done: `efm close` posts `WM_CLOSE`; no saved server log has a `close_notify` from a closed
  client, so the client exits without a DTLS alert. All saved worldd/netd logs with
  `datagram received` show a largest client datagram gap of 0.947 s
  (`run-20261223-efm-live`), not 13.7 s (that number is the late bodyless-signal range in
  `research/docs/AFTER-INGAME.md:60`). Lowered `SILENCE_LIMIT` from 30 s to 10 s: tenfold margin
  over the measured gap and equal to the client's own 10 s transport silence error. Reason and
  tradeoff are in [finding](../findings/2026-12-26-close-silence-limit-and-rejoin-diagnostics.md);
  unit tests cover 9 s staying and 10 s closing
  ([run](../runs/run-20261226-close-timeout-and-rejoin-diagnostics.md)).
- Consequence: a closed or crashed peer that stops sending is dropped in ~10.5 s instead of
  30.5 s; a fatal dialog time before the socket stops still adds on top.
- Next live test: with A and B in world, `efm close A` and confirm B logs `remote-actor leave`
  at ~10.5 s and worldd logs `Closed: silent for 10 s`; then kill A without closing and confirm
  the same. During a healthy two-client run under load, confirm no `silent for 10 s` appears.

- 2026-12-26: log audit (`run-20261226-peer-close-ghost`). Clean close sends no DTLS
  `close_notify` (0 lines in 2,765,516-line world.log) and no app-level leave; after
  `Close requested` 10:22:38.342Z A's last datagram is 10:22:38.845881Z and
  `Closed: silent for 30 s` fires at 10:23:08.8478626Z = 30.002 s after it (30.505 s
  after Close requested); leave to B follows 4.6 ms later. Live-silence sweep: healthy
  max 2.137 s; crashed A hung 3.228 s + 13.043 s before its last datagram; 13.7 s stays
  the recorded worst. 30 s is ~2.2x that, so 20 s (6.3 s margin) is not justified and
  would still leave a 20.5 s ghost; `SILENCE_LIMIT` stays 30 s. Transport close is not
  available in everfall-net: 30 s of resends to the dead peer never errored, and
  Windows `WSAECONNRESET` on the shared socket cannot attribute the peer. The added
  factor-2 test was removed; replaced by real `close_notify` behavior test
  `a_client_close_notify_closes_only_that_peer` in
  `server/crates/everfall-net/tests/handshake.rs` (11 unit + 6 handshake pass, fmt
  and clippy clean). Blocker confirmed by code audit: efm and worldd have no
  authorized local control channel with unambiguous session association and process
  exit confirmation. Worldd listens only on DTLS UDP, stdin is null, and the only
  file input is the movement-force position lever (not written by efm); efm's close
  only posts `WM_CLOSE` and logs `Close requested` without waiting for exit;
  `restart` waits only for its own relaunch; `services::end` kills the whole
  worldd process. Session addresses (127.0.0.1:2700x) and PIDs are reusable, so
  neither can be the association. Missing change is outside everfall-net: client
  close_notify/leave on shutdown or an approved authenticated efm-to-worldd channel
  (crashes still need a real transport/OS peer-death signal), then a measured live
  run.

- 2026-12-26: implemented (simulated validation only, run-20261226-world-control-channel;
  finding-2026-12-26-local-world-control-channel). Local efm<->worldd control uses an
  owner-only inherited mailslot (no new port, no persistent secret, only owner/SYSTEM DACL):
  worldd gets its server handle as stdin under `EVERFALL_WORLD_CONTROL=1`; efm creates a
  per-request reply slot and exchanges only `session <token> <port>` and `close <token>
  <instance> <generation>`. Worldd assigns each session a never-reused `generation` and a
  process `instance`, rejects stale/duplicate/foreign/ambiguous/malformed orders and logs
  `Closed: control close ...`; normal `world_tick` `refresh_remote_actors` queues the
  individual `remote-actor leave` for other observers (B stays active). `efm close` holds
  the verified client process handle, requires its single unshared game UDP port, queries the
  port's `(instance, generation)` while alive, posts `WM_CLOSE` as before, waits up to 10 s
  for `WaitForSingleObject` on that exact process handle, and only after real exit sends the
  generation-conditional close; missing control/unconfirmed exit/rejection falls back to the
  pre-integration 30 s `SILENCE_LIMIT`. Tests green: server workspace including existing everfall-net
  close_notify handshake test, worldd control tests (A-only immediate leave with B active, port
  reuse new generation, stale/foreign/duplicate/malformed/ambiguous rejection, silence
  fallback), standalone worldd ignores stdin control lines, client-manager mailslot round trips
  and real dummy-child exit confirmation; fmt/clippy clean. Simulated launcher check via
  scratch `efm services start world` + external mailslot query got `session probe2 none`.
  Still open: no live game client, no live A/B remote-actor leave measurement (the live 30.5 s
  ghost is not yet measured shortened), crash/74.6 s ghost unchanged. Same-Windows-user trust:
  any same-user process knowing the fixed slot can issue the narrow lookup/conditional close
  (no generic admin; other users denied by DACL).

- Integration: the merged fallback is 10 s of silence. The 30 s timings above are historical. Test clean manager exit separately from timeout and crash, including a healthy peer under load.

- 2026-12-26, [live A/B](../runs/run-20261226-live-close-rejoin.md): Both generations removed individually, but A still drew B 38.75 s after the leave log. Trace delivery and client removal before changing the timeout.

- Player recollection (unverified): an interrupted connection could leave the actor in
  world and vulnerable for a grace period; menu logout or process termination appeared
  to remove it. Compare menu logout, managed close, forced exit and temporary network
  loss separately. Measure visibility, server presence, damage eligibility and recovery
  independently. No grace duration established. The live test covered managed close only.

- 2026-12-26: [send and ACK reconstruction](../findings/2026-12-26-leave-delivered-acked-not-removed.md)
  and [client handler](../findings/2026-12-26-client-actor-removal.md) separate routing
  from visual removal. The stock 0xa8 branch erases routing authorization only.
  Next identify what initiates removal of the remote body and nameplate. Confirm
  the two paths separately in a live observer before changing server behavior.

- [Range test](../runs/run-20261226-live-range-exit.md): both clients online, zero nearby
  actors, yet A saw stale B at +161.25 s. Re-entry cleared the old spot.
  Reproduce without restarting clients by crossing 50 units and approaching
  the last replicated point while the other player keeps moving away.

- [Standalone control](../atlas/ontology/concepts/msg.replication-control.json):
  the two header fields are now identified as sequence and client context instance.
  Confirm their session values and ordering before sending. The optional encoding
  alone does not establish that omission passes the port's sequence check.

- [Embedded control layout](../findings/2026-12-26-state-bundle-0x08-serialization-control.md):
  the two trailing zeros are empty stop and total counts. The embedded list is
  limited to 100 entries. Use a normal state update
  without the departing actor for the first live trial. No nonempty list has
  been observed in the sanitized captures; visual removal remains untested.

- [Static removal candidate](../findings/2026-12-26-remote-actor-visual-removal-trigger.md):
  ReplicationControl stop clears the portrayal slot. Verify the named header
  values in the active session before encoding. Bind to the observer's actual
  remote interest ID (90 in this trial only). Check entity and nameplate removal
  on both range exit and close; downstream visual teardown remains unproven.

- [Port sequence and context](../findings/2026-12-26-port-seq-context-existing-state.md):
  the exact sequence and the ordinary bundle counter are separate. Check the
  expected sequence and level context after entry and immediately before leave.
  Reset initializes the exact counter to 1; intervening messages may consume it.

- [Remaining flags](../findings/2026-12-26-state-bundle-flags-and-piggyback-stop.md): a normal bundle can
  carry the stop next to other records, with the header bytes we already send. The departing
  record must not be in that bundle. No existing read-only probe shows whether the client entity is gone.

## Closed

- 2026-12-26: a player who leaves by distance, by `efm close` or by silence disappears from the other client, body and
  name, 19 to 51 ms after the server's leave, and comes back once
  ([run](../runs/run-20261226-live-stop-removal.md),
  [finding](../findings/2026-12-26-stop-list-removes-the-remote-player.md)). A silent client is still noticed only after 10 s.
- Left for [client-rejoin-crash](client-rejoin-crash.md): a killed process, a network cut and the grace period.
