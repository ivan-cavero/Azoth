---
id: finding-2026-12-26-rejoin-crash-fatal-offset-and-register-entity-thread-check
date: 2026-12-26
title: Rejoin crash 0x70b1742 is the fatal-error null write after RegisterEntity's main-thread Error check
status: current
replaced_by:
evidence: [decompile, live, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033, 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0xa4, 0xa8]
functions: [0x146bfa5a0, 0x1472073c0, 0x1406a8df0, 0x146ba39e0, 0x1470b1730, 0x14712eca0, 0x14167a3e0, 0x141788ff0]
cards: []
runs: [run-20261224-a-rejoin-crash]
source: static analysis of stock build 30fe6461 and WER Report.wer of 2026-12-24 crash
---

## What was measured

Build `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`
(NewWorld.exe, ImageBase 0x140000000). Private copy is
`97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`; the
bytes of the two functions below are identical in both files at the same file
offsets (SHA-256 of 130-byte wrapper range equal; 29-byte crash function equal).

### Surviving crash evidence

- WER `AppCrash_NewWorld.exe_38aa24ad..._45ba81dd-ccdb-41de-bee7-ca53dc96fef2/Report.wer`
  has only module list and signatures: c0000005, Exception Offset 0x70b1742,
  LegacyBucketId 1541378576729124891, NewWorld.exe 1.460.6033.60291. No call
  stack and no dump are in the folder.
- `.azoth/logs/runs/run-20261224-a-rejoin-crash/Game.log` starts 09:59:52 and
  ends 10:09:50Z: it is the fresh A that lived, not crash A's log; it contains
  no RegisterEntity line. Crash A's own Game.log was not preserved.
- Fresh A log: the 26 `slices/remoteplayer.dynamicslice` Transform warnings are
  at 10:02:59.870, while the run records the fresh A remote-actor enter at
  10:02:55Z (about 4.9 s earlier). Crash A died 122 ms after its enter.

### 0x70b1742 is a deliberate crash, not the fault

VA 0x1470b1742 (RVA 0x70b1742) is inside function 0x1470b1730
(0x1470b1730..0x1470b174d, runtime table), bytes
`48 83 ec 28 c6 41 08 01 48 8b ca e8 30 05 05 00 33 c0 c7 00 01 00 00 00 48 83 c4 28 c3`:

```
sub rsp,28h
mov byte ptr [rcx+8],1
mov rcx,rdx
call 0x147101c70        ; formats and writes @Log@\error.log
xor eax,eax
mov dword ptr [rax],1   ; rva 0x70b1742: write to address 0 -> c0000005
add rsp,28h
ret
```

Its only direct caller is 0x14712ee9c inside 0x14712eca0
(`vtable_1485e40d0::slot_32`, offset 0x100: logs ERROR banner, shows the
"Lumberyard Error" MessageBox, calls 0x1470b1730, flushall, TerminateProcess).
So the AV at 0x70b1742 is the fatal-error handler's own null write.

### The RegisterEntity assertion and its thread check

Function 0x146bfa5a0 is `vtable_148593dd8::slot_38` (offset 0x130), the
C3DEngine wrapper whose error string is
`C3DEngine::RegisterEntity should only be called on main thread.` (0x1485977a0):

```
v1 = GetCurrentThreadId()                      ; thunk 0x1472073c0
if (*(u32*)(0x14a7bb460 + 0x128) != v1)
    sub_1406a8df0("C3DEngine::RegisterEntity should only be called on main thread.");
... subsystem call through [g_14a591448] vtable+0x7b0 ...
return sub_146ba39e0(this, entity, r8d, r9d, ..., 0);  ; RegisterEntity impl
```

Measured: the check compares GetCurrentThreadId with the dword at
g_14a7bb460+0x128 (g_14a7bb460 is the engine environment object; C3DEngine
ctor 0x146b90a20 caches [g_14a7bb460+0xB0] into g_14a591448).
0x146ba39e0 references the bbox/position RegisterEntity diagnostics; it
continues after the log if the wrapper returns.
0x1406a8df0 formats into a stack buffer and calls slot 0x100 of
`[*(g_14a7bb460+0x88)]`; there are 234 callers. The fatal handler 0x14712eca0
is slot 0x100 of vtable_1485e40d0. Inferred (not directly observed): that
logger object is the same class, so the thread message itself reaches the fatal
handler and never returns; the crash sequence (assertion line then FATAL ERROR
then 0x70b1742) matches this. Whether the assertion is fatal by itself or the
continuation enters fatal was not observed in a stack.

### Callers and thread paths

- Remote actor creation: live evidence (finding-2026-12-19-spawn-baseline-...)
  shows 0xa4 ClientAddEntryMsg + record 90 creates the
  `slices/remoteplayer.dynamicslice` entities; the 26 Transform warnings come
  from slice processing functions 0x14167a3e0 (via 0x1417b5710/0x1417acf00)
  and 0x141788ff0 (called from 0x14167c1a9/0x1416a35b0/0x14172fd10). Old
  notes call 0x1416797d0 the async slice tick; who queues its job is unproven.
- Entity objects call I3DEngine::RegisterEntity through
  `[*(g_14a7bb460+8)]` vtable slot 0x130 with (entity, -1, -1), e.g.
  0x140c99510/0x140c995b0/0x140c99730/0x140c997e0/0x140d54be0/... and
  0x142988e70; the receiver is inferred to be p3DEngine from the argument shape
  and many callers. These are ordinary per-entity registration calls; any that
  runs on a slice/job or network worker reaches the same wrapper and fails the
  thread check.
- Which slice path runs on a worker, and what differs for a warm/cached slice
  versus a first load, is not proven statically here. The 4.9 s first-enter
  warning delay versus 122 ms rejoin delay is consistent with a different
  (warm/instant) slice path, but is only a timing observation.

## Ranked candidate causes (proven? no)

1. Off-main-thread slice/entity instantiate on the rejoin path — inferred.
   Supports: RegisterEntity thread assertion appeared; crash 122 ms after
   enter; first-time fresh A took ~4.9 s to slice warnings and lived.
   Contradicts: no stack; the slice path that creates/registers entities and
   its thread were not identified.
2. Previously announced actor GUID reuse (0xa8 then 0xa4+record 90 with same
   001122... after 16 min) leaving stale slice/entity state that makes the
   client take the fast path — inferred. Supports: only seen-actor A crashed;
   server reuses actor GUID (sessions.rs test). Contradicts: no stale state
   measured; 16 min gap; first-time and rejoin server messages are otherwise
   the same shape (0xa4 then record 90; 0xa8 on leave).
3. Server order/bundling: low. Source queues leave before present, collapses
   reconnect before tick to Absent then Present, and re-sends 0xa4 only when
   `registered_remote` has no entry for the actor. No order bug found; the
   earlier finding remains.
4. Client ignored the old 0xa8 or deferred destroy: low; 16 min passed and the
   fresh-A control saw no crash.
5. A non-deterministic client race independent of rejoin: not ruled out; only
   one crash and one fresh control were observed.

## Server consequence

- The client expects actor presence as 0xa4 (ClientAddEntryMsg, 16-byte actor
  GUID) then a record-90 remote state bundle, and 0xa8 (ClientRemoveEntryMsg,
  16-byte actor GUID) to remove. Server owns the actor GUID and sends it on
  reconnect; it currently reuses a freed entry of `trial.actors`
  (`sessions.rs::connect`), and `rep/stream.rs::remote_chunks` re-emits 0xa4
  when `registered_remote` has no entry, with per-actor state times/incrementing
  update index. Keep leave before enter and keep the rejoin diagnostic
  (`remote-actor rejoin actor=<hex>` immediately before enter); do not reuse an
  actor GUID to an observer still in world if cause 2 is confirmed (needs a new
  preconfigured actor ladder or a way to give the returning peer an unseen GUID).
- Invariant: never send enter for an actor without a preceding leave for that
  observer, never send two enters without leave, never reuse a GUID silently.
- Smallest test: see run-20261224-a-rejoin-crash plus the proposed Frida probe:
  hook 0x146bfa5a0 (log GetCurrentThreadId and [gEnv+0x128], caller thread and
  return address), 0x14712eca0/0x1470b1730, and slice loggers 0x14167a3e0 /
  0x141788ff0; run A-in-world + B leave/rejoin and compare with fresh A first
  enter; if a third configured actor GUID can be selected, repeat the rejoin
  with an unseen GUID to separate cause 1 from cause 2. Expected: cause 1 gives
  RegisterEntity on thread != [gEnv+0x128] on both rejoin runs; cause 2 gives it
  only with the reused GUID. Not tested live (static only this session).
- Unknown that blocks a perfect server: which thread/slice condition selects
  the off-main RegisterEntity call, and whether GUID reuse is required; see
  pending-client-rejoin-crash.
