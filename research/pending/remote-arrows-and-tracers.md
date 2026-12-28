---
id: pending-remote-arrows-and-tracers
title: Show arrows and tracers to the other player
area: replication
priority: normal
state: open
blocked_by:
system:
sources: [user request 2026-12-28, run-20261228-final-live, pending-server-side-shots]
---

Finished when another client sees an arrow leave the bow or a shot tracer from the musket, blunderbuss and magic weapons, fired by a player, in the same direction and at the same moment as the owner's client.

## Notes

- User report, 2026-12-28: arrows and tracers are not shown to others.
- The server sends no projectile today (`pending-server-side-shots`); the animation fix only plays the owner's shot sequence on the remote body.
