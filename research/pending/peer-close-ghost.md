---
id: pending-peer-close-ghost
title: Remove a crashed client from other players without a 74-second ghost
area: replication
priority: normal
state: open
blocked_by:
system:
sources: [run-20261224-a-rejoin-crash, finding-2026-12-24-rejoin-crash]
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
