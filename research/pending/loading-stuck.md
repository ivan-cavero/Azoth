---
id: pending-loading-stuck
title: A client sometimes never leaves the loading screen
area: client-manager
priority: next
state: open
blocked_by:
system:
sources: [run-20261225-weapon-animations]
---

Finished when the cause is known and a client enters the world in many starts in a row.

- Seen once, 2026-12-25: client A was still at `loading_world` after more than 5 minutes. After it was closed, the next start worked.
- Meanwhile the client answered, and the server sent the same 22 reliable records again and again (`resent: ... 22 reliable
  record(s) in flight`). So look first at which records the client did not acknowledge, and why.
- `efm capture A` hung too, so there is no picture. Whether the client still drew is not known.
- The entry ladder and the sending again are in `server/crates/everfall-world/src/ladder.rs` and `rep/`.

## Progress (2026-12-25)

- Done: normal entry measured twice ([run](../runs/run-20261225-normal-entry.md)). `InGame` about 1.4 s after
  registration; visible world about 7.1 s later. All 55 plan records ACKed, max 18 briefly in flight, no
  `resent:`; during the loading screen the client kept ACKing the periodic stream about every 52 ms.
- Not checked: the stuck entry was not reproduced; the exact 22 records were not measured. The missing
  `GridTrackingComponentClientFacet_UpdatePhasing` facet log in both normal entries is not known to cause it.
- Next question: in a stuck entry, do client ACKs stop right after `InGame`, and which envelopes remain
  unacknowledged? Save `world.log`, `Game.log`, `efm status`, `efm events` and a screenshot before restarting.
- Static 2026-12-25 ([entry states and limits](../findings/2026-12-25-entry-states-and-limits.md)): state 14
  InGame is set before the level finishes loading; the load screen max is 45 s and only dismisses the UI. InGame
  has a ~30 s activity timer refreshed by 0x08 bundles (not by ping/keepalive). Exact message setting carrier+0xBC8
  and carrier+0x252 is still open.