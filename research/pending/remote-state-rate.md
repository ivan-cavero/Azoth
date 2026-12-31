---
id: pending-remote-state-rate
title: Keep 20 states per second for each player in sight affordable with many players
area: replication
priority: later
state: dropped
blocked_by:
system: scale-soak
sources: [finding-2026-12-24-others-play-a-player-late]
---

Finished when the traffic and tick time are measured with 50 players in sight of each other, and
the rate either stays or drops without changing how late a client shows others.

## Notes

- 2026-12-24, synthetic, release build, everyone in sight of everyone, without rendering, encryption or
  sending. One step comes 20 times per second from each player:

  | Players | World tick p50 / p99 | One step p50 / p99 | Work per 20 ms |
  | --- | --- | --- | --- |
  | 50 | 0.3 / 0.8 ms | 0.04 / 0.08 ms | about 1.1 ms |
  | 100 | 2.0 / 3.0 ms | 0.09 / 0.18 ms | about 5.5 ms |
  | 200 | 10.5 / 12.7 ms | 0.25 / 0.51 ms | about 30 ms, too much |

  The traffic ends sooner: a state is about 680 bytes, so 100 players in sight of each other need about
  135 MB/s. Next: fewer states for players far away, smaller states, and no full pass in each tick.
- 2026-12-24: each step of a player goes to every observer, also at rest. With 4 states per second
  at rest the client showed others 200 to 420 ms late, and the change made a run look uneven.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
