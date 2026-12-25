---
id: pending-server-capacity
title: Measure 2,500 active players, then work toward 10,000
area: server-core
priority: later
state: open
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
