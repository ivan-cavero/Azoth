# Frida probes retired on 1.460

Fifteen probes that asked why the client stopped at rungs 15 and 17 of the world entry. The
client now enters the world with the Rust server. The answers are in these findings:

- `research/findings/2026-10-25-carrier-flags-move-three-rungs.md`
- `research/findings/2026-10-26-rung-17-passed-wall-never-bundle.md`
- `research/findings/2026-10-26-rung17-log-path-negatives.md`

and in `docs/archive/logs/carrier-inbound.md`.

Each section is the probe's own description, copied without changes, and the addresses in its
code. An address here is only a place the probe looked at: its name or meaning is not proven by
being listed. Commands and paths are historical. The code is in git:
`git show d4f24ee3:reverse/probes/client/<name>.py`.

## frida-bundle-dispatch-args

```text
What does the inbound decode entry `0x146b6ea20` actually receive?

WHY THIS EXISTS
===============
To decide whether the client's wire-type-0x8 handler is CALLED for the 46,407-byte
spawn record, the handler has to be found first, and no xref can find it: the
decode entry reaches handlers through **virtual slot +0x20** of the stream
processor, so no plain `call` to a message handler exists in the image.

The parent supplied `0x146b6ea20` as a VERIFIED 1.460 anchor and `0x14029f9f0` as
the verified target of processor slot `+0x20`. This probe measures their argument
shapes on the running build, which is the missing piece needed to read a message's
type and length from inside a hook -- without that, a hook can count calls but
cannot say which call carried the bundle.

It also re-runs the pointer scan against the ASLR-relocated image (the first recon
pass searched for link-time VAs, which never occur in a relocated process, so it
returned zero hits by construction and not because the vtables are absent).

No interpretation is baked in: every argument is reported as a raw value plus the
first bytes it points at, so the signature is read off the client rather than
assumed.

Usage:
    python -u reverse/probes/client/frida-bundle-dispatch-args.py [--calls 40]
```

Addresses: `0x140000000`, `0x14029f9f0`, `0x146447aa8`, `0x146447ac0`, `0x146455eac`, `0x146455ec0`, `0x146b6ea20`

## frida-bundle-handler-recon

```text
Reconnaissance for the wire-type-0x8 `ReplicatedStateBundle` handler on 1.460.

WHY THIS EXISTS
===============
`research/findings/2026-10-26-rung-17-accepts-and-waits-superseded.md` ("Rung 17: the client accepts the record and waits")
records that the 46,407-byte spawn record decodes with zero `Failed to unmarshal`
and zero `ValidationError`, and that the state machine still expires. What is
unmeasured is whether the client's 0x8 handler is ever CALLED for that record.

Finding that handler is the hard half, and it cannot be done with an xref: the
inbound decode entry `0x146b6ea20` reaches handlers through **virtual slot +0x20**
of the stream processor (vtable `0x148590ab8`, slot `+0x20` = `0x14029f9f0`), so
nothing in the image contains a plain call to a message handler. That is also why
the parent's lead is worth executing live: the two verified 1.460 handlers
(`0x146455ec0` for `0x65c`, `0x146447ac0` for `0x663`) sit in adjacent slots of
one vtable, so their neighbours are the cheapest place to look for a third.

This probe hooks NOTHING. It only reads the live image, so it is safe to run and
safe to detach from, and it answers, on the running build:

  1. Do the parent's 1.460 anchors still hold? (entry bytes at each anchor)
  2. Which vtables contain the two VERIFIED 1.460 handlers, and what are the
     neighbouring slots and their entry bytes?
  3. What are the 35 slots of the processor vtable `0x148590ab8`, and is slot
     `+0x20` really `0x14029f9f0`?
  4. Where in the live image do the log format strings the rung-17 evidence
     quotes live (`ReceiveStateBundle`, `HandleUnexpectedMessage`, `player spawn
     succeeds`, `Failed to unmarshal`, `ValidationError`, ...)? A pointer to one
     of those strings is a direct handle on the code that logs it, which is the
     bundle receive/apply path -- a second, independent route to the handler that
     does not depend on any vtable guess.
  5. Which vtables share slot `+0x20` = `0x14029f9f0` (i.e. is it a generic
     dispatch entry or a per-type handler)?

Reading the loaded image at run time is dynamic measurement of the process the
launcher started. Nothing here is a static/decompiler pass, and the private copy
is never opened as a file.

Usage:
    python -u reverse/probes/client/frida-bundle-handler-recon.py [--out FILE]
```

Addresses: `0x140000000`, `0x14029f9f0`, `0x146447aa8`, `0x146447ac0`, `0x146455eac`, `0x146455ec0`, `0x146b6ea20`, `0x1484fdb78`, `0x148590ab8`

## frida-bundle-handler-watch

```text
Watch the inbound dispatch path and discover the handler each message reaches.

WHY THIS EXISTS
===============
Rung 17 is measured as "accept and wait": the client decodes the 46,407-byte
wire-type-0x8 spawn record with zero `Failed to unmarshal` and zero
`ValidationError`, then expires. Whether the client's 0x8 handler is ever CALLED
for that record is the unmeasured half, and it cannot be answered from an xref:
the decode entry reaches handlers through a virtual slot, so no `call` to a
handler exists in the image. Measured here (see `log-xref-scan` /
`log-string-diag`): the rung-17 log strings in `.rdata` have NO rip-relative, no
imm64 and no pointer-table reference anywhere in the loaded image, so the
"find the logging function" route is also closed.

What is left is to read the dispatch as it happens, from the two anchors that are
VERIFIED on 1.460:

  0x146b6ea20  inbound decode entry
  0x14029f9f0  target of stream-processor vtable slot +0x20

The second one is the useful one, and its own prologue says what it is:

    push rbx; sub rsp,0x20; mov rax,[rdx]; mov rcx,rdx; mov rbx,rdx; call [rax+0x60]

It is a **forwarder**: it takes the message object in `rdx` and calls that
object's own virtual slot `+0x60`. So the per-message handler is `[[rdx]+0x60]`,
and it is discovered here rather than guessed -- each distinct target is attached
the first time it is seen, and its calls are counted and recorded.

That converts the open question into a discrete measurement: for the run, which
handler addresses were reached, how many times, and did any of them run while a
46,407-byte record was in flight.

ATTACH AT CHARACTER SELECT. The shutdown helper kills the client on purpose, so
attaching at launch would make every wait expire with misleading symptoms.

Usage:
    python -u reverse/probes/client/frida-bundle-handler-watch.py --seconds 170
```

Addresses: `0x140000000`, `0x14029e840`, `0x14029f570`, `0x14029f6f0`, `0x14029f840`, `0x14029f8d0`, `0x14029f900`, `0x14029f9f0`, `0x1402a0100`, `0x145de9e40`, `0x146b5e0a0`, `0x146b5e1f0`, `0x146b5e360`, `0x146b5e480`, `0x146b6ea20`, `0x148590ab8`

## frida-bundle-log-string-watch

```text
Watch the GameMessagePort log strings to find the bundle receive/apply code.

WHY THIS EXISTS
===============
The question is discrete: is the client's wire-type-0x8 `ReplicatedStateBundle`
handler CALLED for the 46,407-byte spawn record? It cannot be answered by xref --
handlers are reached through virtual slots, so no `call` to a handler exists in
the image -- and the two anchors that were supposed to reach it measured ZERO
calls in a live world-entry run while 1015 calls landed on other functions of the
same processor vtable, i.e. the hooks were live and those two addresses were not
on the path.

Measured in this session, the other obvious route is closed too: the rung-17 log
strings in `.rdata` (`HandleUnexpectedMessage skipping ReceiveStateBundle ...`,
`clientContext == nullptr`, `player spawn succeeds`) have NO rip-relative
reference, NO imm64 reference and NO pointer-table entry anywhere in the loaded
image, so the logging call site cannot be found by scanning for the string's
address.

So this probe watches the STRINGS themselves. `MemoryAccessMonitor` on the two
pages that hold the GameMessagePort log cluster reports, for every read, the
accessing instruction address and the exact address read. That names the code that
logs each line -- and the line `HandleUnexpectedMessage skipping ReceiveStateBundle`
is emitted only on the bundle path, so the instruction that reads it sits inside
the function that decides what to do with the bundle.

The strings are used as identifiers here, not as a source of truth about behaviour:
every claim is cross-checked against the client's own Game.log from the same run.

Also hooked, as positive controls so a negative cannot be explained away:
  * 0x146455ec0 / 0x146447ac0 -- the two handlers VERIFIED on 1.460. If these fire
    in the same run, the hook mechanism itself is proven live.
  * 0x146b6ea20 / 0x14029f9f0 -- the supplied decode entry and +0x20 forwarder.
  * every distinct function of the player-manager vtable 0x1484fdb78, counted, so
    a "nothing fired" answer comes with the list of what did fire.

Usage:
    python -u reverse/probes/client/frida-bundle-log-string-watch.py --seconds 175
```

Addresses: `0x140000000`, `0x140294a00`, `0x14029f9f0`, `0x1407c3170`, `0x1407c5a60`, `0x1414ccfc0`, `0x1414d8a1c`, `0x14642e090`, `0x14642e3bc`, `0x14642e404`, `0x14642e444`, `0x14642e484`, `0x14642e4c4`, `0x14642e504`, `0x14643b468`, `0x14643b488`, `0x14643b4b0`, `0x146447420`, `0x146447aa8`, `0x146447ac0`, `0x146450b5c`, `0x146450dd0`, `0x146455c5c`, `0x146455eac`, `0x146455ec0`, `0x14645bf44`, `0x14645d510`, `0x14645d5fc`, `0x14645d8b0`, `0x14645d914`, `0x14645ef0c`, `0x146471b34`, `0x146471b5c`, `0x146471ec8`, `0x146b6ea20`, `0x1484fdb78`, `0x1484ff000`, `0x1484ffeff`, `0x1484fff20`, `0x1484fff38`, `0x1484fff50`, `0x1484fffd8`, `0x1484ffff0`, `0x148500000`, `0x148500060`, `0x1485006f0`, `0x148500760`, `0x1485007c0`, `0x148500810`, `0x148500860`, `0x1485008f8`, `0x148500930`, `0x148500960`, `0x148500990`, `0x1485009c8`, `0x1485009f0`, `0x148500a48`, `0x148500a58`, `0x148500a60`, `0x148500a90`, `0x148500ab0`, `0x148500ac0`, `0x148500ae8`, `0x148500af8`, `0x148500b14`, `0x148500d28`

## frida-log-string-diag

```text
Diagnose why no rip-relative xref to the rung-17 log strings was found.

WHY THIS EXISTS
===============
`frida-log-xref-scan.py` resolved zero `lea reg,[rip+disp32]` / `mov
reg,[rip+disp32]` references to any log string in the loaded image. Zero is a
result that needs an explanation before it can be believed: either the client does
not address those strings that way, or the scanner is broken.

So this probe separates the two, without assuming which:

  1. Scanner sanity: count raw matches for one rip-relative pattern in the loaded
     r-x range, and resolve a *self-test* case -- a `lea` whose target is checked
     against the bytes it points at. A scanner that reports 0 raw matches for
     `48 8d 0d` in 133 MB of code is broken, not informative.
  2. Alternative addressing: scan the whole image for the 8-byte little-endian
     value of each string address. That finds `mov reg, imm64` loads and any
     pointer table entry that names the string, which is where MSVC-style logging
     tables keep their messages.
  3. Structure: dump the bytes around the string cluster so the layout (a bare
     literal, or a record with a level/category field) can be read off directly.

Usage:
    python -u reverse/probes/client/frida-log-string-diag.py
```

Addresses: `0x140000000`, `0x1484ffe00`, `0x1484ffeff`, `0x1485006f0`, `0x148500708`, `0x148500711`, `0x14850073e`, `0x1485009c8`, `0x1485009f0`, `0x148500a2c`, `0x148501200`

## frida-log-write-backtrace

```text
Find the code that emits a Game.log line by hooking the file write itself.

WHY THIS EXISTS
===============
The 0x8 handler cannot be found by xref (handlers are reached through virtual
slots) and cannot be found from the log strings either: measured in this session,
`HandleUnexpectedMessage skipping ReceiveStateBundle ...` at `.rdata`
`0x1485006f0` has NO rip-relative reference, NO imm64 reference and NO pointer
table entry anywhere in the loaded image, so the "resolve the format string"
route is closed on this build.

What is left is the other end of the same fact: the client writes that line to
`Game.log`. Hooking the write primitive captures the text and the call stack that
produced it, which names the logging function and the function that decided to log
-- i.e. the bundle receive/apply path, arrived at from behaviour rather than from
a guessed address.

Two write primitives are hooked, because which one the engine uses is not known
here: the C runtime `fwrite`/`fputs`/`_write` family and `WriteFile`. Whichever
fires is the answer, and the capture says which.

The client's own log is the ground truth this probe is checked against: a hook
that is live must report the same lines the log contains, with the same
timestamps around them.

Usage:
    python -u reverse/probes/client/frida-log-write-backtrace.py --seconds 180
```

Addresses: `0x140000000`, `0x1485006f0`

## frida-log-xref-scan

```text
Find the code that emits the rung-17 log lines, by scanning the loaded image.

WHY THIS EXISTS
===============
The 0x8 handler cannot be found by xref: the decode entry `0x146b6ea20` reaches
handlers through a virtual slot, so no `call` to a handler exists in the image.
The rung-17 evidence in `research/findings/2026-10-26-rung-17-accepts-and-waits-superseded.md` quotes log lines the client
prints on exactly the path in question:

    HandleUnexpectedMessage skipping ReceiveStateBundle for bundle message
    due to clientContext == nullptr
    ProcessPendingReliableMsgQueue processing N messages from m_pendingUnexpectedMsgs
    Calling clientContext->Initialize
    player spawn succeeds
    Failed to unmarshal
    ValidationError

A pointer to one of those format strings is a direct handle on the function that
prints it. That function is the bundle receive/apply decision point, which is a
second route to the handler that does not depend on any vtable guess -- and a
route that can be checked, because its hits must be consistent with the log the
client actually wrote.

The scan is `lea reg,[rip+disp32]` / `mov reg,[rip+disp32]` over the loaded r-x
range, keeping only references that land inside the log-string windows. False
positives are excluded by construction: a stray byte sequence that happens to look
like a lea would have to point at a 4-byte-exact offset inside a known string.

This reads the running process. Nothing is opened as a file and no decompiler or
static analyser touches the private copy.

Usage:
    python -u reverse/probes/client/frida-log-xref-scan.py
```

Addresses: `0x140000000`, `0x146b6ea20`, `0x147efa100`, `0x147efa700`, `0x148042900`, `0x148042a00`, `0x1481589c0`, `0x148158a80`, `0x1484ca340`, `0x1484ca420`, `0x1484d7400`, `0x1484d7500`, `0x1484fdc00`, `0x1484fde00`, `0x1484ffe00`, `0x148500b00`, `0x148590b00`, `0x148592100`, `0x148592580`, `0x148592700`, `0x1486fd980`, `0x1486fda40`

## frida-carrier-65c-handler

```text
Does our server's `0x65c` self-ident reach its client handler? (dispatch vs guard)

CONTEXT. The rung-15 gate is: handler `FUN_146455ec0` (wire `0x65c`,
PlayerManagerSelfIdentificationMsg) -> `FUN_145a88140` -> `[carrier+0xA0] = 2`, gated by
`(GUID at param_5 == local player GUID) || (*FUN_14100a1f0() == 0) || (param_6[10] != 0)`.
Against the PYTHON world the store fires and the client crosses; against OUR Rust server
the flag stays 1 and the store never fires. This probe answers the fork:

  * `call-65c` appears  -> the `0x65c` DID reach the handler; the guard is what fails.
  * `call-65c` missing  -> the `0x65c` never reaches the handler (dispatch/framing/order).

It also logs, per `0x65c` call, `param_5` (+4..+0x14, the compared GUID) and `param_6` (+10
byte), plus the return address (the dispatcher), and counts the `0x663` handler
(`0x146447ac0`) and the setter as controls.

Usage:
  python ef.py probe frida-carrier-65c-handler --timeout 600
  (run against the PYTHON world first, then the Rust server; compare call counts)
```

Addresses: `0x140000000`, `0x14100a1f0`, `0x145a88140`, `0x146447ac0`, `0x146455ec0`

## frida-carrier-a0-watchpoint

```text
Find the writer of the carrier state flag `[carrier+0xA0]` with a HARDWARE watchpoint.

WHY. The rung-15 gate (`WaitingForActorGameConnection` -> `WaitingForSpawnPoint`) is
client-local Carrier state: `[carrier+0xA0] == 2` (getter VA `0x145A934A0` =
`cmp dword [rcx+0xA0], 2 ; sete al ; ret`, 1.460.6033.6024067). A static sweep of the
image found no `mov dword [reg+0xA0], 2`, so the store that raises the flag to 2 can only
be found live. This probe hooks the getter to recover the carrier pointer, arms a
**write** hardware watchpoint on `[carrier+0xA0, 4)`, and reports the faulting store
address (its RVA) with the value written and a backtrace -- naming the code that should
have moved the client past rung 15.

Read-only: a hardware watchpoint does not modify memory. Private no-EAC client only.
Run against the PYTHON lab world, where the client does reach state 2.

STATUS 2026-11-02: WIP / UNVERIFIED. It attaches and arms the watchpoint only once the
getter runs; in the first live attempts the private client hung before character select,
so the getter never ran and no carrier store was caught. An early version also reported
unrelated exceptions; the handler now ignores PCs outside NewWorld.exe. It has NOT yet
been observed to capture the store of 2.

Usage:
  python ef.py probe frida-carrier-a0-watchpoint --timeout 600
```

Addresses: `0x140000000`, `0x145a934a0`

## frida-carrier-dispatch

```text
Which handlers does the client's record dispatcher invoke? (Rust vs Python)

CONTEXT. Rung 15 is stuck against our Rust server because the client never dispatches our
ladder records to their handlers (`frida-carrier-65c-handler.py`: 0x65c handler 0 against
Rust, 1 against the Python world). `FUN_14647c210` is the generic dispatcher: it resolves a
handler from a table and calls it indirectly --

    v0  = *param_1
    A   = *(longlong *)(v0 + 0x68)
    off = *(int *)(A + 0x14)
    h   = **(void ***)(v0 + 0x68 + off)      // the code pointer it calls

This probe hooks `0x14647c210`, decodes `off` and the resolved handler RVA per call, and
counts them. Known handler RVAs: `0x65c` -> `0x146455ec0`, `0x663` -> `0x146447ac0`.

If our Rust run's handler map lacks `0x146455ec0`/`0x146447ac0` (while the Python run has
them), the ladder records are dropped BEFORE dispatch -- the fault is upstream of the
message processor.

Usage:
  python ef.py probe frida-carrier-dispatch --timeout 600
```

Addresses: `0x140000000`, `0x146447ac0`, `0x146455ec0`, `0x14647c210`

## frida-carrier-enqueue-pc

```text
Name the client code that ENQUEUES an inbound record, using the Python control.

Method (1.460-native, no inherited VAs): hook the drainer `FUN_146b6e7c0` (validated), read
its queue (`processor+0x50`), and arm a WRITE hardware watchpoint on the queue's int64 item
count (`queue+0x30`). The drainer decrements that counter, so its own writes are filtered by
PC range; every OTHER writer is the ENQUEUE (the parse step that accepted a record). Run
against the PYTHON world first -- the queue really fills there (maxDepth 28), so the enqueue
must fire and its PC is named with evidence. Then run against the Rust server and compare.

Read-only: hardware watchpoints do not modify memory.

Usage:
  python ef.py probe frida-carrier-enqueue-pc --timeout 600
```

Addresses: `0x140000000`, `0x146b6e7c0`, `0x146b6ea13`

## frida-carrier-inbound-chain

```text
Does the inbound parse chain run against the Rust server? (three validated-adjacent hooks)

Chain (1.460, all inside NewWorld.exe next to the drainer):
  FUN_146b701b0  parse: builds the typed object from the inbound record
  FUN_146b707d0  type dispatch: ten-GUID switch; fallback enqueues
  FUN_146b6d590  enqueue: pushes {object, owner} into the ring, bumps queue+0x30

`FUN_146b6d590` is validated (captured as the enqueue PC against the Python control).
Run against the Rust server: if the PARSE never fires, the bytes never reach the parser
(routing/DTLS layer); if the parse fires but the enqueue never does, the parse REJECTS our
records. Read-only.

Usage:  python ef.py probe frida-carrier-inbound-chain --timeout 600
```

Addresses: `0x140000000`, `0x146ae5a70`, `0x146b6d590`, `0x146b701b0`, `0x146b707d0`

## frida-carrier-parse-caller

```text
Name the decoder/router that calls the client's record parser.

`FUN_146b701b0` is the parse step (validated: it runs in the Python control and starves
against the Rust server). It is reached through a vtable, so a static `--callers-of`
finds nothing. This probe records the return address of every parse call, which IS the
caller -- the decode/router -- and counts it. Run against the Python control to name the
router with 1.460-native evidence, then against the Rust server to see whether it fires.

Read-only. Usage:  python ef.py probe frida-carrier-parse-caller --timeout 600
```

Addresses: `0x140000000`, `0x146b701b0`

## frida-carrier-queue-depth

```text
How deep is the client's inbound message queue? (Rust vs Python)

The drainer `FUN_146b6e7c0` pops from a concurrent queue at `processor+0x50`, and its
64-bit item count lives at `queue+0x30` (decompiled: `plVar5 = (longlong *)(piVar12 + 0xc);
*plVar5 = *plVar5 + -1;`, where piVar12 is an `int *`). A depth that reaches 1 proves a
record was ENQUEUED (the parse accepted it); a depth that stays 0 while the drainer runs
proves nothing is ever enqueued -- the loss is in the parse, before the queue.

Read-only. Usage:
  python ef.py probe frida-carrier-queue-depth --timeout 600
```

Addresses: `0x140000000`, `0x146b6e7c0`

## frida-v3-watch

```text
Watch whether the client ever BUILDS the V3 registration request.

The client never sends channel-0 data to our REP server. Two possibilities:
(a) it never tries (missing server signal), (b) it tries and the send fails.
This hooks the V3 request builder (identified by its unique strings) and the
DTLS send path, so one JUGAR press tells us which.
```

Addresses: none
