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
### Progress round 2 (2026-12-25, static build 30fe6461)

- Done: exact writer of carrier+0xBC8 (state 12->13) closed: 0x651 ReceivePlayerSpawnPointMsg via adapter
  0x149f69390 -> subobject vtable 0x1484fdb48 slot 0 (0x14645d914 -> 0x14645d920 -> 0x145aa0b30); also
  GameConnection+0xCF8=1. See finding-2026-12-25-writer-bc8-651.
- Same vtable group confirms 0x65c (slot 0) and 0x663 (slot 2 of 0x1484fdb78).
- Still open: writer of carrier+0x252 (state 13->14); candidate stores listed in the finding, none matched.
  The 22 unacknowledged records in the stuck entry and load-screen dismissal were not advanced this round.

### Progress round 3 (2026-12-25, static build 30fe6461)

- Done: state 13 to 14 path measured ([finding](../findings/2026-12-25-state-13-14-writer-open.md)): jump
  table g_14644bd6c is indexed by state-1; entry 12 = state 13 = 0x14644bb7d. The success log
  "GameConnectionWrapper: player spawn succeeds, in game" is at 0x14644bbb6 (string 0x1484ffee8);
  after it sub_146461030(rbx,0xe) and mov [rbx+0x1530],0xe at 0x14644bc08. The gate byte is
  wrapper+0x382 = carrier+0x252, getter 0x145a934f0.
- Correction: 0x14644a070 is inside 0x146449f90 (LoadContextAndLevel), not the spawn-success logger;
  the logger and state 13 to 14 transition are in 0x14644b330.
- Store scan: all mov stores at disp 0x382/0x252 and computed offsets are listed; candidates
  0x146cd6dc0, 0x146d0d220, 0x140546550/0x140546a00, 0x145dbbfd0, 0x146c61e70, 0x143dd7c80 and
  0x14752f310 are not matched to the wrapper. Writer still open: likely a computed pointer or the
  spawn bundle path.
- Still open: writer of wrapper+0x382 (state 13 to 14); the 22 unacknowledged records and the
  load-screen dismissal were not advanced this round.
- Next question: in a normal entry, which PC writes wrapper+0x382 (carrier+0x252)? Measure with a
  hardware write watchpoint on GameConnectionWrapper+0x382 through the entry (EAC off, efm probe),
  and record the PC and call stack; then compare with the static candidates.

### Progress round 4 (2026-12-25, server code + tests)

- Done: analyzed the reliable path and added a production-safe one-shot diagnostic
  ([finding](../findings/2026-12-25-reliable-stall-path-and-diagnostics.md),
  [run](../runs/run-20261225-world-entry-fixes.md)). Every reliable record is kept until ACKed;
  resends use 300/600/1200 ms backoff, 4 per pump, never dropped. An ACK for a previous envelope of a
  resent record no longer matches because the resend overwrites the stored envelope (candidate server
  hazard, ACK behavior not changed blindly). Historical 2026-12-23 `22 reliable record(s) in flight`
  lines show the client still sending inputs and ACKs for later envelopes, so a subset/chunk stall or
  envelope match is more likely than total silence; the exact 22 were not decoded.
- Diagnostic: after `STALL_RESEND_THRESHOLD = 8` resends (about 8.1 s), each stuck flight logs once
  `reliable stalled: wire=... rung=... envelope=... message_seq=... reliable_seq=... chunk=...
  payload=... bytes resends=... in_flight=...`; silent on normal entry (zero resends). Tests cover
  once-only reporting and two independent stuck records; all touched crates pass tests and clippy.
- Not tested: stuck entry not reproduced; the 22 records remain unknown and no live diagnostic line
  has been captured. The writer of wrapper+0x382 also remains open.
- Next question: on the next stuck loading entry, save `world.log`, `Game.log`, `efm status` and a
  screenshot before restarting, and read the first `reliable stalled:` lines (wire id, rung, envelope,
  chunk, reliable sequence) to name the exact unacknowledged records and whether ACKs target a subset.
