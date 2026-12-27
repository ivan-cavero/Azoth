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

### Progress round 5 (2026-12-26, reliable ACK after resend, final windowed history)

- Done: read the reliable send/resend/ACK path in full; fixed the late-ACK overwrite defect in the final patch ([finding](../findings/2026-12-26-reliable-envelope-ack-mismatch.md), [run](../runs/run-20261226-reliable-envelope-ack-tests.md)). Every flight now keeps its last 16 envelopes (latest always kept); non-latest entries older than 4096 sends are pruned; every envelope assignment (send, resend, keepalive/unreliable, V3 registration reset) removes that value from other histories and advances past another flight's latest, and `keep_envelope_ahead_of` prunes after a jump. Tests cover late ACK after one/five resends, RTT 400/700/1000/1300/2000 ms, the 42/43 recycled-envelope counterexample (ACK 42 releases only B, A still resent), wrap 0xFFFF->0, jump, 4-resend pump cap, latest past window and forced resend before reuse, keepalive, lost/duplicate/reordered ACKs and a lost chunk.
- First patch flaw (remember-only 16 envelopes) and likelihood: A keeps 42 and 43, B reuses 42 after 65,536 sends, ACK 42 released both; requires one live flight across 65,536 sends (~36-39 min at 28-30 sends/s under the assumed stream, shorter under backlog). First patch failed 2 of the final tests; exact HEAD failed 6 (late ACK after one/five resends, RTT, pump cap, keepalive, wrap). Final: 15 reliable tests, workspace 543 tests, fmt and clippy clean; records check and checks all green.
- Old logs searched read-only for `resent:` and `reliable stalled:`: 2026-12-25 prologue and 2026-12-26 live-reentry logs show client `0x40` ACK ranges stopping before the first resend and in-flight growing from 15/22 to hundreds (871/863), not a fixed subset held by stale envelopes. `22 reliable record(s) in flight` is a transient start-of-storm level. No evidence shows this server defect caused the loading-screen incident; it remains open.
- Not tested: no live run after the fix; no stuck-loading capture with the current diagnostic.
- Next question: on the next stuck loading entry, save `world.log`, `Game.log`, `efm status` and a screenshot before restarting, and read the first `reliable stalled:` lines to see whether the client stopped ACKing or a subset remains unacknowledged.
- Minor from independent review: set_post_v3_envelope sets an emptied history back to count 1 (reliable.rs:308-312), so a pre-V3 flight sharing the exact envelope would retain it; normal first V3 has no prior flight, so it was left unchanged.

### Progress round 6 (2026-12-27, silence probe; high-water bundle risk)

- Done: A silence probe added ([finding](../findings/2026-12-27-silence-probe-and-state-bundle-order.md), [run](../runs/run-20261227-resend-policy-model.md)): after 500 ms without inbound, one probe per 300/600/1200 ms step and no new periodic state burst; wake resumes at once; 10 s close unchanged; no-silence bytes unchanged. Model 2.5 s silence: resends 355->89 (after 500 ms 269->3), state starts 10->2, in-flight growth 73->17; real freeze context was 132-264 resends in 2.46-2.99 s. Justification is load only, not crash/loading-screen fix.
- Ruled out for heap block: heap without dedupe is only for 0x08 head flag 0; our 0x08 head 1 uses high-water port+0x78.
- B open question measured in model (no behaviour change): spawn (seq1, 43 chunks, then plan state seq36) overtaken 33.5/82.1/86.7% at 1/5/20% loss; remote create (1 chunk) 0.97/3.35/7.08%; stop list (18 chunks) 14.93/42.46/60.27%. If client high-water discards lower on arrival, hold later 0x08 until important acknowledged (or repeat under fresh seq); carrier ordering still checked by another agent.
- Not tested: live client, crash/loading screen. Workspace 545 tests, fmt/clippy/records check/checks all green. Incident stays open.

### Review fixes (2026-12-27, silence probe)

- Worldd-level test proves a silent peer is closed at 10 s (10.32 s); a registered sim-client entry that went silent was closed 10.016 s after its last inbound; state pause starts at 500 ms and cannot outlast it or the ~30 s InGame activity timer; no liveness code; dependency comment at stream pause.
- Silent wait now returns next probe time (not Some(0)); oldest probe selection is wrap-aware; wake tests cover leave, leave+return and gear change during silence (order kept, final state right, all reliable records releasable); talking-peer helper renamed and the 15 changed stream tests listed in the run; high-water model cut to 200 seeds/4 phases (~1.04 s) with updated percentages (spawn 33.50/79.00/87.00, create 1.12/3.12/6.62, stop 13.87/43.00/60.87 at 1/5/20%); incident open.

### Static note 2026-12-27 (build 30fe6461)

- **Current traffic is NOT on this heap:** every current server 0x08 bundle has head 1 and uses the high-water mark at port+0x78. The heap at port+0x88 is only for head-0 bundles. Keep it in mind for a flag-0 state bundle, not as the explanation of our current loading stuck.
- GameMessagePort `0x146457150` drains ordered at port+0x88 only while the front sequence equals expected at port+0x70. Equal duplicates are inserted without dedupe by `0x1463f2f60`; the extra old entry stops the front loop after the first is applied. `0x146425520` logs the 10 s timeout. This is a static candidate for a stuck entry, not a reproduced cause; see findings/2026-12-27-remote-return-crashes-dumps.md.

### Static queue-blocking check 2026-12-27 (build 30fe6461)

- Confirmed static: 0x146457150 exits the loop when front seq is below expected (equality only); 0x146425520 timeout logs and pops from back, Reset 0x146464800 clears the queue and resets expected/high-water. Direct message equal to expected still applies. The heap is used by state bundle flag0 only; current server 0x08 head=1 uses high-water and does not use heap. ACK is on Carrier arrival, so a blocked app heap can leave a clean server queue and live answering client. Old stuck run had repeated unacked records, so this mechanism is a candidate for a different flag0 case, not proven for that run.

### Reliable ordering check 2026-12-27 (stock 30fe6461)

- The in-order hold at GameMessagePort (0x14644c540, expected port+0x70, heap port+0x88) is used only by 0x08 with message+0x08==0. Our current 0x08 bundles (head 1) bypass it and use high-water port+0x78. Lower Carrier reliable-sequence buffering was not located (unknown; medium confidence). If lower Carrier does not reorder, a missing N and early N+1 can lose resent N by high-water. No recorded resend-0x08-with-missing-effect case; 0xa8 ack-not-applied had zero resends. ACK is on arrival.

### Withheld reliable 0x08 live test 2026-12-27 ([run](../runs/run-20261227-withheld-record.md))

- Throwaway server build withheld one middle reliable 0x08 chunk (spawn 14/28, stop list 1/3, record90 0/1; live counts) and held its resend until a later state 7-chunk 0x08 bundle was completely sent + 200 ms (200-259 ms measured; 27/8/13 later 0x08 datagrams logged between). B entered 3/3, B disappeared from A 3/3, remote B appeared in A 3/3; controls same. The late old chunk was applied; client reorders or tolerates head-1 0x08; the static queue-blocking candidate is not the cause for these cases. Still open what made the 2026-12-25 loading stuck.
