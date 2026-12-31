---
id: pending-server-capacity
title: Measure 2,500 active players, then work toward 10,000
area: server-core
priority: later
state: dropped
blocked_by:
system:
sources: [docs/archive/logs/roadmap.md:332]
---

Finished when a sustained load has a run with hardware, latency, tick times and memory.

## Notes

- 2026-12-24, the owner's goal stays 10,000 in one world, spread over the map. It comes after a complete
  server. Known limits, computed or read in the code, not load-tested:
  1. Traffic: a state is about 680 bytes, 20 times per second. 10,000 players who each see 50 need about
     6.8 GB/s. With 100 bytes and 5 per second on average it is about 250 MB/s.
  2. Sight: every player is compared with every other in each tick, 100 million pairs. Needs map cells.
  3. Receiving: `Server::step` goes through every connection for each datagram. It should touch one.
  4. One thread runs the world: see `pending-server-zones-layers`.
- First step when it starts: simulated players that connect with real DTLS, 100, then 500, then 1,000.
- Run a sustained representative load as defined in ARCHITECTURE.md and record hardware, workload, latency, tick deadlines, bandwidth, CPU, memory and reconnect results before claiming capacity. State when collected: STATUS.md records at most two live clients. (`docs/archive/logs/roadmap.md:332`)
- 2026-12-26, slots per observer. A client keeps one slot for each remote actor it draws, so the limit is on
  who is near, not on the 10,000 in the world. The server now gives slots 90 to 127: 38 others at most.
  - Slot ids are 16 bits, and the client's slot table looks like 65,536 entries (inferred from the field offsets in
    [finding](../findings/2026-12-26-remote-actor-visual-removal-trigger.md), not read live).
  - Before 50 players near each other: encode record ids above 127, which the client reads as a varint and our
    `Bundle` writes as one byte. Check a two-byte id with a real client first.
  - Above some number near one player, choose who is drawn: group, enemies and nearest first. Not designed yet.
- Rules for new code until then: work per player grows with who is near, not with who is connected; state per
  observer has a limit; no full pass over all players in a new system.
- Order: map cells and a receive that touches one connection (limits 2 and 3), then smaller and fewer states
  (limit 1), then [zones and layers](server-zones-layers.md). Measure before and after each with
  [simulated clients](simulated-clients.md) already checked against a real one.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
