---
id: pending-slow-client-place
title: Keep the place of a player whose client draws ten or five times a second
area: replication
priority: normal
state: open
blocked_by:
system: remote-players
sources: [finding-2026-12-28-moves-last-client-steps, pending-camera-distance, user request 2026-12-28]
---

Such a client sends the same camera in two or four steps while its keys go on. In replayed recordings made slow this way a standing player
is over 0.5 m off for up to 41 % of the time. It is the same without any jitter, so timing is not the cause.

Finished when a recording of a real client at 10 and at 5 pictures a second stays within 0.5 m at rest for 99 % of the time.

## Notes

- Record a real slow client first: the recordings used here are normal ones with the camera held.
- A player who runs through a network cut of 5 s has the same trouble, up to 1.8 m in a test: one camera shows many steps.
