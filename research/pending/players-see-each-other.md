---
id: pending-players-see-each-other
title: Make two clients see each other move in real time
area: replication
priority: next
state: open
blocked_by:
system:
sources: [docs/archive/logs/roadmap.md:515, user request 2026-12-22]
---

Finished when each client shows the other walking, running, jumping, turning and stopping as
a normal player, smoothly and in the right place, without the shim. Record the measured delay
and position error.

## Notes

- 2026-12-24: jumping, dodging and the inventory show too, 90 to 180 ms late at a steady 20 frames per
  second (`run-20261224-jump-dodge`). The server adds under 1 ms now; the client's own buffer, about 100 ms, is
  the rest. Left: measure it at 60 frames per second, places near walls, falls and climbing.
- 2026-12-24: walking, running, turning, stopping, attacking, blocking and crouching match, about
  0.2 s late, with the place and the height within 0.09 units in 95 % of the steps
  (`run-20261224-input-timeline`). Left: jumping and dodging
  ([remote-motion-actions-gaps](remote-motion-actions-gaps.md)).
- 2026-12-24: B runs, stops and backs away in A (`run-20261224-remote-run`). Left: the wrong place
  when the camera comes close, jumping, smoothness and the delay.
- 2026-12-24: A and B draw each other, and B's body is within 0.04 units of where B stands, before and after a
  walk (`run-20261224-remote-drawn`). Left: the walk animation (the body slides,
  `run-20261224-remote-walk`), which way it faces, running, jumping, smoothness and the delay.
- Second-player acceptance: each of two clients sees the other's body move. Server already sends 0xa4, record 90 and 0xa8 per observer. State when collected: docs/archive/logs/status.md:53: no remote body drawn in the live trial; visibility needs an unresolved client render route or shim. (`docs/archive/logs/roadmap.md:515`)
