---
id: pending-efm-in-world-late-after-reconnect
title: efm says loading_world for up to 60 s after a client reconnects by itself
area: client-manager
priority: normal
state: open
blocked_by:
system:
sources: [run-20261228-slow-network-entry-live]
---

Finished when efm reports in_world within about 2 s of the loading screen going away after an
automatic reconnect, checked with pictures, and first entries keep their present timing.

## Notes

- Measured ([run](../runs/run-20261228-slow-network-entry-live.md), c15e): the world was on screen
  5.15 s after the cut and the player walked at once, but efm said loading_world until +43.24 s.
- Cause: `stages` in `platform/client-manager/src/progress.rs` waits for a `worlds.override.json`
  line after InGame. After a reconnect the client next reads that file 60.1 s after its previous
  read (5 of 5), so the delay depends on when the cut happened.
- Affects any wait on in_world after a reconnect, and the times taken from it.
- Next: find another sign that loading ended. In c15e the first adopted input sample reached the
  world log at 06:10:09.936, between the last loading picture and the first world picture. That is
  one case, so it is a candidate and not yet a rule.
