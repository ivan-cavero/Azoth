---
id: pending-players-see-each-other
title: Make two clients see each other move in real time
area: replication
priority: next
state: blocked
blocked_by: pending-camera-distance
system:
sources: [docs/archive/logs/roadmap.md:515, user request 2026-12-22]
---

Finished when each client shows the other walking, running, jumping, turning and stopping as
a normal player, smoothly and in the right place, without the shim. Record the measured delay
and position error.

## Notes

- 2026-12-24: B runs, stops and backs away in A (`run-20261224-remote-run`). Left: the wrong place
  when the camera comes close, jumping, smoothness and the delay.
- 2026-12-24: A and B draw each other, and B's body is within 0.04 units of where B stands, before and after a
  walk (`run-20261224-remote-drawn`). Left: the walk animation (the body slides,
  `run-20261224-remote-walk`), which way it faces, running, jumping, smoothness and the delay.
- Second-player acceptance: each of two clients sees the other's body move. Server already sends 0xa4, record 90 and 0xa8 per observer. State when collected: docs/archive/logs/status.md:53: no remote body drawn in the live trial; visibility needs an unresolved client render route or shim. (`docs/archive/logs/roadmap.md:515`)
