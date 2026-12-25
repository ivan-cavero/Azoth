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