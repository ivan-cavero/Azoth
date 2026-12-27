---
id: finding-2026-12-27-remote-return-crashes-dumps
date: 2026-12-27
title: Three observer crashes 3.6 to 4.0 s after remote leave or return have distinct fault sites
status: current
replaced_by:
evidence: [live, decompile]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x8, 0xa4, 0xa8]
functions: [0x144925580, 0x1469df050, 0x1467d4f30, 0x142ed0d90]
cards: []
runs: [run-20261226-forced-kill-returns]
source:
---

## Question

Why did the watching client crash 3.6 to 4.0 s after a remote actor left or returned,
on private client build 97f17df3...? The three LocalDumps from
run-20261226-forced-kill-returns are the first stack evidence for this crash family.

## Result: measured per dump

cdb read all three minidumps with the executable's unwind data, no private symbols.
All addresses below are RVAs from the executable base 0x7ff78a580000. They are for the
private build above, not stock 30fe6461.

| crash (UTC) | exception | fault thread | fault RVA / containing function | registers and bad address |
| --- | --- | --- | --- | --- |
| 21:10:57.641, A after B left | c0000005 | main, PID 18892 TID 0x41f0 | 0x49255b1 in 0x144925580 | rcx=rbx=0x20607c42a00; rdx=3; rdi=0; read [rdi], null |
| 21:16:56.024, A after B entered | c0000005 | worker, PID 8092 TID 0x31cc | 0x69df6c0 in 0x1469df050 | r8=0x37c692000480; rdi=0x208ffd2d7f0; read [r8+rdi]=0x39cf91d2dc70 |
| 21:21:57.614, B after A returned | c0000374 | main, PID 5724 TID 0x3788 | ntdll RtlReportFatalFailure, during free; caller 0x67d5081 in 0x1467d4f30 | heap failure raised inside RtlFreeHeap via ucrtbase free_base |

### Unwound stacks (RVAs)

- A leave, from fault upward:
  0x49255b1, 0x493b3ac, 0x492a10d, 0x493f80b, 0x49460e8, 0x4944f88,
  0x494518b, 0x11cf6ca, 0x147eb4d, 0x715a43a, 0x6dbe786, 0x646e1f5,
  0x646e685, 0x1044f22, 0x720d120, 0x721981d, 0x7aa88de, then ucrtbase thread start.
- A enter, from fault upward:
  0x69df6c0, 0x69e7d9b, 0x1440101, 0x13fa1b0, 0x14a07b9, 0x14b648f,
  then ucrtbase thread start.
- B return, from free caller upward:
  0x67d5081, 0x2ed0ffd, 0x68778f3, 0x1677eed, 0x1376e6c, 0x171c403,
  0x178f6a2, 0x17b65d3, then the same tail 0x11cf6ca ... 0x7aa88de as A leave.
  The ntdll/free frames below 0x67d5081 are not executable RVAs.

## Faulting code: measured and inferred

- **0x144925580 (measured instructions):** loads a pointer array from [rcx+0xAE8].
  If non-null, indexes it with signed edx, loads [entry], reads vtable slot +0x30 and
  calls it with a wrapped value. In this crash rdx=3 and entry 3 was null. Caller
  0x14493b300: checks field +0xAE0 against an argument; when different it calls
  0x144925580(rcx, 3, wrapped) before 0x14493c6c0. That proves index 3 is a fixed
  slot selected by the setter, not a malformed wire index. Which subsystem owns the
  object and what creates entries in +0xAE8 is still unknown.
- **0x1469df050 (measured and decompiled):** walks a hierarchy of bounded areas,
  with squared-distance comparisons, recursion over linked area indices at +0x70 and
  a hash-like loop using mask at +0x88. The fault is outside mapped memory while
  probing that loop. Existing finding of 2026-12-24 already described it as a tree
  of areas walked by distance. Whether +0x70 points to freed memory is unknown.
- **0x1467d4f30 (measured and decompiled):** allocates one of three object types by
  its integer argument and compares fields against a list. 0x1467d4f30 calls free
  through 0x67d5081. Corrupt heap was detected at that free; it does not prove that
  the object freed there was the corrupted one.
- No determination yet that the area tree belonged to a removed actor, nor what
  object 0x67d5081 freed. These remain unknown.

## Shared observation, not a cause

All three crashes have a client network warning 0.13 to 0.17 s before the crash
(run record). Faults are on two different threads and at unrelated functions, so a
single invalid object is not proved; an earlier memory corruption or delayed state
application remains possible. The delay near 3.6-4.0 s is compatible with a client
timer, but no timer was read here. It is also compatible with the server state
stream backlog; that is the next measurable lead.

## Server consequence

- The stop-list, record-90 shapes and whatever the client does at three sites must
  be tested against the server state stream before changing the client contract.
- The server must keep ACK and retransmission state per observer, must not interpret
  silence as permission to reuse or replay an actor's old state, and must show in a
  deterministic server-side test that every state record is delivered once in order
  or that superseded actor state is dropped coherently.
- Smallest live follow-up: one observer with incoming state stream delayed and a
  remote actor leave/return, logging message sequence, chunk, delivery and ACK. The
  dump work alone does not pick the bad message.

## Unknown

- What selects table index 3 (+0xAE8) and which message or component state populates
  it; whether the musket third animation layer touches that table.
- Owner of object at rcx=0x20607c42a00 and vtable slot +0x30 callee.
- Whether 0x208ffd2d7f0 is freed, an overflowed pointer, or an uninitialised key.
- Cause of heap corruption preceding 0x67d5081.

## Timeline of the three crashes (measured from the world log slices)

All times UTC, observer peer only. Last healthy ACK is the largest envelope the
observer acknowledged before the silence; resumed is the first ACK after it.

| observer crash | event | event time | last healthy ACK | silence begins | first resend / in flight | ACKs resume | silence | crash | crash - wake |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| A PID 18892 | remote-actor leave | 21:10:53.986 | 21:10:54.851, 44967 | 21:10:54.851 | 21:10:55.327, 15 | 21:10:57.482, 45175 | 2.631 s | 21:10:57.641 | 159 ms |
| A PID 8092 | remote-actor enter | 21:16:52.025 | 21:16:52.864, 991 | 21:16:52.864 | 21:16:53.212, 14 | 21:16:55.852, 1404 | 2.988 s | 21:16:56.024 | 172 ms |
| B PID 5724 | remote-actor rejoin and enter | 21:21:54.025 | 21:21:55.030, 9554 | 21:21:55.030 | 21:21:55.375, 20 | 21:21:57.488, 9880 | 2.458 s | 21:21:57.614 | 126 ms |

Same shape three times: event; 0.86-1.01 s of healthy ACKs; 2.46-2.99 s without
ACKs while in-flight records and resends grow; ACKs resume; crash 0.126-0.172 s
later. This order rules out a dead client as the only cause of the queue build-up:
silence precedes the crash and starts after the event.

## Client silence, resend counts, clean cycles and the late-ACK fix

Measured from the three crash slices and full logs read without modifying them:

- During each silence the observer sent **no datagram at all** (no input, no ACK):
  2.631 s, 2.988 s and 2.458 s. The server log has only the two datagrams around
  each last ACK and the next datagram after waking.
- The server **kept sending and resending**. Counts of `resent` datagrams during
  the silence: **132** (A after leave), **264** (A after enter), **203** (B after
  return). In-flight records grew from 15, 14 and 20 at the first resend. There
  were no resends in the 200 ms after waking; the first later resend was 0.42 to
  0.61 s after waking.
- **No freeze in the clean cycles seen so far:** the first two clean cycles
  (C1 and C2, leave then return) of run-20261227-observer-crash-comparison were on
  build M `worldd-M-f1af21ac.exe`, SHA-256 beginning f1af21ac. Their observers
  had no ACK gap over 0.35 s and zero resends. One historical clean return at
  19:26 UTC (server e9ed8cf2, different build) also had no gap and zero resends.
  This is a count of observed cycles, not proof M is safe.
- **Late-ACK fix 3cb2b981 would not have avoided these resends.** No resend
  occurred before each silence began, and during the silence there was no ACK to
  match any earlier envelope. The 132, 264 and 203 resends are due to total
  client silence, whether the server remembers one envelope or many. At waking
  the first ACK range covered the latest envelopes, so the old single-envelope
  match removed the old records; the late-ACK mismatch is not what filled the
  queue here.

## Client-side reliable-sequence handling (stock 30fe6461, decompile)

- `0x14643fa70` is the GameMessagePort dispatch. For a message taking the
  reliable-replication path it calls `0x14644c540(port, seq, message, context, 0)`.
  The expected sequence is the u64 at `port+0x70` (`rcx[0xe]`), not the envelope.
- `0x14644c540`: same client context and `seq == expected` increments expected and
  returns 1 (caller applies); greater seq, when queueing is allowed, goes to
  `0x1463f2f60(port+0x88, ...)` and returns 0 (applied later). A seq below or equal
  to expected in that queueing branch returns 0 and is discarded.
- `0x1463f2f60` inserts a 0x28-byte entry into the vector at `port+0x88`, keeping
  it ordered by sequence through `0x1463ed880`. Equal sequences are not coalesced.
- `0x146457150` (log text process-pending-reliable-queue) drains messages from
  `port+0xc8`, then processes entries at `port+0x88` only while client context
  matches `port+0x80` and front sequence == `port+0x70`; it calls the handler and
  increments expected. A copy of an already processed sequence with lower-than-expected
  value stops the front loop; comparison is equality only.
- A state bundle taking `message+0x08 == 0` uses `0x14644c540` (expected sequence).
  The other path, `message+0x08 != 0`, compares its sequence with the high-water
  `port+0x78`; equal or greater is accepted, lower is rejected. Equality is
  accepted in the high-water branch. ReplicationControl (`0x09`) uses the same
  expected counter `port+0x70`.
- Chunk dedupe of an already completed message: unknown (not located below the
  record deframer in the attempt).

## Final analysis: bundles, duplicate application and ordering

### What our encoder sends (source: rep/, everfall-wire state_bundle.rs)

All 0x08 bodies have head byte `message+0x08 = 1` (Bundle::encode writes marker,
0x08, PROLOGUE_HEAD 1, then the prefix-varint replication sequence). It is not a
reliable flag. Carrier reliability is independent (flags 0x21 single, 0x25 chunk).

| bundle kind | carrier | flag +0x08 | replication sequence | resend |
| --- | --- | --- | --- | --- |
| entry spawn baseline | reliable chunks | 1 | captured template value, not renumbered | identical payload and sequence |
| periodic local state 0x08 | reliable chunks | 1 | next_state_seq, starts 0x80, increments per bundle | identical |
| remote create/update record 90 | reliable chunks | 1 | same next_state_seq, fresh per send | identical |
| stop-list inventory bundle | reliable chunks | 1 | same next_state_seq, fresh | identical |

The remote's separate ClientAddEntry (0xa4) and ClientRemoveEntry (0xa8) are
reliable typed records, not 0x08 bundles. All state bundles therefore take the
high-water branch at port+0x78, which accepts equal or greater sequence.

- **Removal bundle twice:** first application removes the slot; equal second bundle
  passes the gate, the stop handler finds the slot empty and, because its third
  argument is nonzero, does nothing. Applied twice but idempotent (measured static).
- **Creation bundle (record90) twice:** if the duplicate is next before a higher
  sequence, the GDE handler sees an occupied slot and stack_28=1, so it skips the
  StartPortraying block; one slot, not two. 0xa4 uses the expected-sequence queue,
  not the high-water: a later duplicate with smaller seq is discarded.
- **Removed actor update after removal:** both record90 and stop bundle travel on
  the same reliable, ordered, retained channel and share next_state_seq; a stale
  record90 has a lower sequence than the stop and is dropped by the high-water
  check. It does not travel by a different path in the current server. Equal is
  only for copies of the same bundle.
- **Heap at port+0x88:** `0x146457150` compares front only for equality with
  expected at port+0x70. A front entry below expected is not consumed there.
  `0x146425520` only logs a 10 s timeout. Static reading: an equal duplicate left
  behind in the heap blocks later entries unless another path removes it. Recorded
  in research/pending/loading-stuck.md.

### Build-time correlation (observed file times in target folders)

| window UTC | events | target file writes (UTC) | comment |
| --- | --- | --- | --- |
| 21:10:54-21:10:57 | A leaves then freeze | none in 21:08-21:20; a build group at 21:07:20-39 | no build during freeze; CMS load at 21:10:52.520 before event |
| 21:16:52-21:16:56 | A enters then freeze | none | no build during freeze |
| 21:21:55-21:21:57 | B freezes after return | worktree writes 21:21:56-59 (238 files), more 21:22:00-07 | overlaps third freeze only |
| 00:13-00:16 clean M cycles | C1, C2 clean | builds at 00:12,00:13:11,00:14:07,00:15:28,00:16:15 | builds also occur during clean cycles |

Correlation only, not proof. A single CMS load line appears only in the first crash
client shortly before the event; disk/compile load was not measured then.

## Ranking of causes (final)

1. **Client-side long stall/hang after the remote state change, then fault on
   resumed work.** For: same 3-event shape with 2.46-2.99 s no outgoing datagram,
   ACKs resume then 126-172 ms to crash; three unrelated fault sites; clean M
   cycles have no gap. Against: why leave starts a 2.6 s stall and the exact
   internal operation causing three fault sites remain unknown.
2. **State burst/retransmission duplicates after waking.** For: 132/264/203
   resends; 0x08 high-water accepts equal; queued duplicate can block. Against:
   equal duplicate only when immediately next; old copies usually below high-water;
   collection of distinct state seqs is normal. Not proven as crash cause.
3. **Late-ACK envelope mismatch (fixed 3cb2b981).** For: explains long in-flight
   lists in open-ended tests. Against: here no ACK during silence; resends were
   expected; no resends before silence; not the pile-up cause.
4. **Musket third animation layer or stop-list message.** For: suspected changes.
   Against: same shape after leave, entry and return; clean cycles on M; stop
   applied twice is idempotent; no evidence selecting these.

### Server rules

- Proven useful: shared monotonic replication sequence for every 0x08 bundle;
  keep stop and record90 in different bundles in that order; every reliable resend
  keeps message_seq/reliable_seq and uses a new envelope; never send record90 after
  a stop in the same bundle.
- Prudent for a client silent more than about 0.5 s: stop starting state bursts
  and pause resends after a short grace; keep queued state but do not repeat
  obsolete replay copies; on wake send one fresh state with a fresh sequence above
  the high-water and resume ordered reliable delivery. Proven useful vs merely
  prudent is not settled by these logs.
- Counter to watch in the simulated freeze: client GameMessagePort high-water
  `port+0x78` (m_lastUnreliableReplicationSeq), plus expected seq `port+0x70`
  and pending reliable count at `port+0x88`.

## Queue-blocking verification (stock 30fe6461, static)

The four-part claim about a repeated N+1 is supported by the instructions:

1. **Front below expected in 0x146457150:** loop condition is equality only:
   context byte at port+0x80 must match and the front entry's sequence at
   port+0x88 must equal expected at port+0x70. Below expected fails equality, so
   the loop exits; the entry is neither popped nor skipped (no comparison greater/
   less). Other removals: 0x146425520 is the timeout path called at the end; it
   logs for an entry older than 10,000,000 ticks and pops entries from the BACK via
   0x14647ec30, so a sole stale front is not removed; with several entries it does
   not remove the front specifically. GameMessagePort Reset 0x146464800 clears the
   whole vector at port+0x88 and sets port+0x70 and port+0x78 to the sentinel at
   g_149f40f58. Whether a level change calls Reset is unknown.
2. **New message equal to expected while stale is at front:** direct arrival path
   0x14644c540 compares its own sequence (message sequence obtained through
   vtable_147f0f728::vfunc_15) with expected port+0x70; equal increments expected
   and returns 1, caller applies, then calls 0x146457150. So it is applied even
   though a stale smaller entry sits at front. Only early (greater-than-expected)
   copies enter the heap and can be left stale; normal in-order traffic is never
   stuck by it. Exactly: duplicate N+1 inserted as second heap entry; after N and
   first N+1 apply expected=N+2, the second N+1 front fails equality and everything
   equal/above behind it waits (though later direct arrivals still apply, making
   the heap diverge arbitrarily).
3. **When ACKed:** at Carrier reception of the reliable record, not at application:
   server tracks and clears in_flight by envelope named in SM_CT_ACKS. A queued or
   duplicate message is ACKed on arrival, so the server can see zero in flight and
   never resend while the client's application heap is blocked. This is the same
   transport/app separation already shown for 0xa8 ACKed but not applied.
4. **Which traffic:** 0x14644c540 has one caller, 0x14643fa70 at 0x14643fe34, and
   is reached for ReplicatedStateBundle only when message+0x08 == 0. All our
   current 0x08 bodies encode PROLOGUE_HEAD 1, so entry spawn, periodic state,
   remote record 90 and stop-list bundle take the high-water branch port+0x78
   (equal accepted); they do not use the heap at port+0x88. Standalone
   ReplicationControl 0x09 compares directly against expected port+0x70 without
   this heap. Other reliable messages are outside the read path: unknown. Thus the
   blocked-heap mechanism can produce a live client that keeps ACKing and never
   leaves loading, but only for flag-0 bundles; it cannot explain stopped ACKs, and
   the historical stuck run with repeated unACKed records is not proved to be it.
5. **Wrap:** sequence and expected are u64 (prefix-varint replication sequence;
   prefix-varint / u64 in 0x14644c540), compared 64-bit. No u16 wrap handling in
   this queue; envelope sequence is u16 only at Carrier ACK layer. Wrapping_add in
   the server occurs at 2^64, practically unreachable.

### Server rule check

Resend only the oldest unacknowledged reliable record of the same port: its
sequence is at or below expected, never a future value, so a duplicate cannot land
above expected ahead of missing N while N is absent. Supported statically for this
heap. Counterexamples not found in the code read; unknowns: chunk reassembly
dedupe below the record deframer, whether a resend on another port/channel shares
the port+0x70 expected counter, and wrap is 2^64. Carrier ACK loss only causes an
older sequence to be resent, which is discarded if below expected (or applied if
equal on the high-water 0x08 path), not a stale future entry.

## Follow-up: does Carrier hold reliable records until a missing reliable sequence?

Static check on stock 30fe6461. **Confidence medium** overall: the application
replication queue is proved; the lower Carrier reliable-sequence buffer was not
identified below the ingress callback.

- Ingress `0x146af3310` -> deframer `0x146ae5a70` parses each record and calls one
  virtual callback (object at r9+0x38, vtable slot 2). The deframer itself makes no
  reliable-sequence comparison.
- The reliable queue found in GameMessagePort is `0x14644c540`: sequence from
  `vtable_147f0f728::vfunc_15(message)` (qword) vs expected at port+0x70. Equal:
  applies and increments expected; above: queued through `0x1463f2f60` at
  port+0x88 and returns for later; below: returns 0 (discarded by caller).
  `0x146457150` drains while front == expected. This is reached only for a state
  bundle with message+0x08==0 (single caller site 0x14643fe34). Our 0x08 head is 1,
  so all our 0x08 bypass this hold and use high-water port+0x78 directly.
- Therefore, for our traffic, the lower Carrier ordering is the open question. No
  explicit reliable-sequence reorder buffer address was established; unknown.
  Chunk complete-message overtaking: unknown (chunk reassembly was not located).
- Channel/flags: our server writes all reliable records on channel 0; 0x08 single
  uses MF_RELIABLE|MF_DATA_CHANNEL (0x21), chunks add MF_CHUNKS (0x25); 0xa4, 0xa8
  and entry-typed reliable records also go through send_reliable on channel 0 with
  0x21 (no chunk marker). Whether the client orders only reliable channel records,
  or also depends on flags, was not proved below the callback.
- ACK: Carrier ACKs the envelope on reception, independent of later delivery or
  application (the 0xa8 acknowledged but not applied case is direct evidence).
- Existing logs: no recorded session shows a resent 0x08 followed by a missing
  effect. The acknowledged-without-effect 0xa8 session had zero resends. So logs
  do not demonstrate an out-of-order drop; they also cannot rule it out.

Consequence for the high-water path: IF the lower Carrier passes reliable records
up as they arrive, N+1 can raise port+0x78 before resent N arrives and N is then
discarded as lower. One fresh state with a fresh sequence on wake fixes it; repeated
old sequences do not. The earlier heap block is only for flag-0 bundles.

## PC/tool freeze check for the three crashes and the M2 setup event

Measured only from existing logs. Times UTC. "Inbound gap" is between consecutive
server datagram-received log lines for one peer; no incoming datagram during it.

| event | observer/freeze | all connected clients inbound gaps >0.5 s in window | server tick during client silence |
| --- | --- | --- | --- |
| crash1 A leave, slice covers 21:10:50.6-21:11:27.2 (first 30 s partial) | A last datagram 54.965, gap to 57.482 (2.517 s); crash 57.641; then gap 57.590-05.409 (7.819 s) | A peer27000 above; B peer27001 killed 43.989, no datagram after, closed 53.986 (10 s). No other client. | yes: timed pair at 57.165 inside gap, next 07.165/17.165; continuous sends |
| crash2 A enter | A gap 52.864-55.853 (2.989 s); resume 55.961; crash 56.024; then gap 55.961-17:01.939 (5.977 s) | B peer27001 no gap >0.5 in 21:16:22-17:30 | yes: movement summary 55.685 inside; aoi/state 57.165; continuous sends |
| crash3 B return | B gap 55.030-57.488 (2.458 s); resume 57.597; crash 57.614; then gap 57.597-22:03.340 (5.743 s) | A peer27000 no gap >0.5 in 21:21:40-22:39 | yes: aoi/state 57.165 inside; continuous sends |
| M2 setup both clients | A gap 27.994-30.250 (2.256 s), then 30.253-36.356 (6.103 s); B gap 27.470-29.508 (2.038 s), then 30.214-36.276 (6.062 s) | both A and B; then only 3-4 final datagrams each at 36.276-36.358 and no more | yes: summary 31.090, aoi/state 34.290, summary 36.590 |

Worldd's own periodic lines never had a gap over 0.5 s in the crash slices. The
post-crash long gaps end at the moment both clients produce a last small datagram
burst and then stop, matching dump completion; not a healthy wake. In crash1 the
only other peers are absent, so worldd cadence is the proof; gateway log had one
request at 52 before freeze and none during, efm event log had no event in the 5 s
window. In crash2/crash3 the other client kept sending through the observer's gap.
In setup A and B both crashed at 30.317-30.330 (3.73 s after their shared remote
enter 26.590), so their common gap follows a shared remote event; it is not by
itself evidence of a PC stall.

### Agent/efm activity in the 5 s before each freeze

| freeze | recent command/state | any common command? |
| --- | --- | --- |
| crash1 54.851/54.965 | no efm event 49.965-54.965; last efm event probe ended 21:06:39; manual kill of B 43.989 | wait; no efm command |
| crash2 52.864 | B's efm enter completed: In the world at 50.986 (-1.878 s); command logged 37.320 | efm enter completion |
| crash3 55.030 | A's efm enter completed: In the world at 53.282 (-1.748 s); command logged 21:21:10.611 | efm enter completion |
| setup 30.253 | B entered world at 25.573 (-4.68 s); remote enter 26.590; both crashed 30.32 | efm enter completion |

No single efm command appears in the 5 s before all four: crash1 had none. The
same Enter-the-world command was used in the comparison's clean cycles (20 cycles
reported by the live run, M/B builds) with no freeze. A remote-actor enter/rejoin
or leave is the only common event in all four windows.

### Windows events and memory

System log in each +-~40 s window: no events at all (no display reset, low memory,
disk or power event). Application log: crash1 one Application Error 1000 and one
WER 1001; crash2 same plus one unrelated VBScript alert 4096; crash3 one each;
setup two 1000 and two 1001. No free-memory value was recorded in these logs: unknown.
File times in target folders previously showed a build at 21:21:56-59 only for
crash3; clean cycles also had builds and did not freeze.

### Conclusion

Confidence high that the three observer freezes follow the remote-actor event and
the client crash path, not a general OS stall: worldd ticks throughout, the other
client sends throughout crash2/3, there is no common tool command, and clean cycles
with the same tooling survive. PC/build load is a plausible contributor only for
crash3 (build overlap) and setup common pause, but it cannot explain crash1/2.
Crash1 gateway/efm are silent during freeze only because no traffic was due; no
proof from them beyond worldd cadence. Memory unknown.

Cheapest live check: with a fresh pair both in world, run an independent tiny
heartbeat process writing UTC every 50 ms during one mutual enter, while both
clients repeat a fresh enter; if the process clock is continuous while A and B
inbound stop together, the pause is client-side, not PC scheduling. No game test
was done here.
