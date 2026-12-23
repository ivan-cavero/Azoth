---
id: pending-players-see-each-other
title: Make two clients see each other move in real time
area: replication
priority: next
state: blocked
blocked_by: pending-remote-render-route and pending-remote-animation
system:
sources: [docs/archive/logs/roadmap.md:515, user request 2026-12-22]
---

Finished when each client shows the other walking, running, jumping, turning and stopping as
a normal player, smoothly and in the right place, without the shim. Record the measured delay
and position error.

## Notes

- Second-player acceptance: each of two clients sees the other's body move. Server already sends 0xa4, record 90 and 0xa8 per observer. State when collected: docs/archive/logs/status.md:53: no remote body drawn in the live trial; visibility needs an unresolved client render route or shim. (`docs/archive/logs/roadmap.md:515`)
