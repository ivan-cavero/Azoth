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
