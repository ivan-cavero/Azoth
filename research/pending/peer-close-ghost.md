---
id: pending-peer-close-ghost
title: Remove a crashed client from other players without a 74-second ghost
area: replication
priority: normal
state: open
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
  unchanged 30 s `SILENCE_LIMIT`. Tests green: server workspace including existing everfall-net
  close_notify handshake test, worldd control tests (A-only immediate leave with B active, port
  reuse new generation, stale/foreign/duplicate/malformed/ambiguous rejection, silence
  fallback), standalone worldd ignores stdin control lines, client-manager mailslot round trips
  and real dummy-child exit confirmation; fmt/clippy clean. Simulated launcher check via
  scratch `efm services start world` + external mailslot query got `session probe2 none`.
  Still open: no live game client, no live A/B remote-actor leave measurement (the live 30.5 s
  ghost is not yet measured shortened), crash/74.6 s ghost unchanged. Same-Windows-user trust:
  any same-user process knowing the fixed slot can issue the narrow lookup/conditional close
  (no generic admin; other users denied by DACL).
