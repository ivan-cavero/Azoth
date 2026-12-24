---
id: pending-remote-animation
title: Find what moves remote bodies out of the T-pose
area: replication
priority: next
state: done
blocked_by:
system:
sources: [docs/archive/logs/status.md:63, research/docs/state-application.md:184]
---

Finished when the writer of helper+0x240 is known and a remote body plays a walk.

## Notes

- Writer found 2026-12-24: `inc dword ptr [rbx+240h]` at RVA `0x6e65983` in
  `0x146e65660` (`vtable_1485c2850::slot_30`), reached from `0x140d69080` at
  `0x140d696b0`; local live catch with `everfall-probe watch-write --target local
  --offset 0x240`. Caller chain includes `0x140cd9340` (job callback) and
  `0x140cdd7e0` (animation manager update). See
  `finding-2026-12-24-animation-counter-writer` and `run-20261224-remote-animation-watch`.
- Static writer candidate `FUN_146c01800` was tested live at 0.0 calls/s and is not
  the writer. The earlier "watchpoint failed" note was a logging/filter bug:
  run-49 counted system exceptions as hits; run-50 had actually captured single-step
  writer RVA `0x6e65989` but no summary was written.
- Remaining gate to confirm live: an animation manager node must be added by
  `0x140cdbf90` (event `0x1405715dc` from renderNode slot_7 `0x140cd2f30`
  through `0x14092fc40`); add returns 0 if helper owner+0x1c0 animation database
  has 0 elements (local `player_male.chr` has 7058). At update `0x140d69080`
  the slot_30 branch also needs node+0x229 == 0 and node+0x22e == 0.
- 2026-12-24 blocker: the running `everfall-worldd` had `session actor=(none)`
  and `aoi nearby_actors=0 ready_actors=0`; client A had no 61-component remote
  bodies, so remote branch inputs and a remote animation experiment could not be
  measured without a world server with trial actors (services were not restarted).
- 2026-12-24, with two actors (`run-20261224-two-actors-default`): a remote body has
  `helper+0x240` = 2 and 0 writes in 8 s. The two gates above are still unread for it.
- 2026-12-24: the counter now runs (`run-20261224-remote-state-clock`). The server sent every
  state with one captured time, and the client drops a state behind its clock
  (`finding-2026-12-24-remote-state-clock`). The walk cannot be checked until the body is drawn:
  see `pending-remote-render-route`.
- 2026-12-24: the body is now drawn (`run-20261224-remote-drawn`), and it slides in a standing
  pose while its player walks (`run-20261224-remote-walk`). The server changes only id, time and
  position. Next: find which other fields of `codec.alc-replicated-state` choose the walk.
- 2026-12-24: the script state and sequence of layer 0 follow the motion
  (`finding-2026-12-24-slayer-state-chooses-the-motion`). The server now sends them with the
  rotation. Its tests pass, but no remote body has been seen running: the external drive was lost
  (`run-20261224-remote-pose-disk-lost`). It was repeated, see below.
- Old next step, no longer needed: with a worldd started with actor GUIDs (or two peers with distinct actors),
  read node flags and helper owner+0x1c0 for several 61-component remote entities,
  watch `--target remote --offset 0x240` expecting 0 hits, then test the one
  failing gate in client memory with labelled before/after captures. Also record
  which replicated state or component sets the animation database/node.

## Closed

- 2026-12-24: the counter's writer is known (`finding-2026-12-24-animation-counter-writer`) and a
  remote body runs (`run-20261224-remote-run`). A wrong `Strafe` still shows at times, because of
  the position: see `pending-camera-distance`.
