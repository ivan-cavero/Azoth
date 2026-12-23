# Retired Frida probes (client 1.400 era)

118 probes deleted on 2026-12-23. Their addresses belong to older client builds, so they
must not be attached to 1.460 (`30fe6461...`). The source is in git at commit `f52f29d1` and in
`.azoth/archive/builds-1.400/probes-f52f29d1.zip`.

A model drafted the question, method and result of each entry from the script. The last
line of an entry lists every code address a script found in the source; trust the source
over the draft. An address marked "(not literal)" was not found as text in the source.

The first four entries were written by hand: those probes were deleted after a check
against the 1.460 executable showed that their addresses do not belong to it.

## frida-activity-timer.py

- **Question:** Which instruction writes the client's network activity stamp (`obj+0xAA8`), the value behind "Time since last response"?
- **Method:** Hooks `FUN_14486c740` to get the object, then watches `[obj+0xAA8, obj+0xB00)` for writes. Reads only.
- **Result:** None in the source. It says that nothing in the 1.400 corpus writes the field directly.
- `0x14486C740`, `0x14487B300`: on 1.460 both are inside other functions (`0x14486c3b0`, `0x14487b2b0`).
- `0x149F21054`: threshold global of 1.400.

## frida-carrier-decoder.py

- **Question:** Does the `0x65c` record from the Rust server die in the client's record decoder or in the queue?
- **Method:** Hooks the decoder and the type switch, and lists every `00 01 <type>` it sees.
- **Result:** It measures nothing. On 2026-11-05 it reported `decodes=0 dispatch=0 pushes=0` with both servers. `frida-carrier-queue-depth.py` replaced it.
- `0x146B6EB70`, `0x146B6F190`: on 1.460 both are inside other functions (`0x146b6ea20`, `0x146b6efe0`).
- `0x146B6E7C0`: the drainer, valid on 1.460.

## frida-resolve-predicate.py

- **Question:** Which function is `[pGame+0x28]->vtable[0x88]`?
- **Method:** Reads the pointers once from the global and prints each step. No hooks.
- **Result:** None in the source.
- `0x14A7BA0E0`: global of 1.400. Nothing in the 1.460 executable refers to it.

## frida-set-deferred-depth.py

- **Question:** What changes when the client runs more than one batch of deferred actions per frame?
- **Method:** Writes the batch limit in memory. The default is 0, which the client treats as one batch.
- **Result:** None in the source.
- `0x14A321A4C`: global of 1.400. Nothing in the 1.460 executable refers to it.

## frida-20min-exit.py

- **Question:** What calls the 20-minute self-exit decision, and what is the ordered call chain with the client's clock for each anchor hit?
- **Method:** Uses Interceptor.attach on the four anchors (FUN_146420610, FUN_146444b10, FUN_146445e10, FUN_14486c740); on each onEnter it records args[0], the client clock via a NativeFunction at 0x141413890, and Thread.backtrace(this.context, Backtracer.ACCURATE), then sends JSON and logs it. Read-only; private no-EAC client, Steam untouched.
- **Result:** Docstring records the private session ending by itself at exactly 20:00 after the player spawns (measured 20:00, 20:01, 20:01, 20:02, 20:00 across five runs) and ending cleanly: `CGame::ActorContainerDisconnect` -> `CGame exiting to main menu` -> `Cleanup()`, with `transportError` 0 and `OnLocalNetworkConnectionWarning` 0. It warns the trigger is not visible statically: `FUN_146444b10` has no direct callers, and `FUN_146420610` is reached from a delegate/virtual dispatch; the exact log string is `CGame::ActorContainerDisconnect` (0x1484fd180) and the only function that references it is `FUN_146420610`.
- `0x146420610`: FUN_146420610, CGame::ActorContainerDisconnect (the anchor)
- `0x146444B10`: FUN_146444b10, "exit-to-main-menu" / "CGame exiting to main menu"
- `0x146445E10`: FUN_146445e10, the InGame activity watchdog ("ingame-watchdog")
- `0x14486C740`: FUN_14486c740, per-frame reader of obj+0xAA8 ("time since last response") ("perframe-aa8-reader")
- `0x141413890`: nowFn, the client's own clock NativeFunction
- **Addresses in the source:** `0x140000000`, `0x141413890`, `0x14486c740`, `0x146420610`, `0x146444b10`, `0x146445e10`, `0x1484fd180`

## frida-aa8-catch.py

- **Question:** Who writes the connection object's +0xAA8 ("last response") field, and what accesses occur at that field, when the per-frame reader supplies the object?
- **Method:** Hooks the per-frame reader FUN_14486c740 (and HUD FUN_14487b300) with Interceptor.attach to keep the object pointer, dumps its vtable entries as RVAs, and arms Frida MemoryAccessMonitor on [obj+0xAA0, 16) (configurable --watch/--len), re-arming after every access and logging operation plus the faulting instruction pointer. Read-only except for the access monitor's page protection; private no-EAC client, Steam never touched.
- **Result:** Docstring says two live probes measured the field as stale during the sampled windows; a later probe found eight objects with +0xAA8, and a single-object poke left the HUD red. It warns a full-object memory reset must be verified against the actual HUD and is not a server-side fix; a static search of the 423,579-function corpus found no store of a clock value into [reg+0xAA8]. It also notes the writer is either reached indirectly or does not run at all in the sessions.
- `0x14486C740`: FUN_14486c740, per-frame reader (PERFRAME)
- `0x14487B300`: FUN_14487b300, HUD that renders "Time since last response" (HUD)
- `0x141413890`: NOW / nowFn clock function
- **Addresses in the source:** `0x140000000`, `0x141413890`, `0x14486c740`, `0x14487b300`

## frida-aa8-poll.py

- **Question:** Whether the connection object's +0xAA8 ("last response") stamp changes over time, by polling it and logging every change and heartbeat.
- **Method:** Hooks FUN_14486c740 with Interceptor.attach to capture the object pointer and the +0xAA8 address from rcx, then samples *(obj+0xAA8) every 250 ms with setInterval, logging every change and a steady heartbeat every 20 ticks (5 s). Read-only; private runtime only (no EAC).
- **Result:** Docstring warns that the previous probe used MemoryAccessMonitor, which DISARMS after its first hit (so 'one access' proved nothing). It also states that in a working session the stamp must be refreshed whenever the server answers, and the user sees the gauge only climb.
- `0x14486c740`: FUN_14486c740, per-frame reader that supplies the object pointer (rcx)
- **Addresses in the source:** `0x140000000`, `0x14486c740`

## frida-aa8-watchpoint.py

- **Question:** What writes the connection object's +0xAA8 with a hardware watchpoint, by reporting the faulting instruction address and value?
- **Method:** Hooks the per-frame reader FUN_14486c740 (and HUD FUN_14487b300) with Interceptor.attach to get the object pointer, then uses Thread.setHardwareWatchpoint on [obj+0xAA8, 8) with condition 'w' and a Process.setExceptionHandler that reports the faulting instruction address and value before resuming. Read-only; hardware watchpoints do not modify memory; private no-EAC client.
- **Result:** Docstring says a sampled object had a frozen timestamp; later probes found eight objects with +0xAA8, and a poke of only the first object left the HUD red. It warns this read-only watchpoint does not establish that resetting every object clears the live indicator, and no memory poke proves a server-side ALC handshake; a static sweep of the 423,579-function corpus found no store of a clock into [reg+0xAA8]. It also states the HUD's red cable icon is a pure function of `now_ms - *(obj+0xAA8)`.
- `0x14486C740`: FUN_14486c740, per-frame reader (PERFRAME)
- `0x14487B300`: FUN_14487b300, HUD (HUD)
- `0x141413890`: nowFn clock function
- **Addresses in the source:** `0x140000000`, `0x141413890`, `0x14486c740`, `0x14487b300`

## frida-aa8-writer.py

- **Question:** What writes the connection object's +0xAA8 (the "last response" stamp) when the per-frame reader supplies the object?
- **Method:** Hooks FUN_14486c740 with Interceptor.attach to grab the object pointer (rcx), then arms MemoryAccessMonitor on [obj+0xAA8, 8] and logs every access with the faulting instruction address. Read-only; private runtime only (no EAC).
- **Result:** Docstring says FUN_14487b300 (the debug HUD) prints "Time since last response" as `now - *(obj+0xAA8)`, and FUN_14486c740 reads the same field. It states the client shows that gauge climbing and never resetting, i.e. whatever is supposed to stamp +0xAA8 never runs.
- `0x14486c740`: FUN_14486c740, per-frame reader that grabs the object pointer (rcx)
- **Addresses in the source:** `0x140000000`, `0x14486c740`, `0x14487b300`

## frida-activation-probe.py

- **Question:** What happens immediately after state 13 becomes 14, specifically whether [this+0x48] is NULL and whether its virtual call at vtable+0x20 is made.
- **Method:** Uses Frida `Interceptor` hooks in NewWorld.exe: a hook at 0x14644a8bd captures the GameConnection pointer from RBX, and a hook at 0x14644a8c4 is the case-0xd getter-call hook (its saved RBX is not used). A 500 ms timer reads [gc+0x1530] until it is 14, then reads [gc+0x48], resolves the pointer at vtable+0x20, and dynamically hooks that virtual function to log its call; 0x14644a948 is defined as the state-store address but is not attached.
- **Result:** The comments state that from the 0x14644a8bd disassembly the transition site ends at ~0x14644a95a, and that 0x14644a952 is the post-transition `lea rcx,[rbp+0x30]` instruction; no live measured result is stated.
- `0x14644a948`: state-store instruction (`mov [rbx+0x1530], 0xe`), defined as STATE_STORE but not attached
- `0x14644a8c4`: case-0xd getter call hook; script says it fires each frame while in state 13
- `0x14644a8bd`: case-0xd frame hook used to capture the GameConnection pointer from RBX; also the disassembly address referenced in the comments
- `0x14644a952`: post-transition instruction (`lea rcx,[rbp+0x30]`) after the state store
- `0x14644a95a`: approximate end of the transition site in the 0x14644a8bd disassembly
- **Addresses in the source:** `0x140000000`, `0x14644a8bd`, `0x14644a8c4`, `0x14644a948`, `0x14644a952`, `0x14644a95a`

## frida-actor-guards.py

- **Question:** Which of the four guards stops the local-player actor build after the first guard has passed.
- **Method:** Attaches Frida `Interceptor` hooks to each guard/checkpoint address and increments per-address counters, with a separate hook on the property lookup 0x146165FF0 that records object, id, and return value for the first ten calls. Counts are sent every 10 seconds so the first address whose count stops rising is the culprit; the script writes nothing.
- **Result:** Measured 2026-09-27: the record handler FUN_141717fc0 runs 283 times and the parsed `interestId` ([rbp+0x268], written by the visitor registered at 0x14171800c) is 1 exactly 30 times, so the first guard (141718247 cmp / 14171824f jne) passes.
- `0x141717fc0`: FUN_141717fc0, the record handler
- `0x14171800c`: visitor registered here; writes the parsed `interestId`
- `0x141718247` (not literal): first guard: `cmp word ptr [rbp+0x268], 1`
- `0x14171824f` (not literal): first guard: `jne 0x141718398`
- `0x141718398`: skip target used by the guard branches
- `0x141718255`: block start reached when interestId == 1 (interest_is_1)
- `0x14171825c` (not literal): `mov rax, [r13+0x850]` before the slot call
- `0x14171825F`: call [rax+0x20], the "slot ready?" call (slot_call)
- `0x141718264` (not literal): `je 0x141718398` skip branch after the slot call
- `0x14171826A`: after that call returned true (slot_true)
- `0x1417182a3` (not literal): `cmp qword ptr [rax], 0` guard
- `0x1417182a7` (not literal): `jne 0x141718398` skip branch after that guard
- `0x1417182AD`: after that guard passed (guard3_pass)
- `0x1417182CE`: call 0x146165ff0(obj, 3), the property/component lookup (prop_call)
- `0x146165FF0`: property/component lookup function; also hooked as prop_lookup
- `0x1417182d5` (not literal): `je 0x14171836d`, branch that skips the actor build
- `0x1417182DB`: actor build: "newActorId" path (actor_build)
- `0x14171836D`: skip path (skip_path)
- **Addresses in the source:** `0x140000000`, `0x141717fc0`, `0x14171800c`, `0x141718255`, `0x14171825f`, `0x14171826a`, `0x1417182ad`, `0x1417182ce`, `0x1417182db`, `0x14171836d`, `0x141718398`, `0x146165ff0`

## frida-aim-camera.py

- **Question:** Whether the live camera can be pointed at the first real-world actor and kept there against the follow-cam.
- **Method:** Attaches a Frida `Interceptor` hook at 0x146800d10 to capture the manager pointer from args[0], then walks the manager's cell array (mgr+0x110, count from mgr+0x108 plus 1) and linked nodes to find an actor whose vtable pointer lies inside the NewWorld.exe module; it reads the actor position from +0x14c/+0x15c/+0x16c. It obtains the camera via global 0x14a7ba0e0 -> +0x88 -> vtable+0x318, writes camera position at +0x54/+0x64/+0x74 to actor x+8, y-12, z+4, and re-applies every 500 ms and at the start of matrix rebuild (hook 0x145f62e80).
- **Result:** Not stated in the script.
- `0x146800d10`: hook used to capture the manager pointer from args[0]
- `0x14a7ba0e0`: global pointer used to reach the camera object (global -> +0x88 -> vtable+0x318)
- `0x145f62e80`: start of the matrix rebuild; re-applies the aim there
- **Addresses in the source:** `0x140000000`, `0x145f62e80`, `0x146800d10`, `0x14a7ba0e0`

## frida-alc-door-live.py

- **Question:** The ALC pointer, the stamp, and the message types that arrive, to settle item 1 and item 2 of the 2026-10-11 order.
- **Method:** Uses Frida `Interceptor` hooks in NewWorld.exe to capture both classes: 0x14486c740 (class B per-frame reader) and 0x144837360 (gate reading `(*(this+0x80))+0xAA8` to reach class A), plus 0x1449309b0 (class A constructor/only writer). It reads +0xAA0, +0xAA8 and computes age with NOW 0x141413890, while hooking 0x1461acfe0 to read the 16-byte type GUID written by the typed dispatcher and counting control calls at 0x146b6f190 and 0x143f97d10; an RPC status() is polled by the Python driver and logged to JSONL, with type names looked up in typeindex.json including a byte-swapped GUID form.
- **Result:** A previous probe read only class B and reported `aa0 = 0` and a frozen stamp. The script gives interpretation paths but no new measured result.
- `0x1483874d8`: class B HUD object primary vtable, read by FUN_14486c740
- `0x148399480`: class A connection/input-response state object vtable, reached as *(owner+0x80)
- `0x14486C740`: class B per-frame read of +0xAA8 (the HUD painter)
- `0x1449309B0`: class A vtable slot 11: the only writer of class A +0xAA8
- `0x144837360`: gate reading (*(this+0x80))+0xAA8 -> class A
- `0x1461ACFE0`: typed dispatcher: writes the 16-byte type GUID
- `0x146B6F190`: typed inbound dispatcher (control counter)
- `0x143F97D10`: ReceivePlayerPositionClientMsg reader (control counter)
- `0x141413890`: NOW function used to compute age
- **Addresses in the source:** `0x140000000`, `0x141413890`, `0x143f97d10`, `0x144837360`, `0x14486c740`, `0x1449309b0`, `0x1461acfe0`, `0x146b6f190`, `0x1483874d8`, `0x148399480`

## frida-alc-live.py

- **Question:** Who, if anyone, moves the connection's "last response" stamp, and whether the singleton that carries the stamp is polled every frame or read once.
- **Method:** Uses a Frida `Interceptor` hook at 0x14486c740 to capture the connection object, then arms process-wide `MemoryAccessMonitor` on [conn+0xAA8, 8) and re-arms it after every access to log operation and faulting instruction. It also hooks the singleton lookup 0x1416ba900 to count tags (especially 0x70cd8b77), plus control counters at the constructor 0x1449309b0, typed inbound dispatcher 0x146b6f190 and position reader 0x143f97d10, and exposes status via RPC with age computed by NOW 0x141413890.
- **Result:** An earlier probe armed a thread hardware watchpoint on [conn+0xAA8, 8) with the `w` condition and saw zero writes; the script warns this is not trustworthy on its own because a hardware watchpoint only traps the thread it is set on. It also warns that the dispatcher counter must be non-zero in a live session, otherwise the hook addresses are wrong and every "0 calls" conclusion in the atlas has to be re-examined; the HUD thresholds are 15000 ms and 2000 ms (not a 20-minute session timer).
- `0x14486C740`: per-frame: reads conn+0xAA8
- `0x1449309B0`: connection constructor; fills conn+0xA98..0xAB8 from the singleton
- `0x1416BA900`: FUN_1416ba900(container, tag) -> settings struct; singleton lookup
- `0x146B6F190`: typed inbound dispatcher (control counter)
- `0x143F97D10`: ReceivePlayerPositionClientMsg reader (control counter)
- `0x141413890`: NOW function used to compute age
- **Addresses in the source:** `0x140000000`, `0x141413890`, `0x1416ba900`, `0x143f97d10`, `0x14486c740`, `0x1449309b0`, `0x146b6f190`

## frida-alc-stamp.py

- **Question:** Did the ALC local client's "last response" stamp change over time, and when?
- **Method:** Hooked the per-frame ALC update at 0x14486C740 with Frida Interceptor to capture args[0] as the ALC object (the hook stays attached but does nothing after the first capture), then a Python loop polled +0xAA8 every --poll and called the clock at 0x141413890, logging each stamp change and the computed age to JSONL. It is read-only: it hooks one function and reads two fields.
- **Result:** Docstring reports that no static writer was found: of the 42 instructions that write `[reg+0xAA8]`, the two that looked like "store now" are a profiler initialiser and a function-pointer table constructor, and none of the 42 calls the clock. It also states the probe is read-only and writes nothing.
- `0x14486C740`: per-frame ALC local client update (args[0] IS the ALC object); docstring calls FUN_14486c740 the icon-state function
- `0x141413890`: the clock the age is computed against
- `0x14487b300`: FUN_14487b300, the debug-text function that prints "Time since last response: %s" and "Input Latency: %.3f ms  Rollback Count = %u"
- `0x141054d80`: FUN_141054d80, the printing/format function called by the debug-text function
- **Addresses in the source:** `0x140000000`, `0x141054d80`, `0x141413890`, `0x14486c740`, `0x14487b300`

## frida-bind-valid-actor.py

- **Question:** Can the local player be bound to a manager node whose actor has a real, in-image vtable, and which node is chosen?
- **Method:** Hooked 0x146800d10 to capture the manager pointer from args[0]; every 2 s it read the node table (cells at mgr+0x110, count from mgr+0x108+1), walked the nodes, accepted an actor whose first qword points inside NewWorld.exe, picked the good node with the smallest id, then set the ready flag at mgr+0x10 and wrote that id into mgr+8 as two u32 halves. It reports the injected node and the manager id.
- **Result:** Docstring model (2026-09-24) says the manager table holds 14 nodes: 13 have node+0x10 = a large value (2.2e12 range) and node+0x28 = an actor whose first qword is a real vtable (nw+8033f90), marked USABLE; 1 has node+0x10 = 13 and node+0x28 = garbage (ffff8008...), the node injected earlier, which is said to have crashed the getter at +0x104285d. It concludes the earlier "id 13" was the wrong node.
- `0x146801040`: FUN_146801040, which compares `*(mgr+8)` against `node[2]` == `*(node + 0x10)` and dereferences `node[5]` == `*(node + 0x28)` as the actor
- `0x146800d10`: GATE; hooked to read args[0] as the manager pointer
- **Addresses in the source:** `0x140000000`, `0x146800d10`, `0x146801040`

## frida-bundle-chain.py

- **Question:** Which links of the StateBundle chain actually run during a world attempt, and where does the local-player record path stop?
- **Method:** Hooked six functions listed in the script with Frida Interceptor, logged the first 4 entry bytes of each, counted hits (first 4 hits per function sent), and reported counts every 15 s. It writes nothing.
- **Result:** Docstring says the client never logs `Received new local player metadata` (the record-id-1 path in FUN_141717fc0), so the local player actor is never created and the world renders black with no camera. It also warns this is private runtime only (no EAC in-process; the kernel hook on LoadContextAndLevel/the reader does not cover these entries).
- `0x14643E7B0`: HandleUnexpectedMessage / bundle dispatcher
- `0x146448CD0`: LoadContextAndLevel
- `0x14175CCC0`: StateBundle handler (loops the records)
- `0x146AF20D0`: record parser ([record_id][fragment_count] + fragments)
- `0x146AF2340`: fragment processor
- `0x141717FC0`: local-player record handler (logs "Received new local player metadata" for record id 1)
- **Addresses in the source:** `0x140000000`, `0x141717fc0`, `0x14175ccc0`, `0x14643e7b0`, `0x146448cd0`, `0x146af20d0`, `0x146af2340`

## frida-burst-capture.py

- **Question:** Which stages of the type-0x08 replay bundle pipeline and the gate chain of the local-player manager context execute during the one replay burst after world entry?
- **Method:** Hooked many listed functions with Frida Interceptor to increment per-stage counters, read MSVC strings and manager/state fields, recorded record IDs and a per-thread record stack, and sent a snapshot every 5 s into a JSONL log. It is read-only.
- **Result:** Docstring records that on 2026-10-01 a fresh run (PID 23200) had every counter of this probe at 0 while Game.log showed the 26-message drain and all 43 chunks of the 46 KB bundles Carrier-ACKed; it warns a zero is only meaningful next to the CONTROL counter (`frameTick == 0` means the hooks never ran, not that the pipeline is dead). It also notes the replay is a ~3 s burst right after world entry and that attaching later produced a wrong "the pipeline is dead" conclusion on 2026-09-30; attach before the client enters the world, which happens 2-17 min after launch.
- `0x145aa23f0`: FUN_145aa23f0, per-frame tick; CONTROL: if this is 0 the probe is dead; also called the connection-wrapper tick (only while a REP connection exists)
- `0x146b6f190`: FUN_146b6f190, typed-stream dispatch (10-GUID compare after the reader)
- `0x146b6d180`: FUN_146b6d180, ring-queue drain (main-thread object queue)
- `0x146af20d0`: FUN_146af20d0, bundle split (per state-bundle message)
- `0x141717fc0`: FUN_141717fc0, record visitor (per record; collected from EDX)
- `0x14178db00`: FUN_14178db00, portrayal (per entity)
- `0x1415e68b0`: FUN_1415e68b0, portrayal-table insert (per entity)
- `0x14178ec80`: FUN_14178ec80, removal/destruction (not actor creation)
- `0x141563e20`: FUN_141563e20, actor factory (per actor)
- `0x14683c8d0`: FUN_14683c8d0, facet option apply (PlayerComponentClientFacet slot +0xb0)
- `0x146929df0`: FUN_146929df0, option status writer (writes state+0x318 = 1 or 2)
- `0x140fca4e0`: FUN_140fca4e0, local option lookup (thread-local store; found flag at out+0x40)
- `0x146764cd0`: FUN_146764cd0, manager gate dispatch (status +0x31c/+0x31d, calls the setter)
- `0x146928d80`: FUN_146928d80, manager context setter
- `0x1416adce0`: FUN_1416adce0, game-tick (drains the deferred-action queue once per frame)
- `0x145f62e80`: FUN_145f62e80, view-tick (per-frame view/camera update)
- `0x1416957c0`: FUN_1416957c0, local-player-prototype-builder
- **Addresses in the source:** `0x140000000`, `0x140fca4e0`, `0x141563e20`, `0x1415e68b0`, `0x1416957c0`, `0x1416adce0`, `0x141717fc0`, `0x14178db00`, `0x14178ec80`, `0x145aa23f0`, `0x145f62e80`, `0x146764cd0`, `0x14683c8d0`, `0x146928d80`, `0x146929df0`, `0x146af20d0`, `0x146b6d180`, `0x146b6f190`

## frida-caller-id.py

- **Question:** Which live call site calls the envelope unmarshal FUN_1461ac8d0, and what type ids does this build dispatch?
- **Method:** Hooked FUN_1461ac8d0 with Frida Interceptor and captured `this.returnAddress` on each call, grouped counts by return-address offset; read args[2] header words and `*param_3` type id, and sent the first 12 calls plus a summary every 2 s.
- **Result:** Docstring says static xrefs gave three callers of the envelope unmarshal FUN_1461ac8d0 (0x146a6ec17 / 0x146b086f2 / 0x146b6ec5f), but two of their containing functions report 0 live calls, so the hot path was mislabelled twice already; it says the probe will compare the 1.365 replay ids against what this 1.400 build dispatches.
- `0x1461ac8d0`: envelope unmarshal FUN_1461ac8d0 (hooked)
- `0x146a6ec17`: static xref caller of the envelope unmarshal
- `0x146b086f2`: static xref caller of the envelope unmarshal
- `0x146b6ec5f`: static xref caller of the envelope unmarshal
- **Addresses in the source:** `0x140000000`, `0x1461ac8d0`, `0x146a6ec17`, `0x146b086f2`, `0x146b6ec5f`

## frida-caller-watch.py

- **Question:** Which of the four Cleanup call sites fires, i.e. which hooked function runs immediately before the `Initialize -> Cleanup` pair in Game.log.
- **Method:** Uses Frida Interceptor on the functions containing the four call sites plus the teardown helper and 0x146455E90, sending the event name and args[0] on entry; the docstring says each hit logs a timestamped event and notes that hooking the `call` instruction cannot work reliably.
- **Result:** States there are exactly 4 `call 0x146455E90` in .text; warns that hooking the `call` instruction cannot work reliably. Nothing is written to the process. Private runtime only (no EAC).
- `0x146455E90`: Cleanup function; target of the four `call 0x146455E90` sites and hooked as `cleanup`
- `0x145A951BC`: teardown helper (called from the two guards)
- `0x14643EB8B`: inside FUN_14643E980 (after FUN_14644B280 != 0)
- `0x14643EC98`: inside FUN_14643E980 (after FUN_141717A20)
- `0x1464490F3`: LoadContextAndLevel failure branch (jne at 0x146448F72)
- `0x146448F72`: jne in the LoadContextAndLevel failure branch
- `0x145A95160`: teardown helper; hooked as `teardown`
- `0x14643E980`: the unknown function (resolve its start; nearest int3 boundary — verify with the probe); hooked as `fn_43e9`
- `0x146448CD0`: LoadContextAndLevel; hooked as `loadctx`
- `0x141717A20`: the call right before the 0x14643EC98 cleanup; hooked as `fn_1717a20`
- **Addresses in the source:** `0x140000000`, `0x141717a20`, `0x145a95160`, `0x145a951bc`, `0x14643e980`, `0x14643eb8b`, `0x14643ec98`, `0x146448cd0`, `0x146448f72`, `0x1464490f3`, `0x14644b280`, `0x146455e90`

## frida-cleanup-trace.py

- **Question:** Who calls `ClientContext::Cleanup`, which occurs in the same millisecond as `clientContext->Initialize()` and drops later state bundles with `clientContext == nullptr`.
- **Method:** Attaches Frida Interceptor to Initialize, Cleanup/flush, and LoadContextAndLevel; on entry it sends args[0], a snapshot of the receiver fields at offsets 0x80, 0x180, 0x190, 0x198, 0x1a0, 0x1a1, and 0x1a2, and an ACCURATE backtrace, with onLeave return values, writing nothing.
- **Result:** `LoadContextAndLevel` calls `clientContext->Initialize()` (0x14171B850) and, in the SAME millisecond, `Cleanup()`, so every later state bundle is dropped with `clientContext == nullptr`; patching the `[obj+0x88]` predicate flag AND its failure branch did NOT stop the cleanup. Build 1.400.6031.6004151. Private runtime only (no EAC) — see research/docs/EAC.md for the scoped ban.
- `0x14171B850`: `clientContext->Initialize()` (logs "[ClientContext] Initialize()")
- `0x146455E90`: the Cleanup/flush pair (logs "[ClientContext] Cleanup()")
- `0x146448CD0`: LoadContextAndLevel (the dispatcher)
- **Addresses in the source:** `0x140000000`, `0x14171b850`, `0x146448cd0`, `0x146455e90`

## frida-component-cluster.py

- **Question:** Whether the reflected-component instantiation cluster is ever entered, by which return address it is invoked, and what the create-vs-lookup byte ([container+8]) reads on those calls.
- **Method:** Attaches Frida Interceptor to the cluster entry and the two GameTransformComponent spawner functions; on entry it sends args[0], reads the byte at object+8 as the create-vs-lookup flag, and records the module-relative return address in hex.
- **Result:** The burst probe counted 0 calls to the actor factory FUN_141563e20, and the component cluster that would create a real GameTransformComponent / GameRigidBodyComponent (FUN_141761dd0-0x141763df4, landmarks in research/atlas/client-functions.json:component_cluster_table_driven) is never reached. Hooks are all read-only and attach to the private runtime only (no EAC).
- `0x141761dd0`: cluster entry; also in the component cluster range FUN_141761dd0-0x141763df4 (landmarks in research/atlas/client-functions.json:component_cluster_table_driven); hooked as `cluster`
- `0x141763df4`: end of the component cluster range FUN_141761dd0-0x141763df4 (landmarks in research/atlas/client-functions.json:component_cluster_table_driven)
- `0x141582430`: GameTransformComponent spawner; hooked as `transform` (docstring says same, plus the branch taken)
- `0x141582690`: GameTransformComponentClientFacet spawner; hooked as `transform-client-facet` (docstring says same)
- **Addresses in the source:** `0x140000000`, `0x141563e20`, `0x141582430`, `0x141582690`, `0x141761dd0`, `0x141763df4`

## frida-component-names.py

- **Question:** Whether the client ever tries to create GameRigidBody/CharacterController during world entry and, if so, for which entity, by reading the component names the client actually requests.
- **Method:** Attaches Frida Interceptor to the by-name reflected-component add plus the cluster entry and transform spawner hooks; for `byname` it reads args[2] as a UTF-8 NUL-terminated name, and for all hooks it sends args[0], the byte at args[0]+8, and the module-relative return address, writing JSONL logs.
- **Result:** Movement is blocked; the earlier explanation ("the local player has no physics components", local_player_has_no_physics_20261004) is UNPROVEN because it was measured against a component-GUID list shifted by one entry (see az_type_registry_verified_20261010). What is still proven is only that the player PREFAB ships no physics component. The player's 124 components come from the local slice, not the wire. Private runtime only (no EAC); all hooks are read-only.
- `0x141416740`: add reflected component by NAME (args[2]=char*), hooked as `byname`; docstring calls it FUN_141416740, hashes a NUL-terminated name
- `0x141761DD0`: cluster entry; hooked as `cluster`
- `0x141582430`: GameTransformComponent spawner; hooked as `transform`
- `0x141582690`: hook named `xfacet`
- `0x1415828F0`: hook named `xserver`
- **Addresses in the source:** `0x140000000`, `0x141416740`, `0x141582430`, `0x141582690`, `0x1415828f0`, `0x141761dd0`

## frida-context-init.py

- **Question:** What entry/return state and lazy-init flush occur around ClientContext lazy-init, and what writes the watched field at receiver+0x190.
- **Method:** Attaches Frida Interceptor to the lazy-init function and the flush function, sending snapshots of fields at offsets 0x80, 0x70, 0x1a0, 0x1a1, 0x1a2, 0x190, 0x198, and 0x1a8; it also enables a 1-byte MemoryAccessMonitor on receiver+0x190 and captures an ACCURATE backtrace on a write before disabling the monitor.
- **Result:** The 1.400 dispatcher calls FUN_146448cd0 before logging `ReceiveStateBundle ... clientContext == nullptr`; the probe logs only entry/return state and the lazy-init flush and never writes process memory. Private runtime only (no EAC).
- `0x146448CD0`: ClientContext lazy-init function (`FUN_146448cd0` in the docstring); hooked as `init`
- `0x146455E90`: lazy-init flush; hooked as `flush`
- `0x14643E7B0`: address assigned to local `msg`; no further role stated
- **Addresses in the source:** `0x140000000`, `0x14643e7b0`, `0x146448cd0`, `0x146455e90`

## frida-crash-probe.py

- **Question:** What is happening in the post-V3 SelfIdent spawn crash, and what objects and access-violation details are involved?
- **Method:** Uses Frida Interceptor.attach on the SelfIdent handler FUN_146454c00 and the crash site FUN_146b6f190; at the handler it reads fields from args[5] (offset 0, +0x28, +0x2c, +0x34) and sends args[2] through args[6], and at the crash site it reads args[1], then the object pointer, vtable, and vtable+0x30 pointer. It also installs Process.setExceptionHandler to send the exception type, address, RIP, RAX, RCX, and RDX, and returns false to let the process crash.
- **Result:** Not stated in the script.
- `0x146454c00`: SelfIdent handler (FUN_146454c00)
- `0x146b6f190`: crash site (FUN_146b6f190)
- **Addresses in the source:** `0x140000000`, `0x146454c00`, `0x146b6f190`

## frida-csdk-trace.py

- **Question:** Whether the ClientSDK/anticheat config lookup and FUN_146193620 run on Play, and what backtrace AZCore logs for ClientSDK/anticheat strings.
- **Method:** Stays attached with Frida Interceptor hooks on the config lookup 0x1461A54F0 (reads the key C string at args[1] and checks for anticheat/eos/game-security on return), FUN_146193620 (reports enter/leave and the return value), and 0x1402B6E60 (reads the C string at args[1], filters for anticheat/csdkerr/ClientSDK/authorized/eos_unknown, and sends a 12-frame ACCURATE Thread.backtrace with DebugSymbol).
- **Result:** Warning: Must stay attached (Interceptor).
- `0x1461A54F0`: config lookup hook
- `0x146193620`: FUN_146193620 / enable-anticheat lookup
- `0x1402B6E60`: AZCore logging hook for ClientSDK/anticheat strings
- **Addresses in the source:** `0x140000000`, `0x1402b6e60`, `0x146193620`, `0x1461a54f0`

## frida-deferred-actions.py

- **Question:** What the Javelin deferred-action queues contain during a private world attempt, including target IDs for actions passed through FUN_1416aecc0.
- **Method:** Uses Frida Interceptor.attach on FUN_1416adce0 to sample the two 0x50-byte queues at args[0]+0x1b8 and args[0]+0x1d8 (reads begin/end pointers, validates size, and samples up to 16 items' targetEntityId at +0x48 and vtable), and on FUN_1416aecc0 to count action lookups and read the target at args[2] and vtable at args[2]-0x48. Every 5 seconds it sends stats and reads the depth cap at 0x14a321a4c.
- **Result:** Warning: attach only after verifying that EasyAntiCheat is inactive for the exact process. Build-specific to NewWorld 1.400.6031.6004151.
- `0x1416adce0`: FUN_1416adce0, consumer of the two 0x50-byte queues
- `0x1416aecc0`: FUN_1416aecc0, action pass-through/lookup
- **Addresses in the source:** `0x140000000`, `0x1416adce0`, `0x1416aecc0`, `0x14a321a4c`

## frida-dispatch-dump.py

- **Question:** What function pointers are in the r14+0x28 dispatch list FUN_14137a4db walks, which component names and type GUIDs are created/resolved during the burst, and whether FUN_141763b70 runs and what its entity resolver returns.
- **Method:** Uses Frida Interceptor hooks on component create-by-name (0x141416740), GUID resolve (0x14145b890), dispatcher (0x14137a4db), and related burst functions, buffering up to 400 names/GUIDs and sending only aggregated batches every 2 seconds. At the dispatcher it walks the linked list starting at r14+0x28 (up to 24 nodes) and reads each node's function pointer at +0x10, subtracting the module base.
- **Result:** Comment warns that per-call string/byteArray marshaling overwhelmed the pipe at burst rate in the first version and produced a silent log. Docstring says attach EARLY (scripts/run-instrumented-attempt.py flow), then enter the world.
- `0x141416740`: FUN_141416740 = FNV create-by-name (component names)
- `0x14145b890`: FUN_14145b890, type GUID resolver
- `0x14137a4db`: FUN_14137a4db, dispatcher that walks the list at r14+0x28
- `0x141570190`: delegateTarget / portrayDelegate hook
- `0x146928d80`: mgrSetContext
- `0x146929df0`: gateWriter
- `0x141763b70`: FUN_141763b70, GameTransformComponent path candidate (b70)
- `0x141582430`: xform
- `0x141761dd0`: FUN_141761dd0, cluster function held in the dispatch table
- `0x141717fc0`: record1
- `0x14644a070`: mainThreadTid (FSM hook)
- **Addresses in the source:** `0x140000000`, `0x14137a4db`, `0x141416740`, `0x14145b890`, `0x141570190`, `0x141582430`, `0x141717fc0`, `0x141761dd0`, `0x141763b70`, `0x14644a070`, `0x146928d80`, `0x146929df0`

## frida-dispatch-probe.py

- **Question:** Whether the replica-bundle handler chain fires during InGame, covering the handler, typed-stream dispatch loop, preamble reader, and unmarshal body.
- **Method:** Uses Frida Interceptor.attach on FUN_146a6b8e0 (handler), FUN_146a6eac0 (typed-stream dispatch loop), FUN_1461ac120 (preamble reader), and 0x1461ac8d0 (unmarshalBody), counting calls and sending the first three handler calls with args[1]/args[2] and the first three dispatch calls with args[2], plus counts every 2 seconds.
- **Result:** If the handler never fires during InGame, the dispatch never reaches it (handler unbound / type filtered).
- `0x146a6b8e0`: FUN_146a6b8e0 = handler that registers replicas + unmarshals the world bundle (the r37 payload shape)
- `0x146a6eac0`: FUN_146a6eac0 = typed-stream dispatch loop
- `0x1461ac120`: FUN_1461ac120 = preamble reader
- `0x1461ac8d0`: unmarshalBody
- **Addresses in the source:** `0x140000000`, `0x1461ac120`, `0x1461ac8d0`, `0x146a6b8e0`, `0x146a6eac0`

## frida-duration-exit.py

- **Question:** It tried to find out which of the two known entry points, the queued delegate chain or the per-state activity watchdog FUN_146445e10, runs at the long-session deadline and causes the graceful SM_DISCONNECT.
- **Method:** It attaches Interceptor.attach hooks to the four anchors with onEnter callbacks that send arguments and an accurate Thread.backtrace with the client's own QPC clock, and it hooks the watchdog on ENTER but reports only on LEAVE when it returns non-zero so a per-frame call site does not flood the channel; every message is flushed to a JSONL session file.
- **Result:** Docstring states sessions end by the client's own graceful SM_DISCONNECT after a while, measured once at 1 h 06 min 33 s after spawn (2026-10-14) and reproduced today; the 20-minute variant was traced to a queued delegate (FUN_141004100 <- FUN_14107fb40 <- per-frame scheduler). Warning: the probe hooks a hot function, so it ends the process deliberately rather than detaching, which is the measured execute-after-unload crash signature.
- `0x146420610`: ActorContainerDisconnect anchor
- `0x146444B10`: exit-to-main-menu anchor
- `0x141004100`: queued-teardown-delegate anchor
- `0x146460240`: disconnect-notice-sender anchor
- `0x146445E10`: ingame-watchdog (WATCHDOG)
- `0x141413890`: QPC clock nowFn used as a NativeFunction
- **Addresses in the source:** `0x140000000`, `0x141004100`, `0x14107fb40`, `0x141413890`, `0x146420610`, `0x14643e4a0`, `0x146444b10`, `0x146445e10`, `0x146460240`

## frida-entity-table.py

- **Question:** It tried to find out whether the manager's entity hash table at this+0x110 is empty or populated, which would show whether the world snapshot created replicas or only the missing 'this is me' binding is the problem.
- **Method:** It installs an Interceptor.attach hook on the GATE function to capture args[0] as the manager, then every 3 seconds reads manager+8 as the entity id, manager+0x10 as the ready pointer, manager+0x110 as the table pointer, the table's bucket count, the first eight 16-byte cells, and the sum of their per-row counts.
- **Result:** Not stated in the script.
- `0x146800d10`: GATE function hooked to capture the manager args[0]
- **Addresses in the source:** `0x140000000`, `0x146800d10`, `0x146801040`

## frida-entity-walk.py

- **Question:** It tried to find out which entities the client genuinely resolves components on and whether any of them holds one of the 12 declared actor ids or a world position.
- **Method:** It attaches Interceptor.attach to the component lookup FUN_1413fb700, treats args[0] as an entity, counts components from the entity+0x10/+0x18 vector with a component-count floor, and every 5 seconds calls the client's own lookup for the Transform and render-side Transform GUIDs, reads the measured +0x14c/+0x15c/+0x16c floats, scans the entity's first 0x200 bytes for actor-id hex and the transform buffer in both endiannesses; each report is persisted to disk immediately because an unloaded Frida agent was measured to crash the client.
- **Result:** Docstring/comments state: the 2026-10-20 census showed only 4 of the 12 actor ids the capture declares are present in client memory, and no id sits next to a world position; a first attempt at walking the entity table guessed the bucket/chain layout and walked into code memory (measured: comps=112 at a .text address), so that layout is NOT documented and guessing produced garbage rather than a result. FUN_1413fb700's args[0] IS an entity; the component list at entity+0x10/+0x18 is a vector of pointers (count = (end-begin)/8, must be a multiple of 8), measured in player_entity_component_list_measured_20261012, where the live local player came back with 126 components. With no floor, 457k lookups in 12 s filled the map with 400 objects of 1-7 components. MEASURED 2026-10-20: writing the simulation Transform does NOT move the rendered body, and the player's own component list includes this render-side component. MEASURED 2026-10-20: the world position sits at +0xE48 in a remote entity's Transform, so a 0x400-byte window reports 'no position' for every entity - a window bug, not a negative. THE MEASURED LAYOUT (2026-10-20): the world position is x at +0x14c, y at +0x15c, z at +0x16c - stride 0x10, NOT the 12-byte contiguous triple every earlier scan searched for; confirmed by calling the client's own accessor FUN_140fddfa0, whose holder IS a Transform component (type 484AE67D-...). A native struct holds floats little-endian while the wire is big-endian, and the first version of the census missed every pair by only looking at the wire order. Warning: frida-agent.dll_unloaded execute-after-unload is a measured crash source here (offset 0x9c7e0), reproduced repeatedly on 2026-10-20; the probe has no unload at the end and persists on every report.
- `0x1413FB700`: component lookup by AZ type id; args[0] IS an entity (LOOKUP)
- **Addresses in the source:** `0x140000000`, `0x140fddfa0`, `0x1413fb700`

## frida-exit-patch.py

- **Question:** It tried to find out whether neutralizing the client's 20-minute self-exit call keeps the session in the world past 20 minutes or instead causes a crash-stop.
- **Method:** It NOPs the 5-byte call at 0x141004230 by using Memory.protect to make the page rwx, writing five 0x90 bytes, then restoring r-x because a raw write to .text was measured to fault, and attaches Interceptor.attach hooks to the queued delegate 0x141004100, the watchdog 0x146445E10, and the per-frame reader 0x14486C740; an RPC status call reads obj+0xaa8 time since last response against the QPC clock at 0x141413890 while Python polls every --poll seconds, and --no-patch runs the control without the patch.
- **Result:** Docstring states frida-20min-exit caught the clean self-exit with a full backtrace: CGame::ActorContainerDisconnect FUN_146420610 <- FUN_141004100 (a queued AZStd::delegate; action 1 or 2) <- FUN_14107fb40 (deferred-action queue drain) <- FUN_14147e7c0 (per-frame scheduler, QueryPerformanceCounter) <- FUN_1471586e0 <- FUN_146dbd0df <- FUN_14646c720 <- FUN_14646d3ac <- FUN_1410443a0. The delegate's whole disconnect body is one 5-byte call at 0x141004230 (`e8 db c3 41 05` -> 0x146420610); the trigger is not visible statically and the event is exactly 20:00 after `player spawn succeeds` across five runs. Warnings/notes: a raw write to .text faults (measured: access violation); write scope is five bytes of the private client's in-memory .text, the file on disk is untouched, `python scripts/patch-dtls-disk.py restore` still restores everything, Steam is never involved, and EAC is not present in this client. A crash would mean the teardown is load bearing and the trigger has to be removed upstream instead.
- `0x141004230`: call CGame::ActorContainerDisconnect (CALL_VA), patched to five NOPs
- `0x141004100`: the queued delegate that makes the exit decision (DELEGATE_VA)
- `0x146445E10`: InGame activity watchdog (WATCHDOG_VA)
- `0x14486C740`: per-frame reader of conn+0xAA8 (PERFRAME_VA)
- `0x141413890`: QPC clock function (NOW_VA)
- `0x146420610`: call target CGame::ActorContainerDisconnect referenced in the docstring
- **Addresses in the source:** `0x140000000`, `0x141004100`, `0x141004230`, `0x1410443a0`, `0x14107fb40`, `0x141413890`, `0x14147e7c0`, `0x14486c740`, `0x146420610`, `0x146445e10`, `0x14646c720`, `0x14646d3ac`, `0x146dbd0df`, `0x1471586e0`

## frida-exit-trace.py

- **Question:** Tried to capture who decides to leave the world by printing a backtrace for each known landmark and reporting every distinct object seen at FUN_14486c740 with its +0xAA8 value and age.
- **Method:** Frida Interceptor.attach hooks the module RVAs for EXIT_MAIN_MENU, WATCHDOG, PERFRAME, and HUD; it reads obj+0xAA8 as a u64, records every distinct object seen at PERFRAME/HUD with reads/first/last/min/max, and emits Thread.backtrace(ctx, Backtracer.FUZZY) frames filtered to NewWorld.exe. Optional reset writes nowFn() (a NativeFunction at NOW) to +0xAA8 on every tracked object; stats is exported over RPC.
- **Result:** Docstring: live private sessions end by themselves at almost exactly 20 minutes after the player spawns, cleanly: `CGame::ActorContainerDisconnect` -> `CGame exiting to main menu` -> `Cleanup()`, with `transportError` 0 and `OnLocalNetworkConnectionWarning` 0. Three consecutive measurements: 20:00, 20:01, 20:02. Static work: `FUN_146444b10` logs `CGame exiting to main menu`; its exit is selected by the cvar `UIFeatures.g_exitToMainMenu` (string at 0x147fc8c70), and the sibling log text is `CGame exiting to desktop, instead of main menu` (0x147fc8ed8). `FUN_146444b10` has no direct callers (callers.py: 0). Comment warning: an earlier version captured only the first object; if more than one connection component exists, that alone would explain why resetting the field did not help. Comment warning: an earlier run poked only object #1 and the 20-minute exit still happened, so the test must cover all of them. Backtrace comment: ACCURATE fails here (returns nothing); FUZZY walks the frame chain and is reliable enough to name the caller.
- `0x146444B10`: EXIT_MAIN_MENU — logs `CGame exiting to main menu` / the exit-to-main-menu routine itself (docstring `FUN_146444b10`)
- `0x146445E10`: WATCHDOG — `InGame activity watchdog` (docstring `FUN_146445e10` and `FUN_146444e10`-family)
- `0x14486C740`: PERFRAME — per-frame reader of `obj+0xAA8` (`last response`)
- `0x14487B300`: HUD — HUD render/text from the same `+0xAA8` field
- `0x141413890`: NOW — native function called for the optional reset value written to `+0xAA8`
- **Addresses in the source:** `0x140000000`, `0x141413890`, `0x14486c740`, `0x14487b300`, `0x146444b10`, `0x146444e10`, `0x146445e10`, `0x147fc8c70`, `0x147fc8ed8`

## frida-facet-slots.py

- **Question:** Tried to find out whether the live local-player entity's components have client facets bound at component + 0x80, and whether the fault is general or specific to the position family.
- **Method:** Frida Interceptor.attach on LOOKUP (component lookup by AZ type id; args[0] is an entity) counts entities with at least MIN_COMPONENTS; an RPC dump walks the entity component list pointers at +0x10/+0x18, reads each component's vtable slot 0 for its type GUID, reads component + 0x80 and classifies it as null/unreadable/object/suspicious without executing the candidate, and resolves the candidate facet's own GUID through the same vtable slot-0 type-id getter. Read-only; teardown detaches all interceptors.
- **Result:** Docstring: the facet slot is `<component> + 0x80`; the facet back pointer is `<facet> + 0x08`; that body is `FUN_145c209f0` (PositionInTheWorldComponentClientFacet) and the other 368 `*ComponentClientFacet` factories. The existing component probe's vtable slot-0 type-id getter is already proven. Code-comment warning: this probe hooks the HOT component lookup, which is what makes a bare detach crash the client (see `_paths.safe_shutdown`); default kill shutdown avoids the frida-agent unload race, while detach attempts an orderly teardown. Read-only: it never writes to the target and never calls a function pointer the existing probe does not already call.
- `0x1413FB700`: LOOKUP — component lookup by AZ type id; args[0] IS an entity
- **Addresses in the source:** `0x140000000`, `0x1413fb700`, `0x145c209f0`

## frida-facet-target-id.py

- **Question:** Tried to find the local RMI target id of a named client facet in this session by walking the client's own RMI target registry and resolving target type GUIDs.
- **Method:** Attaches to DISPATCH (RMI dispatch; args[1] is the registry) to learn the registry pointer, then over RPC walks the measured target registry layout (`registry + 0x148` map; capacity at `+0x40`, sentinel at `+0x50`, entries at `+0x68` with 0x10-byte entries and key u64 at +0; object vector at `registry + 0x1b0`, object pointer at `+i*0x10 + 8`), resolves each distinct target vtable's type GUID through vtable slot 0 (one vtable call per distinct vtable), and prints local ids per AZ type name, with optional exact-name publish to a file. Read-only.
- **Result:** Docstring: the red HUD cable is the ALC's `javelin.alc-server-timeout-for-input`, i.e. the client is waiting for the server to answer its input stream (wire `0x635`, `ActionListComponentServerFacet_ReceiveInputFromClient`, ~20/s). The capture shows the real server answering that burst immediately with `0x1096` / `0x1097` (`TimeComponentClientFacet_SyncTimeChange` / `SyncDayPhase`), carrying a 16-byte target: seq 117 `00 01 96 42  93a3e477cb5fd51e bf85314bbc4a951a  <payload>`; seq 118 `00 01 97 42  93a3e477cb5fd51e bf85314bbc4a951a  00000002`. Our server replays those bodies verbatim, and the client rejects them with `RMIDispatch: The facet target ID couldn't be found {targetLocalId: 10638597947943539998}` — i.e. `0x93a3e477cb5fd51e`, the first half of that blob. Cross-check: `TimeComponentClientFacet` IS bound in our session — measured at `component + 0x80` on component 65 — so the facet exists; only its local id differs. Registry layout measured: `registry + 0x148` is the map; `map + 0x40` = capacity, `map + 0x50` = sentinel, `map + 0x68` = entries (0x10 bytes each, key u64 at +0); `registry + 0x1b0` = object vector, object pointer at `+i*0x10 + 8`. Warning: exact name match only; substring match is not safe here because asking for `TimeComponentClientFacet` also matches `PlayerTimeComponentClientFacet`, and the first hit won — which published the wrong facet's id once.
- `0x1416BCBA0`: DISPATCH — RMI dispatch; args[1] is the registry
- **Addresses in the source:** `0x140000000`, `0x1416bcba0`

## frida-flag-watch.py

- **Question:** Tried to read `[mgr+0x3ac]` at decision time and catch the writer of that byte.
- **Method:** Frida Interceptor.attach hooks PRED at 0x141038250 (the predicate one-byte getter installed in vtable slot 0x88 of the level streaming manager); on each call it reads the byte from the receiver in `rcx` at `+0x3ac`, and on the first call arms `MemoryAccessMonitor` on that one-byte field to report any write with writer backtrace (`Thread.backtrace` with `Backtracer.ACCURATE`). It does not guess the manager address and writes nothing to the process.
- **Result:** Docstring: the predicate is a one-byte getter in vtable slot 0x88 of the level streaming manager, RVA 0x1038250: `141038250  movzx eax, byte ptr [rcx + 0x3ac]` / `141038257  ret`. `LoadContextAndLevel` calls it twice; when the SECOND call returns non-zero it takes the failure branch (`ctx+0x1a2 = 1` -> `Cleanup()`), and every later state bundle is dropped with `clientContext == nullptr` — no local player actor, black screen. Nothing is written to the process. Private runtime only (no EAC).
- `0x141038250`: PRED — the predicate one-byte getter, vtable slot 0x88 of the level streaming manager; docstring RVA 0x1038250; `movzx eax, byte ptr [rcx + 0x3ac]`
- **Addresses in the source:** `0x140000000`, `0x141038250`

## frida-fragment-bytes.py

- **Question:** How many bytes the client actually consumes for each state-bundle fragment, to check whether the script's parsed fragment layout matches the client's reads?
- **Method:** Hooks FUN_146af2340 with Interceptor.attach, reads args[0] as the decode context pointer, saves the cursor at [ctx + 0x10] before the call, and measures the cursor delta after it; it also reports whether the return value is non-zero. It sends fragment events and a 5-second alive heartbeat.
- **Result:** Not stated in the script.
- `0x146af2340`: FUN_146af2340, the per-fragment reader in the VERIFIED bundle path; hooked to measure the cursor delta
- `0x14643e7b0`: FUN_14643e7b0, first function named in the VERIFIED bundle path
- `0x146455e90`: FUN_146455e90, named in the VERIFIED bundle path
- `0x14175ccc0`: FUN_14175ccc0, named in the VERIFIED bundle path
- `0x146af20d0`: FUN_146af20d0, named in the VERIFIED bundle path
- `0x14087b5c0`: FUN_14087b5c0, the field that advances the cursor at [ctx + 0x10]
- `0x140000000`: image base constant subtracted in off() to convert VA to a module offset
- **Addresses in the source:** `0x140000000`, `0x14087b5c0`, `0x14175ccc0`, `0x14643e7b0`, `0x146455e90`, `0x146af20d0`, `0x146af2340`

## frida-fragment-grammar.py

- **Question:** What sequence of prefix-varint reads the client performs inside each fragment, to derive the per-fragment header grammar from the client's own reads?
- **Method:** Hooks 0x14087b5c0 (shared prefix-varint reader), 0x146af20d0 (record reader) and 0x146af2340 (fragment reader) with Interceptor.attach; it records each varint value and size by cursor delta and its offset from the fragment/record start. Because fragment onLeave runs before record onLeave, it buffers fragment data and emits it at record leave, reading the record id from the record reader's second argument (out_u16).
- **Result:** MEASURED 2026-10-18: a previous version that read the record's out_u16 in the record reader's onLeave and attached it to fragment events could not work; all 300 captured fragment events carried recordId null; the record id is read at RECORD LEAVE and fragments are buffered and emitted there. The spawn record and the local-player metadata record are BOTH record_id 1 (46393 vs 7154 bytes of payload); the spawn record has 48 fragments and the local-player metadata record has 9. WARNING: PROBE_BUILD_SHA256 is empty on purpose; the three VAs were derived on 1.400 and are not valid on 1.460, and the byte at 0x14087b5c0 in the current build is the start of movhps/movaps/mulps float arithmetic, not the varint branch ladder these hooks assume; no hash of the 1.400 runtime copy was ever recorded, require_build() refuses to attach without one, and a hook on a stale address succeeds silently and measures unrelated code. A bare session.detach() was measured to kill this client minutes later with an execute-after-unload fault, and that has been mistaken for a client bug twice.
- `0x14087b5c0`: FUN_14087b5c0(out_ok, out_ok2, out_value_u32, reader), the shared prefix-varint reader; the warning says the current-build byte at this address is the start of movhps/movaps/mulps float arithmetic, not the varint branch ladder
- `0x146af20d0`: FUN_146af20d0(reader_ptr_ptr, out_u16, out_vector), the record reader that defines the record start offset
- `0x146af2340`: FUN_146af2340(reader_ptr_ptr, out_vector), the fragment reader that delimits one fragment
- `0x140000000`: image base constant subtracted in off() to convert VA to a module offset
- **Addresses in the source:** `0x140000000`, `0x14087b5c0`, `0x146af20d0`, `0x146af2340`

## frida-fragment-type.py

- **Question:** What 16-byte AZ type id the client resolves for each state-bundle fragment, given all captured bundles have key=1 and type_index=1?
- **Method:** Hooks FUN_1461acfe0 with Interceptor.attach, saves its second argument (out_typeid) on enter, and on leave reads 16 bytes from it and sends them as a hex string. It caps reporting at 60 typeid events and sends a 5-second alive heartbeat.
- **Result:** The docstring states the capture's 79 state bundles all carry key=1 and what the current parse calls type_index=1, which is suspiciously constant.
- `0x1461acfe0`: FUN_1461acfe0(out_bool, out_typeid, reader), resolves a fragment type index and writes the 16-byte type id into its second argument; hooked
- `0x140000000`: image base constant subtracted in off() to convert VA to a module offset
- **Addresses in the source:** `0x140000000`, `0x1461acfe0`

## frida-fragment-vtable.py

- **Question:** Which vtable the per-fragment object carries and what functions are at the dispatcher's +0x60 and +0x90 slots, per record and fragment key?
- **Method:** Hooks FUN_141717fc0 on enter with Interceptor.attach, reads record_id from args[1] and the fragment vector from args[2], then walks the vector using begin at +0x00, current end at +0x08, capacity at +0x10 and element stride 0x18. For each element it reads the u32 key, the object pointer at +8, the object's vtable pointer, and the pointers at vtable+0x60 and vtable+0x90, then sends one record event with the fragment list.
- **Result:** The docstring states four payload shapes were accepted with zero client errors and changed nothing; the gate is per-fragment and the server does not control it. It also states pattern-matching .rdata for the +0x60 slot value landed on a serializer (fragment_object_vtable_identification_FAILED_20261018), and that a bare detach() after hooking a hot function was measured to kill this client minutes later (frida-agent.dll execute-after-unload); a spawn record (48 fragments) and the local-player metadata record (9 fragments) are both record_id 1 and only the count separates them.
- `0x141717fc0`: FUN_141717fc0(state, record_id, fragment_vector, seq, flag, ok, instance_id), the record dispatcher; hooked on enter
- `0x14178db00`: FUN_14178db00, applies the whole record in one call in the CREATION path
- `0x146af2340`: FUN_146af2340, decompiled writer used for the vector member layout
- `0x140000000`: image base constant subtracted in off() to convert VA to a module offset
- **Addresses in the source:** `0x140000000`, `0x141717fc0`, `0x14178db00`, `0x146af2340`

## frida-freeze-camera.py

- **Question:** How to keep the first world-space camera matrix so later calls do not overwrite the load view?
- **Method:** Hooks FUN_145f62e80 with Interceptor.attach; on enter it saves this (args[0]), and on leave it reads 16 floats at this+0x90. Once worldy() sees at least two values with abs >800 and abs <200000, it saves that matrix and writes the saved 16 floats back at this+0x90 on later calls.
- **Result:** Not stated in the script.
- `0x145f62e80`: FUN_145f62e80, writes the 4x4 camera matrix at this+0x90; hooked to save and restore it
- `0x140000000`: image base constant used to convert VA to a module offset
- **Addresses in the source:** `0x140000000`, `0x145f62e80`

## frida-fsm-probe.py

- **Question:** It tried to log the GameConnection FSM's live state changes and, in the WaitingForPlayerSpawn state (0xd), the three conditions that gate the InGame transition.
- **Method:** Uses Interceptor.attach on the FSM function, reads the 32-bit state at this+0x1530 on entry and exit, and sends only state changes to keep the log readable; when the state is 0xd, it calls the spawn getter at 0x145a923c0 with this+0x130, calls the singleton getter at 0x141026080, and then calls the singleton's vtable+0x30 slot to get an actor.
- **Result:** Not stated in the script.
- `0x14644A070`: GameConnection FSM function (FSM, FUN_14644a070)
- `0x145A923C0`: player-spawn getter called with param_1 + 0x130 (GETTER_SPAWN_VA, func_0x145a923c0)
- `0x141026080`: singleton A getter (SINGLETON_VA, FUN_141026080)
- **Addresses in the source:** `0x140000000`, `0x141026080`, `0x145a923c0`, `0x14644a070`

## frida-game-time.py

- **Question:** It tried to read the client's own in-game time by running the client's own console command, to determine whether re-sending the captured time messages freezes the in-game clock.
- **Method:** Hooks the shared printer FUN_141022A90 to capture the seven %s string arguments in format order, then via RPC calls the lc_getTime console-command handler directly and optionally lc_requestTime; it repeats this per poll and compares the first and last values. The handlers are derived by the console-command registration shape read from the nw_getPlayerPosition site, where the handler is the lea r8 two instructions above the registration.
- **Result:** The docstring states that today the two time bodies are the captured ones, re-sent verbatim, so the client receives the same time values for the whole session, and that whether this freezes the in-game clock is the question. It records the calibration nw_getPlayerPosition -> handler 0x141015b30, already recorded by hand, and by the same rule: lc_getTime handler 0x141015E80 with description "Print current game time." and lc_requestTime handler 0x141018E10 with description "force sync time with the server." It says lc_getTime prints through printer FUN_141022A90 and that the format string at 0x147fd2b20 has seven string-pointer arguments; lc_getTime only prints, while --request additionally runs lc_requestTime.
- `0x141015E80`: lc_getTime console-command handler (GET_TIME)
- `0x141018E10`: lc_requestTime console-command handler (REQUEST_TIME)
- `0x141022A90`: PRINTER, FUN_141022A90(fmt, s1..s7), the same printer nw_getPlayerPosition uses
- `0x147FD2B20`: FMT_TIME format string: "Current Container Time: %s:%s:%s; t = %s;  CryTime:  %s:%s; DayPhase: %s"
- `0x1410352A1`: documented nw_getPlayerPosition registration site
- `0x141015b30`: nw_getPlayerPosition handler recorded in the docstring as the calibration
- **Addresses in the source:** `0x140000000`, `0x141015b30`, `0x141015e80`, `0x141018e10`, `0x141022a90`, `0x1410352a1`, `0x147fd2b20`

## frida-gate-qi.py

- **Question:** It tried to read the two interfaces the slice-job QueryInterface accepts and directly test that QueryInterface, to explain why the Transform gate's query returns null.
- **Method:** Hooks the Transform gate FUN_141763B70 to capture one slice-job pointer, calls the two GUID getters FUN_1407770F0 and FUN_14144A220 and reads 16 bytes each, then calls the job's vtable+0x20 QueryInterface three times: with the gate's requested GUID and with each getter's GUID. It does this live because the GUID getters are TLS-guarded magic statics whose bytes are uninitialised until the init path runs, so a static read produced nonsense.
- **Result:** Docstring says a live count showed the gate running 30 times, all 30 jobs sharing ONE vtable (RVA 0x7feaca8), with register=0; disassembly of that vtable's +0x20 slot (RVA 0x1445390) shows a real QueryInterface, not a stub: call 0x1407770f0 then if guid == [rax] return this, call 0x14144a220 then if guid == [rax] return this, return 0. The null means {83482F97-84DA-4FD4-BF9E-7FE34C8E091F} matches neither of the two. It also states both GUID getters are TLS-guarded magic statics whose values are not readable statically, and that the type id the gate asks for appears in the descriptor bytes at UNK_147f02048.
- `0x141763B70`: Transform gate (GATE, FUN_141763b70)
- `0x141582430`: FUN_141582430, the only function that registers GameTransformComponent
- `0x1445390` (not literal): vtable +0x20 slot (QueryInterface) disassembled
- `0x1407770F0`: GUID getter 1 / interface #1 (GUID_GETTER_1, call 0x1407770f0)
- `0x14144A220`: GUID getter 2 / interface #2 (GUID_GETTER_2, call 0x14144a220)
- `0x147F02048` (not literal): UNK_147f02048, descriptor bytes containing the type id the gate asks for
- **Addresses in the source:** `0x140000000`, `0x1407770f0`, `0x14144a220`, `0x141582430`, `0x141763b70`

## frida-gate-vtables.py

- **Question:** It tried to dump the vtable of the slice-job objects the Transform gate dispatches through, to see whether all 30 jobs share one vtable.
- **Method:** Hooks the gate FUN_141763B70 with Interceptor.attach, records each distinct job pointer, and reads the job's vtable plus the first 8 pointer-sized slots; it also hooks FUN_141582430 to count register calls and sends stats every 5 seconds. It measures the job's vtable directly, which the docstring says needs no alignment guess.
- **Result:** Docstring reports a live count from probe frida-transform-gate showing the gate running 30 times with 30 distinct job pointers and FUN_141582430 called 0 times, so the query at +0x20 returns null for all 30. It calls the earlier static read of the descriptor following the {83482F97-...} GUID a category error, because that descriptor supplies the type id the gate passes in while the function the gate calls lives in the job's vtable.
- `0x141763B70`: Transform gate (GATE, FUN_141763b70)
- `0x141582430`: REGISTER, FUN_141582430 (the only GameTransformComponent inserter)
- `0x1407fbe80`: FUN_1407fbe80(), called by the gate to supply the {83482F97-...} type id
- **Addresses in the source:** `0x140000000`, `0x1407fbe80`, `0x141582430`, `0x141763b70`

## frida-gate2.py

- **Question:** It tried to inject a valid actor id and instrument the second gate that crashed, dumping gate 2's this and an object memory window so the missing field could be identified instead of guessed.
- **Method:** Hooks GATE1 (the spawn gate) to capture the manager pointer, then every 2 seconds walks a list at manager+0x110 with count at +0x108 to find a node whose actor pointer lies inside the NewWorld.exe module, and writes that node's id into manager+8/+12 while setting the byte at manager+0x10 to 1. It also hooks GATE2 and dumps 0x80 bytes at this and the pointer at this+0x60 for the first 3 hits.
- **Result:** The docstring states a sequence found on 2026-09-24: injecting a node id whose actor is well formed gets the spawn gate (0x146800d10) past its check; the client then faults at NewWorld+0x16af4b8, shown as sub rsp,0x28 / add rcx,0x60 / cmp qword [rcx],0 / je / mov rax,[rcx+8] cmp byte [rax],0 / call 0x14165b620, i.e. a second "is it ready" gate on this+0x60 where this is a DIFFERENT object (not the manager at 0x1d1c03xxxx). It concludes gate 1 now passes and the flow reaches gate 2, whose owner object was never constructed.
- `0x146800d10`: GATE1, the spawn gate
- `0x1416af4b0`: GATE2, the second gate that crashed and is hooked
- `0x14165b620`: call 0x14165b620 in the gate-2 crash disassembly
- **Addresses in the source:** `0x140000000`, `0x14165b620`, `0x1416af4b0`, `0x146800d10`

## frida-guard-value.py

- **Question:** Why does the actor-build guard fail?
- **Method:** Uses Frida Interceptor.attach on the guard call site at 0x1417182CE; on each call it reads [obj+0x18] (u32) from rcx and the id from rdx, tallies the (field18, id) pairs, sends the first six calls, and sends the distribution every 10 seconds. It writes nothing.
- **Result:** Measured 2026-09-27: the call site is reached 25 times (interestId == 1 passed 25 times) and the actor build is entered 0 times, so [obj+0x18] is below 3 for the local-player record. Also says: Writes nothing.
- `0x1417182CE`: guard call site hooked by the probe; docstring calls it the fourth guard before the local-player actor build
- `0x146165ff0`: the guard callee (one-liner: cmp dword ptr [rcx + 0x18], edx; setae al; ret)
- `1417182d5` (not literal): the je instruction after the guard call (al == 0 -> skip the actor build)
- `0x14171836d`: the je target that skips the actor build
- `146165ff3` (not literal): setae al instruction in the guard callee
- `146165ff6` (not literal): ret instruction in the guard callee
- **Addresses in the source:** `0x140000000`, `0x1417182ce`, `0x14171836d`, `0x146165ff0`

## frida-hook-selftest.py

- **Question:** Does attaching each of the three hooks one at a time leave the live client responsive, and which hook (if any) freezes it?
- **Method:** Uses Frida interceptor hooks that are bare onEnter counters at the three addresses, attached one at a time through an RPC step; after a settle period it reads RPC stats and checks the client window with ctypes EnumWindows/GetWindowLongW as a responsiveness proxy. It detaches at the end.
- **Result:** Warning in docstring: a combined version of frida-player-components.py froze the client between the splash gate and character select ("New World (Not Responding)"), while the same run with no probe reached the world. Also: read-only, every hook is a bare counter, no memory reads, no calls into the client.
- `0x1413FB700`: lookup hook
- `0x1413789C0`: add hook
- `0x141416740`: byname hook
- **Addresses in the source:** `0x140000000`, `0x1413789c0`, `0x1413fb700`, `0x141416740`

## frida-hud-response.py

- **Question:** Is the client's HUD "last response" timestamp at obj+0xAA8 frozen, and can a single-object write of the current clock reset it?
- **Method:** Uses Interceptor.attach on the per-frame reader and HUD render functions to capture the first object; an RPC status reads obj+0xAA8, calls FUN_141413890 for the current clock, and reports the delta. Optional poke writes the current clock as a u64 into obj+0xAA8 and can re-poke every sample.
- **Result:** Docstring says static analysis found no direct store to that field anywhere in .text, and a live session sampled it as frozen. Warning: the probe does not capture the HUD image and does not reset all objects; a single-object poke did not clear the icon; correlate any future multi-object test with screenshots, and do not treat a memory poke as a wire-level ALC fix. The poke writes an 8-byte tick counter that the client itself writes, so it is reversible and low risk.
- `0x14486C740`: PERFRAME / FUN_14486c740 per-frame update that reads *(param_1 + 0xAA8); hooked to capture the first object
- `0x14487B300`: HUD / FUN_14487b300 HUD render that reads the same field for the HUD text; hooked to capture the first object
- `0x141413890`: NOW / FUN_141413890 client's monotonic tick source
- **Addresses in the source:** `0x140000000`, `0x141413890`, `0x14486c740`, `0x14487b300`

## frida-hud-thresholds.py

- **Question:** What are the live HUD connection thresholds (red and amber globals) and the ALC stamp/state at conn+0xAA8 and conn+0xAA0?
- **Method:** Hooks FUN_14486c740 with Interceptor.attach only to capture the conn object, then an RPC read calls FUN_141413890 and reads globals 0x149F21054/0x149F20F9C plus conn+0xAA8, conn+0xAA0, and age; it polls and logs JSONL. Read-only.
- **Result:** Docstring: both globals are zero in the file; they are lazily filled from cvars on first read, so only a live process shows the real numbers. Candidate cvars are javelin.alc-server-timeout-for-input (2000), -for-ui (2000) and -for-ui-high (15000), registered by FUN_1410825e0. It does not diagnose the separate 20-minute return-to-menu timer.
- `0x149F21054`: RED threshold global (_DAT_149f21054)
- `0x149F20F9C`: AMBER threshold global (_DAT_149f20f9c)
- `0x14486C740`: PERFRAME / FUN_14486c740 per-frame function hooked to capture the conn object
- `0x141413890`: NOW / FUN_141413890 client's monotonic tick source
- `FUN_1410825e0` (not literal): function that registers the candidate cvars (docstring)
- **Addresses in the source:** `0x140000000`, `0x1410825e0`, `0x141413890`, `0x14486c740`, `0x149f20f9c`, `0x149f21054`

## frida-inject-player.py

- **Question:** Can the local-player entity id be found in the manager table and injected into [mgr+8] to open the gate?
- **Method:** Hooks the GATE function at 0x146800d10 to capture mgr from rcx, walks the manager table (mgr+0x110 buckets, mgr+0x108 count) to pick a small id whose node is near mgr, then writes the id to [mgr+8] and makes [mgr+0x10] point at a non-zero byte (allocating one if null). It logs and keeps checking the slot every 2 seconds because the gate may clear it.
- **Result:** Established 2026-09-24: bucket mask 0x15 -> 16 buckets, 13 entries; id 13 -> node 0x1d1c0310038, allocated in the SAME heap block as the manager itself (0x1d1c03xxxx); the rest are 2.2e12-range values, which are actor pointers, not ids. Also says worst case the client rejects the id and we learn the real id differs.
- `0x146800d10`: GATE function hooked to capture the manager (mgr)
- `FUN_146801040` (not literal): the manager table walker the script says it mimics (docstring)
- **Addresses in the source:** `0x140000000`, `0x146800d10`, `0x146801040`

## frida-interest-id.py

- **Question:** What interestId does the replay carry?
- **Method:** It attaches Frida Interceptor hooks after the deserialize calls at 0x141718034 and 0x141718077, reads 16-bit values from [rbp+0x268] and [rbp+0x290], counts each value into distributions, and sends the distributions every 12000 ms.
- **Result:** Measured live 2026-09-27: that block is never reached (`id_is_1` = 0 hits) while the record handler runs 283 times, so the actor for the local player is never constructed and the world renders black with no camera.
- `0x14171800c` (not literal): lea rax, "interestId"; parsed into [rbp+0x268]
- `0x141718247` (not literal): cmp word ptr [rbp+0x268], 1
- `0x14171824f` (not literal): jne 0x141718398; interestId != 1 -> no actor
- `0x141718398`: jump target when interestId != 1 -> no actor
- `0x141718034`: after "interestId" -> [rbp+0x268]; hook point
- `0x141718077`: after "clientContextId" -> [rbp+0x290]; hook point
- **Addresses in the source:** `0x140000000`, `0x141717fc0`, `0x141718034`, `0x141718077`, `0x141718398`

## frida-lookup-diag.py

- **Question:** Does the component-lookup hook FUN_1413fb700 fire, and what counts does it see?
- **Method:** It attaches a Frida Interceptor hook to 0x1413fb700, computes a component count from the pointers at [entity+0x10] and [entity+0x18] as (end - begin) / 8, buckets the counts in a histogram, and exposes the stats through RPC while sampling for --seconds.
- **Result:** Not stated in the script.
- `0x1413fb700`: FUN_1413fb700(entity, typeId*), the component-lookup hook
- **Addresses in the source:** `0x140000000`, `0x1413fb700`

## frida-mgr-instances.py

- **Question:** How many local-player manager instances exist, and on which threads?
- **Method:** It hooks the singleton getter FUN_141026080, the creator FUN_1416ad7e0, and the FSM gate getter FUN_146800d10; it records every distinct returned pointer with its thread, every creator call, and the instance/thread and [self+8]/[self+0x10] values the gate reads, then sends a JSON snapshot every 5000 ms. It writes JSON lines to stdout and to the ignored .azoth/logs/ directory.
- **Result:** WHY (static finding 2026-09-30): the manager FUN_141026080 is a per-thread (TLS) singleton; three static scans over .text found no writer of [mgr+8]/[mgr+0x10] other than the constructor FUN_146713f00, which merely zeroes them; the earlier page-watch (which pinned ONE address) saw 0 writes.
- `0x141026080`: FUN_141026080, lazy per-thread singleton accessor -> returns the manager (or 0)
- `0x1416ad7e0`: FUN_1416ad7e0, per-thread creator, called when the storage holds 0
- `0x146800d10`: FUN_146800d10, vtable+0x30 FSM gate getter; reads [rcx+8], [rcx+0x10]
- `0x141676530`: FUN_141676530, in the singleton init expression FUN_141676530(FUN_147aad091(0x14a13c610, 0x14a829d20)), described as an FNV-1a name->storage registry lookup
- `0x147aad091`: FUN_147aad091, inner call in the singleton init expression FUN_141676530(FUN_147aad091(...))
- `0x146713f00`: FUN_146713f00, constructor that merely zeroes [mgr+8]/[mgr+0x10]
- **Addresses in the source:** `0x140000000`, `0x141026080`, `0x141676530`, `0x1416ad7e0`, `0x146713f00`, `0x146800d10`, `0x147aad091`, `0x14a13c610`, `0x14a829d20`

## frida-mgr-page-watch.py

- **Question:** Which code writes the manager's +8 field (the setter)?
- **Method:** It hooks the gate at 0x146800d10, takes its first argument as the manager, computes the 4 KB heap page containing mgr+8, and enables MemoryAccessMonitor on that page to report writes with their origin (first 40 writes).
- **Result:** MemoryAccessMonitor on the exact 8 bytes returned only the gate's own read and never fired a write, which is consistent with "nothing ever writes it" but also with "the writer lives in another process image / a JIT region we did not map".
- `0x146800d10`: GATE / the gate; first write from anywhere other than the gate is the setter
- **Addresses in the source:** `0x140000000`, `0x146800d10`

## frida-mgr-probe.py

- **Question:** Whether anything ever writes the manager's entity and ready fields during InGame.
- **Method:** It polls the singleton at 0x141026080 every 200 ms via NativeFunction, reads [mgr+8] as the entity pointer and [mgr+0x10] as the ready pointer, and sends entity-change/ready-change events when they change (including the ready flag's first byte).
- **Result:** Not stated in the script.
- `0x141026080`: singleton 0x141026080 from which the manager is polled
- **Addresses in the source:** `0x140000000`, `0x141026080`

## frida-mgr-storage-refs.py

- **Question:** Which of the 61 code sites that reference the manager singleton storage writes the manager's +8 (local player entity id) during world load?
- **Method:** It attaches Frida Interceptor hooks at all 61 hard-coded reference sites (converted from VA by base.add(va - 0x140000000)), counts each site's hits and first-seen time, and reports counts every 2000 ms; the reference list is reproduced with the byte scan 48/4c 8b/89/8d/3b [rip+disp32] == storage. The storage is 0x14a2fb9f0 (TLS slot 0x3684), and the lazy getter is FUN_141026080.
- **Result:** The spawn gate reads the manager's +8 (the local player's entity id) and it never gets written.
- `0x14100A7C7`: code site that references the manager singleton storage (REFS entry)
- `0x14100A803`: code site that references the manager singleton storage (REFS entry)
- `0x14100A816`: code site that references the manager singleton storage (REFS entry)
- `0x1410260A9`: code site that references the manager singleton storage (REFS entry)
- `0x14102610C`: code site that references the manager singleton storage (REFS entry)
- `0x14257B686`: code site that references the manager singleton storage (REFS entry)
- `0x14257B8D7`: code site that references the manager singleton storage (REFS entry)
- `0x1427DAF89`: code site that references the manager singleton storage (REFS entry)
- `0x1427DB0DC`: code site that references the manager singleton storage (REFS entry)
- `0x14288E8B9`: code site that references the manager singleton storage (REFS entry)
- `0x14288EB24`: code site that references the manager singleton storage (REFS entry)
- `0x1428B56E0`: code site that references the manager singleton storage (REFS entry)
- `0x1428B5764`: code site that references the manager singleton storage (REFS entry)
- `0x142904F9D`: code site that references the manager singleton storage (REFS entry)
- `0x142905370`: code site that references the manager singleton storage (REFS entry)
- `0x142C17389`: code site that references the manager singleton storage (REFS entry)
- `0x142C174B8`: code site that references the manager singleton storage (REFS entry)
- `0x1430F1535`: code site that references the manager singleton storage (REFS entry)
- `0x1430F231C`: code site that references the manager singleton storage (REFS entry)
- `0x1431192EC`: code site that references the manager singleton storage (REFS entry)
- `0x1431193E9`: code site that references the manager singleton storage (REFS entry)
- `0x143143730`: code site that references the manager singleton storage (REFS entry)
- `0x1431437C5`: code site that references the manager singleton storage (REFS entry)
- `0x143162380`: code site that references the manager singleton storage (REFS entry)
- `0x1431623F8`: code site that references the manager singleton storage (REFS entry)
- `0x1432F0855`: code site that references the manager singleton storage (REFS entry)
- `0x1432F0976`: code site that references the manager singleton storage (REFS entry)
- `0x143482CB9`: code site that references the manager singleton storage (REFS entry)
- `0x143482E0C`: code site that references the manager singleton storage (REFS entry)
- `0x143638CB8`: code site that references the manager singleton storage (REFS entry)
- `0x14363904C`: code site that references the manager singleton storage (REFS entry)
- `0x14387590C`: code site that references the manager singleton storage (REFS entry)
- `0x143875B36`: code site that references the manager singleton storage (REFS entry)
- `0x1438ABE84`: code site that references the manager singleton storage (REFS entry)
- `0x1438ABF62`: code site that references the manager singleton storage (REFS entry)
- `0x14391F576`: code site that references the manager singleton storage (REFS entry)
- `0x14391F67F`: code site that references the manager singleton storage (REFS entry)
- `0x1439D53A3`: code site that references the manager singleton storage (REFS entry)
- `0x1439D54A3`: code site that references the manager singleton storage (REFS entry)
- `0x143BB8E6E`: code site that references the manager singleton storage (REFS entry)
- `0x143BB8FB3`: code site that references the manager singleton storage (REFS entry)
- `0x143D87AFC`: code site that references the manager singleton storage (REFS entry)
- `0x143D87C4A`: code site that references the manager singleton storage (REFS entry)
- `0x143DDB1B8`: code site that references the manager singleton storage (REFS entry)
- `0x143DDB2EE`: code site that references the manager singleton storage (REFS entry)
- `0x143FED295`: code site that references the manager singleton storage (REFS entry)
- `0x143FED31B`: code site that references the manager singleton storage (REFS entry)
- `0x14419B039`: code site that references the manager singleton storage (REFS entry)
- `0x14419B183`: code site that references the manager singleton storage (REFS entry)
- `0x1443109FC`: code site that references the manager singleton storage (REFS entry)
- `0x144310B31`: code site that references the manager singleton storage (REFS entry)
- `0x14436A2C5`: code site that references the manager singleton storage (REFS entry)
- `0x14436A4C7`: code site that references the manager singleton storage (REFS entry)
- `0x144489817`: code site that references the manager singleton storage (REFS entry)
- `0x1444899EB`: code site that references the manager singleton storage (REFS entry)
- `0x1448AA11F`: code site that references the manager singleton storage (REFS entry)
- `0x1448AA34E`: code site that references the manager singleton storage (REFS entry)
- `0x144958F71`: code site that references the manager singleton storage (REFS entry)
- `0x144959006`: code site that references the manager singleton storage (REFS entry)
- `0x145D75B66`: code site that references the manager singleton storage (REFS entry)
- `0x145D75F15`: code site that references the manager singleton storage (REFS entry)
- `0x141026080`: lazy getter FUN_141026080
- **Addresses in the source:** `0x140000000`, `0x14100a7c7`, `0x14100a803`, `0x14100a816`, `0x141026080`, `0x1410260a9`, `0x14102610c`, `0x14257b686`, `0x14257b8d7`, `0x1427daf89`, `0x1427db0dc`, `0x14288e8b9`, `0x14288eb24`, `0x1428b56e0`, `0x1428b5764`, `0x142904f9d`, `0x142905370`, `0x142c17389`, `0x142c174b8`, `0x1430f1535`, `0x1430f231c`, `0x1431192ec`, `0x1431193e9`, `0x143143730`, `0x1431437c5`, `0x143162380`, `0x1431623f8`, `0x1432f0855`, `0x1432f0976`, `0x143482cb9`, `0x143482e0c`, `0x143638cb8`, `0x14363904c`, `0x14387590c`, `0x143875b36`, `0x1438abe84`, `0x1438abf62`, `0x14391f576`, `0x14391f67f`, `0x1439d53a3`, `0x1439d54a3`, `0x143bb8e6e`, `0x143bb8fb3`, `0x143d87afc`, `0x143d87c4a`, `0x143ddb1b8`, `0x143ddb2ee`, `0x143fed295`, `0x143fed31b`, `0x14419b039`, `0x14419b183`, `0x1443109fc`, `0x144310b31`, `0x14436a2c5`, `0x14436a4c7`, `0x144489817`, `0x1444899eb`, `0x1448aa11f`, `0x1448aa34e`, `0x144958f71`, `0x144959006`, `0x145d75b66`, `0x145d75f15`, `0x14a2fb9f0`

## frida-mgr-vtable.py

- **Question:** Which manager virtual method creates or binds the local player during world load?
- **Method:** It attaches an Interceptor hook to the spawn gate at 0x146800d10, captures args[0] as the manager object on the first call, reads its vtable, enumerates up to 32 slots (0x100 bytes), and attaches a hit counter to each distinct slot function pointer. It also reads [mgr+8] to report ENTITY-BOUND and dumps the first 0x60 bytes of the manager; counts are sent every 2000 ms.
- **Result:** The docstring says the spawn gate's [this+8] (local player entity) and [this+0x10] (ready holder) slots stay NULL while the world snapshot now arrives complete.
- `0x146800d10`: spawn gate (FUN_146800d10) that receives the manager object as this and reads [this+8] and [this+0x10]
- **Addresses in the source:** `0x140000000`, `0x146800d10`

## frida-mgr-watch.py

- **Question:** It tried to find out who writes the local-player pointer at [mgr+8], whether anything ever creates the local player entity, and from where.
- **Method:** The script tries to resolve the manager via the singleton at 0x141026080, then hooks the getter body at 0x146800d10 with Interceptor to capture args[0] as the inner object and arms MemoryAccessMonitor on the 8-byte slot [inner+8] to log accesses and source addresses. It also logs [inner+8] entity, [inner+0x10] ready pointer, and its first byte flag on every getter call.
- **Result:** The comments warn that the gate virtual (vtable+0x30) reads [mgr->inner+8], that inner is NOT stored in the wrapper, and that the getter body at 0x146800d10 is NOT patched when spawn-gate uses the call-site NOP.
- `0x141026080`: singleton used to resolve the manager
- `0x146800d10`: gate getter / getter body hooked to capture the inner object and arm the watchpoint
- `0x146167340`: getter thunk target defined as a NativeFunction in the timer (not used; the script later hooks 0x146800d10 instead)
- **Addresses in the source:** `0x140000000`, `0x141026080`, `0x146167340`, `0x146800d10`

## frida-movement-state.py

- **Question:** It tried to find out whether the local player's transform changes while W is held and stops when released, and whether re-addressing the position reply makes the RMI dispatch stop failing and lets the delivery reach a bound IPositionReceiver.
- **Method:** It hooks the component lookup at 0x1413FB700 with Interceptor to keep entities with at least the configured component count (docstring says >=100; default --min-components is 32) and resolves transform/physics/rigidbody components by calling the client's own lookup, then takes bounded 0x100-byte snapshots and diffs changed 4-byte words in Python. The docstring says it also hooks RMI dispatch at 0x1416BCBA0, the 4216 delivery at 0x143F97BF0, and the 4216 reader at 0x143F97D10, and dynamically attaches to the target's vtable +0x40 position setter via rpc.exports.
- **Result:** Measured/warning statements in the script: an earlier claim based on screenshot diffs was retracted; the client's channel-1 stream carries no measured position; the component gate was measured 2026-10-10 to be the 126-component local player; the lookup hook is extremely hot, measured 561 343 calls in ~3 min; calling each component's vtable slot 0 to read its type id was invalid because measured 2026-10-11 only ONE module range is executable (`.text`, 132 939 776 B) while every component vtable lives in `.rdata` (`r--`), so all 126 components were rejected; scanning component bytes measured the same day found none of the three GUIDs in the first 0x100 bytes of any of the 126 components; measured hits were 21 dead vs 1955 live in one load; measured 2026-10-11 the transform was found then immediately discarded, and the entity is looked up only rarely in world so it did not come back; an earlier version spent a whole session stuck in 'not located' and reported nothing else; the delivery path calls the dispatch at 0x143f97c02. The script also says it is read-only, writes nothing to the client, and should be attached BEFORE world entry.
- `0x1413FB700`: component lookup by AZ type id; args[0] IS an entity
- `0x1416BCBA0`: RMI dispatch: look the target local id up, log on miss
- `0x143F97BF0`: 4216 object vtable +0x58: dispatch, then IPositionReceiver
- `0x143F97D10`: 4216 unmarshal reader (decode control)
- `0x143f97c02`: delivery path caller of the dispatch (printed separately via by_caller key '143f97c02')
- **Addresses in the source:** `0x140000000`, `0x1413fb700`, `0x1416bcba0`, `0x143f97bf0`, `0x143f97c02`, `0x143f97d10`

## frida-movement-trace.py

- **Question:** Where does a held W stop on its way to moving the local player: at an input filter, at a movement interaction that was never started, or at a missing physics body?
- **Method:** It attaches Frida Interceptor hooks to seven image-base-relative code addresses, counts calls at each stage, logs the first 12 hits per stage with args a0/a1/a2, and sends a summary every 5000 ms to a JSONL capture. It is read-only and only attaches hooks and logs.
- **Result:** Established facts in the docstring: the keyboard reaches the input dispatcher, the camera rotates, the UI consumes keys, and W produces no movement and no outbound delta; the local player's entity has no physics/rigidbody component, the prefab does not ship one, and FUN_141763b70 never runs after process startup. The build is named 8654f01d.
- `0x1449D5EC0`: input event dispatcher (the W event is known to reach here)
- `0x147135060`: WM_INPUT window procedure (case 0xff path)
- `0x141763B70`: the transform/movable-body gate (creates GameTransformComponent)
- `0x141582430`: GameTransformComponent creator (only called by the gate)
- `0x146AF20D0`: state-bundle reader (server record path)
- `0x146AF2340`: per-fragment reader (server component path)
- `0x146B6F190`: typed-message dispatcher (InGame activity clock)
- **Addresses in the source:** `0x140000000`, `0x141582430`, `0x141763b70`, `0x1449d5ec0`, `0x146af20d0`, `0x146af2340`, `0x146b6f190`, `0x147135060`

## frida-node-actors.py

- **Question:** This probe tried to inspect every node's actor to pick a valid local-player id and tell the real player actor from the world-entity stubs before risking another crash.
- **Method:** It uses Interceptor.attach on the gate at 0x146800d10 to capture the manager pointer from args[0], then every 2500 ms walks the manager table the way FUN_146801040 does: cells at manager+0x110, count from manager+0x108 plus 1, nodes via cells+i*0x10+8 and their next pointers, reading entity id at node+0x10 and actor pointer at node+0x28. It tries to read the actor's first qwords (vtable pointer, another pointer, +0x38) and checks nearMgr, with no writes, deduplication by node address, filtering id != '0', and keeping the fullest real snapshot.
- **Result:** Injecting id 13 unblocked the gate for the first time but the client then crashed at NewWorld+0x104285d -- the spawn-gate getter, inside the actor deserialization. So id 13's actor is not a usable local player.
- `0x146800d10`: GATE; hooked with Interceptor.attach, where args[0] is taken as the manager pointer for the manager table walk.
- **Addresses in the source:** `0x140000000`, `0x146800d10`, `0x146801040`

## frida-patch-exit-once.py

- **Question:** This probe tried to apply the 20-minute-exit patch to a running private client once, or restore it with --restore, keeping the write separate from observation.
- **Method:** It attaches to NewWorld.exe, resolves the site from the live module base using 0x141004230 - 0x140000000, reads the 5 bytes, re-protects the page with Memory.protect(site, 0x1000, 'rwx'), writes five NOPs (0x90 each) or the saved original 0xE8, 0xDB, 0xC3, 0x41, 0x05 with --restore, then sets protection back to 'r-x' and reads the bytes back to report before and after.
- **Result:** Not stated in the script.
- `0x141004230`: VA of the call CGame::ActorContainerDisconnect (RVA 0x1004230) that is overwritten with five int3-free NOPs.
- **Addresses in the source:** `0x140000000`, `0x141004230`

## frida-patch-exit-verify.py

- **Question:** This probe tried to apply the 20-minute-exit patch to a running private client and verify it, with the question whether the session survives the 20-minute delegate still open.
- **Method:** It attaches to NewWorld.exe, resolves the site from the live module base, reads and prints base, site and containing memory-range protection before touching anything, then uses Memory.patchCode to write five NOPs or the original 0xE8, 0xDB, 0xC3, 0x41, 0x05 with --restore. It reads the five bytes back and reports ok true/false and any error, using Memory.patchCode instead of manual Memory.protect plus writeByteArray.
- **Result:** `frida-patch-exit-once` reported `access violation accessing <site>` on 2026-10-11 and the patch never landed, so the ''does the session survive the 20-minute delegate?'' question is still open.
- `0x141004230`: VA of the call CGame::ActorContainerDisconnect (bytes e8 db c3 41 05) that the patch NOPs.
- **Addresses in the source:** `0x140000000`, `0x141004230`

## frida-physics-timeline.py

- **Question:** This probe tried to settle the physics-component disagreement by testing whether the live local-player entity never has physics or gets physics later, using three snapshots of one entity plus every ADD.
- **Method:** It hooks the component lookup FUN_1413fb700 and the component ADD FUN_1413789c0 with Interceptor.attach; it tracks the entity with the most lookups and at least MIN_COMPONENTS, logs every add with the entity, component and AZ type GUID from vtable slot 0, and takes three snapshots (first, +30 s, +120 s) that dump all GUIDs and ask the client's own lookup for the candidate physics GUIDs in both GUID byte orders. The vtable check is done on the resolved function pointer in .text, not on the vtable, which lives in .rdata.
- **Result:** Docstring records disagreement: `local_player_components_step0_20261010` says `FUN_1413fb700` FOUND `CharacterPhysicsComponent` and `GameRigidBodyComponent` on the 126-component player entity, while `physics_components_absent_on_the_live_player_entity_20261012` measured the opposite on the same entity; the 2026-10-12 measurement was a single instant ~4 s after spawn and the client died ~3 s later. It warns that checking `inCode(vtable)` rejects every component and that this bug is why earlier runs reported 126/126 `badVtbl`; it also warns that attaching during the title phase has crashed the client, so attach at CHARACTER SELECT after the splash gate and before Play.
- `0x1413FB700`: component lookup by AZ type id; args[0] IS an entity (FUN_1413fb700).
- `0x1413789C0`: component ADD / append component to an entity; args[0] entity, args[1] component (FUN_1413789c0).
- **Addresses in the source:** `0x140000000`, `0x1413789c0`, `0x1413fb700`

## frida-player-components-full.py

- **Question:** This probe tried to get a full named component list of the live local-player entity and run targeted candidate probes against the client's own lookup.
- **Method:** It hooks FUN_1413fb700 with Interceptor.attach, tracks the entity with the most lookups and at least MIN_COMPONENTS, dumps every component's type GUID by calling vtable slot 0 after checking the resolved function pointer is in code (not the vtable, which is in .rdata), and calls the client's own lookup for a candidate GUID list, trying both text-order and little-endian GUID bytes and reporting which layout matched; it is read-only.
- **Result:** Docstring says earlier probes rejected every component by checking `inCode(vtable)`; on this build the vtable lives in `.rdata` (`r--`) and the function pointer lives in `.text`, and that bug made 126/126 components report `badVtbl`. It records measured counts: the live player entity has 126 components; a short-lived one appears first with the same count but ~20 hits, so hits break the tie. It also warns the probe hooks the HOT component lookup and a bare detach crashes the client (see `_paths.safe_shutdown`); the teardown comment says teardown is required for non-kill shutdown, and the --shutdown help says kill default ends the client deliberately and avoids the frida-agent unload race while detach attempts an orderly teardown.
- `0x1413FB700`: component lookup by AZ type id; args[0] IS an entity (FUN_1413fb700).
- **Addresses in the source:** `0x140000000`, `0x1413fb700`

## frida-player-components.py

- **Question:** Whether the live local-player entity has physics components, by resolving the player entity's component list by name.
- **Method:** It selects NewWorld.exe by process name and attaches Frida Interceptor hooks to the component lookup at 0x1413FB700 and the component append at 0x1413789C0, reading their arguments plus the entity's component-list begin/end pointers at +0x10/+0x18 to count components and collect asked/found/lost type ids. An opt-in getters mode calls each component's guarded vtable slot 0 type-id getter.
- **Result:** The docstring says a claim named local_player_has_no_physics_20261004 used a GUID list shifted by one entry and was refuted by local_player_components_step0_20261010: the live 126-component player entity contains CharacterPhysicsComponent and GameRigidBodyComponent, though presence does not establish that the body/controller is active or that movement works. It warns that an earlier version froze the client: it hooked FUN_141416740 (by-name component create), treated args[0] as an entity, read +0x10/+0x18, and invoked a function pointer found there; that argument is a SERVICE CONTAINER with maps at +0xf8/+0x188/+0x2b8, and only FUN_1413fb700 and FUN_1413789c0 take a real entity as arg0. It warns that dump() walked the whole world, tracking 12,898 pointers in one run and walking all of them every 30 s while Frida JS callbacks block the hooked thread, so the client hitched and froze; evidence is now collected inside the hook and the tracked set is bounded. It warns that find_windows("New World") matched a browser tab titled "Azoth - Servidor privado de New World" on 2026-10-10, so the target is selected by process name, never by title. It says the player entity (124 components) is only visible while the world loads, not once it is idle: an in-world idle run of FUN_1413fb700 was measured at 478 calls, all for entities below 20 components.
- `0x140000000`: IMAGE_BASE — image base used for RVA conversion
- `0x1413FB700`: LOOKUP — component lookup by AZ type id; args[0] IS an entity
- `0x1413789C0`: ADD — append component to an entity; args[0] IS an entity
- `0x141416740`: FUN_141416740 — by-name component create; the earlier unsafe version hooked it
- **Addresses in the source:** `0x140000000`, `0x1413789c0`, `0x1413fb700`, `0x141416740`

## frida-player-holder-snapshot.py

- **Question:** What the current local-player holder pointers are, by observing the getter at FUN_146800d10 once.
- **Method:** It attaches a Frida Interceptor hook to 0x146800d10 and, on its first call, reads the pointer fields at inner+8 and inner+0x10 plus a byte flag at the ready pointer without writing, then detaches. It uses a 7 s timeout in JavaScript and waits up to 9 s for the message.
- **Result:** The docstring warns: build-specific for NewWorld 1.400.6031.6004151; use only after confirming EAC is inactive; the snapshot is ephemeral runtime evidence and belongs in ignored research/sessions/, never in the atlas. It also says the probe reads only its two pointer fields and performs no writes.
- `0x140000000`: image base used in RVA conversion
- `0x146800d10`: getter FUN_146800d10 / getterVa — Interceptor target
- **Addresses in the source:** `0x140000000`, `0x146800d10`

## frida-player-id-watch.py

- **Question:** Which code writes the local player's entity id at [mgr+8].
- **Method:** It hooks the spawn gate at 0x146800d10 to capture the manager pointer from args[0], then arms Frida MemoryAccessMonitor on [mgr+8] for 8 bytes and reports writes with the originating code address.
- **Result:** The docstring states facts established 2026-09-24: this+8 is not a pointer but the local player's entity id; FUN_146801040 (mgr vtable slot 0x78) requires this+8 != 0 and *(*(this+0x10)) != 0, then looks this+8 up in a hash table at this+0x110 to obtain the actor. The spawn gate 0x146800d10 (vtable slot 0x30) applies the same two conditions and is NOPed at the call site so the FSM advances anyway. Every vtable slot is a getter, so there is no virtual setter and the id is written by ordinary code. It also says the probe uses the manager pointer captured from the gate so the earlier mistake of watching the singleton wrapper's object does not repeat.
- `0x140000000`: image base used in the rva helper
- `0x146801040`: FUN_146801040 — mgr vtable slot 0x78
- `0x146800d10`: spawn gate (vtable slot 0x30), GATE — Interceptor hook that captures mgr
- **Addresses in the source:** `0x140000000`, `0x146800d10`, `0x146801040`

## frida-player-position.py

- **Question:** What the local player's position is, read through the client's own position accessor rather than by guessed memory offsets.
- **Method:** It calls the client's position getter FUN_140fddfa0(&holder) from Frida and reads the three floats at holder+0x14c, holder+0x15c, and holder+0x16c, while counting calls to the printer FUN_141022a90, delivery FUN_143f97bf0, and RMI dispatch FUN_1416bcba0 as controls. It logs samples to JSONL and uses safe_shutdown on exit.
- **Result:** The docstring says the previous attempt (frida-movement-state.py) diffed the bytes of the entity's Transform component and found nothing, because that object's head is a pointer/counter header, not floats. It records the chain from the binary (Steam exe 8654f01d, image base 0x140000000): console command nw_getPlayerPosition (name string 0x147fcfe50) is registered at 0x1410352a1 with handler at 0x141015b30; that handler calls FUN_140fddfa0(&holder) and prints *(float*)(holder+0x14c), *(float*)(holder+0x15c), and *(float*)(holder+0x16c) through FUN_141022a90. The sibling command teleport (name 0x147fcf920, registered at 0x141034fb4) has handler at 0x141020a40 and ultimately calls FUN_140fbf3b0, so the client can set its own position locally. It describes the probe as READ-ONLY in the sense that matters: it invokes a getter the client calls itself for its own console command and reads memory; nothing is written. A comment records: MEASURED 2026-10-14, a bare session.detach() at the end of a 60 s run of THIS probe killed the client 8 min 48 s later with WER BEX64, P4: frida-agent.dll_unloaded, P7: 0x9c7e0, P8: c0000005, P9: 8 (an EXECUTE violation), the documented execute-after-unload race; safe_shutdown is the project's fix and kill is the default because every world measurement wants a fresh process afterwards anyway.
- `0x140000000`: image base of the Steam exe image
- `0x147fcfe50`: name string for console command nw_getPlayerPosition
- `0x1410352a1`: registration site of nw_getPlayerPosition inside the console-command table
- `0x141015b30`: handler for nw_getPlayerPosition
- `0x140FDDFA0`: GETTER / FUN_140fddfa0(&holder) — client's own position accessor, called by the probe
- `0x141022A90`: PRINTER / FUN_141022a90(&fmt, x, y, z) — what nw_getPlayerPosition prints with, hooked as a call counter
- `0x147fcf920`: name string for the teleport console command
- `0x141034fb4`: registration site of teleport
- `0x141020a40`: handler for the teleport command
- `0x140fbf3b0`: FUN_140fbf3b0 — ultimately called by the teleport handler; client can set its own position locally
- `0x143F97BF0`: DELIVER — 4216 delivery (control: 0 when the position reply is off)
- `0x1416BCBA0`: DISPATCH — RMI dispatch (control)
- **Addresses in the source:** `0x140000000`, `0x140fbf3b0`, `0x140fddfa0`, `0x141015b30`, `0x141020a40`, `0x141022a90`, `0x141034fb4`, `0x1410352a1`, `0x1416bcba0`, `0x143f97bf0`, `0x147fcf920`, `0x147fcfe50`

## frida-portray-probe.py

- **Question:** What does the portrayal call that runs for every state record actually see: the qword at metadata+0x880 tested by the predicate, whether the predicate accepts it, and the entity table walked by the local-player getter?
- **Method:** It attaches Interceptor hooks to the portrayal function at 0x14178db00 and the predicate at 0x146165f20, filtering predicate hooks to calls made from portrayal by comparing the return address to 0x14178db34, and reads the qword at args[1]+0x20 and args[0]. It also hooks the GATE at 0x146800d10 to capture the manager pointer, then every 4 seconds walks the manager's table at +0x110/+0x108, deduplicating nodes and reading each node's id at +0x10 and actor at +0x28 to check whether the actor's first pointer is inside the module.
- **Result:** The docstring states that FUN_141717fc0 reaches FUN_14178db00 whether or not the StateReplication trace level allows the 'newActorId' log; the level check at +0x18 is a trace gate (value 2 suppresses categories 3 and 4) and forcing it does not build an actor. It also says: Read-only. Attach after the private runtime is mapped.
- `0x141717fc0`: FUN_141717fc0, which reaches FUN_14178db00 whether or not the trace level allows the 'newActorId' log
- `0x14178db00`: FUN_14178db00, the portrayal call that runs for every state record
- `0x14178db34`: predReturn, the return address used to identify predicate calls that came from portrayal
- `0x146165f20`: predicate FUN_146165f20 that tests the qword at metadata+0x880
- `0x146800d10`: GATE, hooked to capture the manager pointer in args[0]
- **Addresses in the source:** `0x140000000`, `0x141717fc0`, `0x14178db00`, `0x14178db34`, `0x146165f20`, `0x146800d10`

## frida-position-consumer.py

- **Question:** Does the client's typed dispatcher actually run the IPositionReceiver reader?
- **Method:** It counts calls with Interceptor hooks on the facet slot5 wrapper at 0x143F98750, the reader at 0x143F97D10, and the typed inbound dispatcher at 0x146B6F190 as a control. On reader return it dumps obj+0x30 as four u32 values and obj+0x40 as a u64, sampling the first 10 calls and every 200th call, and logs the records to JSONL.
- **Result:** The docstring reports that the server already builds and sends ReceivePlayerPositionClientMsg (wire type 4216, varint `b8 41`, 36-byte body) and that a live run logged zero `Failed to unmarshal` / `ValidationError` / `transportError`; it notes that an unknown or unused type is dropped silently, and that every observed client->server record carries a 24-byte `[u32 tag][u32 len][16-byte target]` prefix that the server never sends. It also says: Read-only. Private no-EAC client; Steam untouched.
- `0x143F98750`: facet slot5 wrapper for ReceivePlayerPositionClientMsg (FUN_143f98750)
- `0x143F97D10`: the reader that fills obj+0x30 / obj+0x40 (FUN_143f97d10)
- `0x146B6F190`: typed inbound dispatcher, used as a control counter (FUN_146b6f190)
- **Addresses in the source:** `0x140000000`, `0x143f97d10`, `0x143f98750`, `0x146b6f190`

## frida-position-holder.py

- **Question:** What object holds the local player's position, what is its client-side type (vtable and AZ type GUID), and can that type be resolved on other entities?
- **Method:** It calls the existing accessor FUN_140fddfa0 through a NativeFunction on a poisoned 0x40-byte output buffer, then reads the returned object's floats at +0x14c/+0x15c/+0x16c, its vtable pointer, calls vtable slot 0 to read the AZ type GUID, and dumps 0x200 bytes. The accessor is invoked from inside an Interceptor hook on 0x1413fb700 every 20000 calls so it runs on the game thread rather than on a Frida interval thread.
- **Result:** The docstring says three attempts to find a world position inside an entity's Transform or AsyncRenderTransformComponent failed, and that the local player has no such position in either component; the object comes from FUN_140fdd9b0, not from the entity's component list. It warns that frida-agent.dll_unloaded execute-after-unload is a measured crash source here (offset 0x9c7e0, reproduced many times), so leave it attached, and that calling the accessor from a Frida interval thread returns an all-zero structure (measured: out=['0x0','0x0','0x0'] on a fully loaded world). It writes nothing.
- `0x140FDDFA0`: FUN_140fddfa0(longlong *out), the existing accessor that fills a 3-pointer structure
- `0x1413fb700`: function hooked so the accessor is called on the game thread; the game calls it constantly
- `0x140fdd9b0`: FUN_140fdd9b0, the source of the object according to the decompiled accessor
- **Addresses in the source:** `0x140000000`, `0x140fdd9b0`, `0x140fddfa0`, `0x1413fb700`

## frida-position-receiver.py

- **Question:** Does the client ever create or register an IPositionReceiver instance?
- **Method:** It attaches Interceptor hooks to the installer at 0x143F983D0, the register-by-name function at 0x143F98300, and the delivery counter at 0x143F97BF0, and can optionally hook the AZ reflection registry method read from 0x14a313ff8 through its vtable at +0x30/+8. Because the registered name is not in a register, the registry hook captures the raw context and the first stack qwords and tries each qword as a C string, and the generic registry hook is opt-in.
- **Result:** Measured 2026-10-11/12: none does (37063 registered targets, 225 distinct vtables, 0 positives), and StartMovementCommunicationMsg sent reliably on channel 0 does not change that. Static 2026-10-12 located the interface vtable 0x1482eb160 referenced by exactly ONE site, installer 0x143f983d0 (lea rax,[0x1482eb160]; mov [r8],rax), reached as slot +0x28 of the family's base vtable 0x1482ea4e8; interface registration by name is at 0x143f98300, neither has a direct caller, and both are invoked through the AZ reflection descriptor at 0x1482ea4e8; the registry global is at 0x14a313ff8. Attach BEFORE world entry; read-only, private no-EAC client.
- `0x143F983D0`: installer that stamps vtable 0x1482eb160 onto an interface sub-object
- `0x143F98300`: register-by-name function that registers the interface by name ('IPositionReceiver')
- `0x143F97BF0`: delivery counter used as a control
- `0x143f98311`: instruction address where the registry global is read via [rip+0x637bce0]
- `0x143f98318`: next instruction after the registry-global read; 0x143f98318 + 0x637bce0 = 0x14a313ff8, in .data
- `0x143f983a0`: instruction that loads the interface name string into rdx and stores it at [rsp+0x20] before the call
- **Addresses in the source:** `0x140000000`, `0x143f97bf0`, `0x143f98300`, `0x143f98311`, `0x143f98318`, `0x143f983a0`, `0x143f983d0`, `0x1482ea4e8`, `0x1482ea920`, `0x1482eb160`, `0x14a313ff8`

## frida-position-target.py

- **Question:** Which registered RMI target actually implements IPositionReceiver?
- **Method:** It hooks the RMI dispatch at 0x1416BCBA0 to capture the registry pointer and the delivery at 0x143F97BF0 to count calls/hits and read a delivery id from args[0]+8. An RPC scan reads the registered targets from the registry's map at +0x148, groups them by the object's vtable, and asks each distinct vtable's +0x20 slot once whether it answers the IPositionReceiver interface GUID returned by the client's own GUID getter FUN_143fb2b90.
- **Result:** Measured 2026-10-11: re-addressing the position reply to the capture's own input-response blob (`93a3e477cb5fd51e`) removes the `facet target ID couldn't be found` failure completely (dispatch 642/642 hits, 0 facet errors for ReceivePlayerPositionClientMsg, down from 0/601 and 13012 errors), and the delivery path's own dispatch call succeeds 260/260; but FUN_143f97bf0 still returns 0, so the position is not applied. Read-only apart from the interface queries themselves (the same call the client makes on this path anyway).
- `0x1416BCBA0`: RMI dispatch (message -> target object)
- `0x143FB2B90`: GUID getter that returns the IPositionReceiver interface GUID pointer
- `0x143F97BF0`: delivery function (DELIVER_4216) whose interface query is being satisfied
- **Addresses in the source:** `0x140000000`, `0x1416bcba0`, `0x143f97bf0`, `0x143fb2b90`

## frida-position-validate.py

- **Question:** Whether the position accessor FUN_140fddfa0 matches what the client's nw_getPlayerPosition console command prints.
- **Method:** It hooks the printer FUN_141022a90 and captures xmm0/xmm1/xmm2, directly calls the no-argument command handler 0x141015b30 with NativeFunction, reads the same position by calling the accessor FUN_140fddfa0 and reading floats at holder+0x14c, holder+0x15c, and holder+0x16c, then compares the values. If the xmm registers are unavailable it records null and the Python side falls back to the print counter alone.
- **Result:** Not stated in the script.
- `0x141015B30`: HANDLER — the nw_getPlayerPosition console command handler (no arguments)
- `0x141022A90`: PRINTER — FUN_141022a90(&fmt, x, y, z), receiving xmm0/xmm1/xmm2
- `0x140FDDFA0`: GETTER — the accessor the handler itself calls
- **Addresses in the source:** `0x140000000`, `0x140fddfa0`, `0x141015b30`, `0x141022a90`

## frida-possess-all.py

- **Question:** Whether any valid id in the manager's actor table makes the local-player FSM gate advance when written as the possessed local player.
- **Method:** It hooks the FSM gate FUN_146800d10 entry to capture the manager from args[0], allocates a persistent 16-byte flag byte set to 1 and points [mgr+0x10] at it, then walks the bucket table at mgr+0x110 using count mgr+0x108+1 and linked nodes, reading each node's id at +0x10 and actor at +0x28 and keeping actor vtables inside the module. It writes each candidate id into [mgr+8] and reports the gate answer, with list/set/clear/peek RPCs.
- **Result:** Measured: 28095 gate reads, entity 0, flag null; no writer in .text; single instance. The table was described as holding 13 real actors (vtable nw+8033f90) plus one stub. Warning: the earlier attempt crashed because the flag allocation had been freed.
- `0x146800d10`: GATE — the FSM gate FUN_146800d10 (vtable +0x30), hooked at entry to obtain the manager
- **Addresses in the source:** `0x140000000`, `0x141026080`, `0x146800d10`, `0x146801040`

## frida-possess-valid.py

- **Question:** Whether writing a node id that already has a real actor, not the stub, as the possessed local player works while keeping the ready byte alive.
- **Method:** It hooks the gate FUN_146800d10 entry to capture the manager, allocates an 8-byte flag set to 1, and walks the bucket table at mgr+0x110 with count mgr+0x108+1 and linked nodes, reading id at node+0x10 and actor at node+0x28 and checking the actor vtable is inside the module. Once at least 8 good actors exist it writes the flag pointer to [mgr+0x10] and the first good id to [mgr+8], then reports the held id and flag every 2 seconds.
- **Result:** Warning: Id 13 is the stub whose actor vtable is NULL; writing that id crashes inside the actor. The other nodes carry vtable nw+8033f90, and the script writes one of those ids and keeps the ready byte alive for the life of the process.
- `0x146800d10`: GATE — the FSM gate hooked at entry to obtain the manager
- **Addresses in the source:** `0x140000000`, `0x146800d10`, `0x146801040`

## frida-predicate-probe.py

- **Question:** Whether the LoadContextAndLevel predicate is [pGame+0x28]->vtable[0x88], and what function that slot resolves to.
- **Method:** It hooks function entries only: LoadContextAndLevel 0x146448CD0, clientContext->Initialize 0x14171B850, and Cleanup 0x146455E90. On LoadContextAndLevel entry it reports ctx flags at +0x1A0/+0x1A1/+0x1A2 and resolves the predicate by reading the global holding pGame at 0x14A7BA0E0, then [holder+0x60] as pGame, [pGame+0x28] as manager, its vtable, and vtable slot +0x88; Initialize entry reads args[6] as predicateArg, Cleanup entry records a 4-frame backtrace, and it also resolves immediately at attach time.
- **Result:** Earlier version hooked the call instruction at 0x146448E8C directly and never fired; hooking the function that contains those calls is reliable. Build 1.400.6031.6004151. Private runtime only (no EAC).
- `0x146448CD0`: LOAD — LoadContextAndLevel(param_1 = ctx)
- `0x14171B850`: INIT — clientContext->Initialize
- `0x146455E90`: CLEAN — Cleanup
- `0x146448E8C`: the call instruction at 0x146448E8C that an earlier version hooked directly and never fired (call qword ptr [rdx+0x88])
- **Addresses in the source:** `0x140000000`, `0x14171b850`, `0x146448cd0`, `0x146448e8c`, `0x1464490e1`, `0x146455e90`, `0x14a7ba0e0`

## frida-prologue-steps.py

- **Question:** Whether 0x141718034 inside FUN_141717fc0 is ever reached.
- **Method:** It hooks every listed prologue step and the deserialize helper with Interceptor.attach: 0x141717FC0 entry, 0x141717FDF frame setup, 0x141718028 before the call, 0x14171802F call to 0x146189770, 0x141718034 after the call, and 0x146189770 itself; it counts each hit and at after_call reads a U16 at rbp+0x268 as interestId. It sends counts every 10 seconds and writes nothing.
- **Result:** Measured 2026-09-27: hooking FUN_141717fc0 entry gave 283 calls, record ids 1..94 (id 1 thirty times); hooking 0x141718034 gave 0 calls.
- `0x141717FC0`: entry — function entry
- `0x141717FDF`: frame — lea rbp, [rsp-0x220] (frame set up)
- `0x141718028`: before_call — lea rcx, [rbp+0x1a8] (just before the call)
- `0x14171802F`: call_site — call 0x146189770 (the "interestId" deserialize)
- `0x141718034`: after_call — mov [rbp+0x1b0], al (right after it)
- `0x146189770`: helper — the deserialize helper itself
- **Addresses in the source:** `0x140000000`, `0x141717fc0`, `0x141717fdf`, `0x141718028`, `0x14171802f`, `0x141718034`, `0x146189770`

## frida-pump-probe.py

- **Question:** Does the typed-stream pump / dispatch wrapper 0x146b08500 ever fire while the client receives ch0 data?
- **Method:** Uses Frida Interceptor.attach on four code addresses (PUMP, PREAMBLE, UNMARSHAL, BUNDLE) and increments a counter on entry to each. It sends the counters every 2000 ms; the script calls 0x146b08500 the dispatch wrapper (vtable 0x1485848b8 slot).
- **Result:** Warning in the docstring: "If it never fires while the client receives ch0 data, the Carrier->typed-stream bridge is not wired: the client gets the bytes but nothing pumps them into the replica dispatcher." No measured count is stated.
- `0x146b08500`: dispatch wrapper (vtable 0x1485848b8 slot) / PUMP counter
- `0x1461ac120`: PREAMBLE counter
- `0x1461ac8d0`: UNMARSHAL counter / unmarshal
- `0x146a6b8e0`: BUNDLE counter
- **Addresses in the source:** `0x140000000`, `0x1461ac120`, `0x1461ac8d0`, `0x146a6b8e0`, `0x146b08500`, `0x1485848b8`

## frida-qi-census.py

- **Question:** Does any slice job answer the Transform query, challenging the earlier 'impossible' conclusion?
- **Method:** Uses Frida Interceptor.attach on QueryInterface (RVA 0x1445390 / constant 0x141445390) and on the gate FUN_141763b70 (0x141763B70). For the Transform GUID 83482f9784da4fd4bf9e7fe34c8e091f only, it records the called object pointer and whether the return value is null, counts calls and non-null returns per distinct object, counts gate calls, and records every GUID seen.
- **Result:** Docstring records the earlier conclusion: gate FUN_141763b70 runs 30 times, FUN_141582430 registers 0 times, and the slice job's QueryInterface returns null for {83482F97-…}. Warning: "Read-only. Ends through `device.kill` (hooks hot code)."
- `0x1445390` (not literal): QueryInterface RVA named in the docstring
- `0x141445390`: QueryInterface (QI constant)
- `0x141763B70`: gate (GATE constant; docstring FUN_141763b70)
- `0x141582430`: FUN_141582430, which registers 0 times in the docstring
- **Addresses in the source:** `0x140000000`, `0x141445390`, `0x141582430`, `0x141763b70`

## frida-read-sequence.py

- **Question:** What is the client's exact read sequence over a state-bundle body, including every varint read and cursor position?
- **Method:** Uses Interceptor.attach on the shared prefix-varint reader 0x14087b5c0 (logs value and cursor before/after), the outer record reader 0x146af20d0, and the inner reader 0x146af2340. It reads the cursor at reader+0x10, logs consumed byte offsets and raw bytes at the start, and deduplicates repeated outer/inner starts so re-sent bundles do not crowd out other bundles.
- **Result:** Prior probe recorded that when FUN_146af20d0 is entered the decode cursor already sits at the fragment PAYLOAD, and it consumes exactly the length field's worth of bytes (46393 for the spawn record, recordId 1) with NO nested FUN_146af2340 call. Warning: the call-graph reading of which function reads which field is not reliable enough to build on.
- `0x14087b5c0`: shared prefix-varint reader
- `0x146af20d0`: outer record reader (docstring FUN_146af20d0)
- `0x146af2340`: inner reader (docstring FUN_146af2340)
- **Addresses in the source:** `0x140000000`, `0x14087b5c0`, `0x146af20d0`, `0x146af2340`

## frida-reader-capture.py

- **Question:** What declared size and leading bytes does each message that reaches the CSDK stream reader (FUN_146b6eb70) have?
- **Method:** Uses Interceptor.attach on CSDK stream reader 0x146b6eb70; on enter it calls the client's own size_of 0x1409055d0 on param_2, reads the cursor with 0x140873230 on param_4, and calls copy helper 0x140870bc0 into a 256-byte scratch buffer to read back the length and up to 32 leading bytes.
- **Result:** Docstring records: "The client acks all 1306 of our datagrams yet only 4 messages ever reach the typed-stream reader per session." It also notes each replay body starts with a [00 01 <type>] preamble and states the test: if the four are simply the first four replay messages, the client stops consuming after a fixed budget; if scattered, the filter is by content (type id).
- `0x146b6eb70`: CSDK stream reader (docstring FUN_146b6eb70)
- `0x1409055d0`: size_of(param_2) as the client computes it (SIZE_OF; docstring writes func_0x0001409055d0)
- `0x140873230`: current read cursor inside the reader (CURSOR)
- `0x140870bc0`: copy helper that copies reader bytes out (COPY; docstring writes func_0x000140870bc0)
- **Addresses in the source:** `0x140000000`, `0x140870bc0`, `0x140873230`, `0x1409055d0`, `0x146b6eb70`

## frida-real-pump-probe.py

- **Question:** Does the real typed-stream pump at 0x146b085d0 run, is its gate open, and does it hit its success store?
- **Method:** Uses Interceptor.attach on actual pump 0x146b085d0 to count pump calls and read pointer [param_1+0x58] for gate open/closed; attaches to envelope unmarshal 0x1461ac8d0 and on leave reads param_2 bytes [code:u8][ok:u8] to count ok/fail and failure codes. It defines success store 0x146b08715 but does not attach there; the comment says attaching there patches the instruction and suggests counting [param_1+0x80] transitions from the pump hook instead.
- **Result:** Finding in docstring: "Earlier probes hooked 0x146b08500, a 7-byte helper -- not the pump. The actual pump starts at 0x146b085d0 and calls the envelope unmarshal FUN_1461ac8d0." The docstring also names the success store @0x146b08715 and says three counters decide everything: pump calls, gate open ([param_1+0x58] non-null), and success store hits (0x146b08715).
- `0x146b08500`: earlier-probed 7-byte helper -- not the pump
- `0x146b085d0`: actual pump (PUMP; docstring FUN_146b085d0)
- `0x1461ac8d0`: envelope unmarshal (UNMARSH; docstring FUN_1461ac8d0)
- `0x146b08715`: success store @0x146b08715 (SUCCESS)
- `0x140876b20`: string emptiness probe that gates the success branch (mentioned in a JS comment)
- **Addresses in the source:** `0x140000000`, `0x140876b20`, `0x1461ac8d0`, `0x146b08500`, `0x146b085d0`, `0x146b08715`

## frida-record-framing.py

- **Question:** Derive the real record/fragment framing from the client's own reads, because two container models (A and B) fit the captured bytes equally well and the capture cannot tell them apart.
- **Method:** Attaches Interceptor hooks to FUN_146af20d0 (one record) and FUN_146af2340 (one fragment); on entering a record it reads the cursor pointer from the reader context (+0x10) and snapshots 24 header bytes, then on leaving computes the cursor delta (bytes the client read for that record) and the number of nested fragment calls. Only top-level records are logged, capped at 200.
- **Result:** The docstring states both models consume all 79 captured type-0x08 bodies exactly, because in this capture record_count is always 1 and fragment_count is always 1, so 'consumes the body exactly' is not evidence.
- `0x146af2340`: FUN_146af2340 — one-fragment reader (called once per fragment)
- `0x146af20d0`: FUN_146af20d0 — reads one record
- **Addresses in the source:** `0x140000000`, `0x146af20d0`, `0x146af2340`

## frida-record-slots.py

- **Question:** Report, per state-bundle record, whether the client CREATES or UPDATES the entity, decided by whether the handler slot at state + 0x608 + record_id*0x10 was empty when the record arrived.
- **Method:** Attaches an Interceptor to the record dispatcher FUN_141717fc0; on entry it reads the slot pointer at state + 0x608 + record_id*0x10 and checks whether it is null, dumps the whole 256-entry slot table once, and on leave reports the slot value after the call plus the record id and flag. Read-only.
- **Result:** Comments warn that the capture-derived free-id set is a LOWER BOUND (built from the first record of each payload, and a payload is a sequence of records), so picking an id from it is how the first attempt chose a slot already in use and turned a creation into a silently-dropped update. Slot empty means CREATION (one call builds the entity and applies the record); slot present means UPDATE (fragments applied one by one).
- `0x141717FC0`: DISPATCHER — record dispatcher FUN_141717fc0
- **Addresses in the source:** `0x140000000`, `0x141717fc0`

## frida-record1-chain.py

- **Question:** Trace the record-1 -> manager-context -> component-cluster chain to see why, after the record-1 handler and manager-context setter fire, the component cluster is never entered and the client never streams movement.
- **Method:** Read-only Interceptor.attach hooks on five functions; it logs the record id and entity-key/metadata slot from the record handler, the context object and its +0x48/+0x50 from the manager-context setter, the delegate head/count from the portrayal delegate invoker, and mere presence of the component cluster and transform spawner. Run before entering the world so the hooks persist across the session.
- **Result:** Docstring states the manager context setter (FUN_146928d80) fires twice with the UUID-lever fix, yet the reflected-component cluster (0x141761dd0) is never entered and the client never streams movement; the cluster and GameTransformComponent spawner are expected to produce ZERO events.
- `0x141717FC0`: record1 — record-1 'local player metadata' handler (FUN_141717fc0)
- `0x146928D80`: mgrSetContext — manager context setter FUN_146928d80 (vtable +0x10 of FUN_141026080)
- `0x141570190`: portrayDelegate — portrayal delegate invoker FUN_141570190
- `0x141761DD0`: cluster — component cluster entry (expected: ZERO events)
- `0x141582430`: transformSpawn — GameTransformComponent spawner FUN_141582430 (expected: ZERO events)
- **Addresses in the source:** `0x140000000`, `0x141026080`, `0x141570190`, `0x141582430`, `0x141717fc0`, `0x141761dd0`, `0x146928d80`

## frida-remote-transform.py

- **Question:** Measure the remote-entity Transform gap (null Transform lookups on remote-player/creature entities) and optionally close it by attaching a default transform under a hard cap.
- **Method:** Hooks the two RETURN sites of the component lookup FUN_1413fb700 using onEnter (not onLeave, because at a return site rax already holds the result the client tests for null), reads rax to count nulls, and reads the slice name from the std::string at entity/+0x110 with +0x120 size and +0x128 capacity. Default --mode measure is read-only; opt-in --mode attach calls the no-arg factory FUN_14169a210 and AZ::Entity::AddComponent FUN_1413789c0 for remoteplayer entities whose state byte (entity+0x60) is 0 or 2.
- **Result:** States every session logs `Slice: Couldn't get Transform component on the slice!` for `slices/remoteplayer.dynamicslice` — 26 times in one clean session, 5 s after spawn, with the server's NPC feature disabled. The 2026-10-03 A/B ran attach unfiltered, performed 12488 attaches, stalled the game thread and the client left InGame with a connection failure; the cap defaults to 40 and must not be removed. An earlier version using onLeave reported hits=0 on a session that logged the warning 26 times, and an attach 2 minutes late measured 0 hits. Byte-verified: call @ 0x141679a5c -> 0x1413fb700, return 0x141679a61; call @ 0x1417882cc -> 0x1413fb700, return 0x1417882d1.
- `0x1413FB700`: LOOKUP — component lookup FUN_1413fb700
- `0x141679A61`: RETURN_SITES — return site of FUN_1416797d0 (after call to 0x1413fb700); hooked
- `0x1417882D1`: RETURN_SITES — return site of FUN_1417880b0 (after call to 0x1413fb700); hooked
- `0x14169A210`: FACTORY — GameTransform factory, no-arg (FUN_14169a210)
- `0x1413789C0`: ADD_COMPONENT — AZ::Entity::AddComponent (FUN_1413789c0)
- `0x141679a5c`: call site in FUN_1416797d0 that calls 0x1413fb700 (docstring)
- `0x1417882cc`: call site in FUN_1417880b0 that calls 0x1413fb700 (docstring)
- **Addresses in the source:** `0x140000000`, `0x1413789c0`, `0x1413fb700`, `0x1416797d0`, `0x141679a5c`, `0x141679a61`, `0x14169a210`, `0x1417880b0`, `0x1417882cc`, `0x1417882d1`

## frida-rep-combo.py

- **Question:** Force REP gate 1 (the carrier IsConnected virtual) to 1 and dump the V3 send buffer the client tries to send.
- **Method:** Attaches to SET_STATE (0x14645FD70) to grab the carrier object and dynamically hook its IsConnected virtual (vtable slot 0xa8) so a zero return is replaced with 1; attaches to the readiness getter (0x145A92380) to log [carrier+0xA0], and to SEND_REG (0x145A905D0) to hook the carrier send virtual (vtable slot 0 at [obj+0xb0]) and hex-dump candidate buffer pointers and lengths.
- **Result:** Not stated in the script.
- `0x14645FD70`: SET_STATE
- `0x145A92380`: READY_GETTER
- `0x145A905D0`: SEND_REG — SendRegistrationRequestV3
- **Addresses in the source:** `0x140000000`, `0x145a905d0`, `0x145a92380`, `0x14645fd70`

## frida-rep-force-ready.py

- **Question:** It tried to find out whether forcing both the IsConnected gate and the rep.ready gate makes the client send the V3 registration request.
- **Method:** It attaches Frida Interceptor hooks to SetState, the rep.ready getter, and SendRegistrationRequestV3; when SetState is called with state 10 it reads the carrier from wrapper+0x1000, resolves vtable slot 0xa8, and forces a non-zero IsConnected return to 1. It logs [carrier+0xA0] on the ready getter and, for the tracked carrier, patches a non-zero value to 0.
- **Result:** Gate 1 alone (forced since 2026-09-16) reaches state 11 but the client never sends the V3 registration.
- `0x14644a6c1`: decompiled WaitingForREPConnection case
- `0x14645FD70`: SET_STATE state setter hook target
- `0x145A92380`: READY_GETTER; rep.ready via 0x145a92380
- `0x145A905D0`: SEND_REG; SendRegistrationRequestV3()
- **Addresses in the source:** `0x140000000`, `0x145a905d0`, `0x145a92380`, `0x14644a6c1`, `0x14645fd70`

## frida-rep-fsm.py

- **Question:** It tried to trace the client's REP connection state machine live, including state transitions, the IsConnected vtable gate, and whether SendRegistrationRequest is called.
- **Method:** It attaches Frida Interceptor hooks to SetState and SendRegistrationRequest; on state 10 it reads the carrier from wrapper+0x1000 and resolves vtable slot 0xa8 at runtime, then hooks that function to log every return value.
- **Result:** Not stated in the script.
- `0x14645FD70`: SET_STATE; GameConnection::SetState(edx = new state)
- `0x145A905D0`: SEND_REG; likely SendRegistrationRequest
- **Addresses in the source:** `0x140000000`, `0x145a905d0`, `0x14645fd70`

## frida-rep-gate.py

- **Question:** It tried to watch the REP connect gate [carrier+0xE0] == 2 live, find who writes it, and trace the ActorContainerConnect entry.
- **Method:** It attaches Frida Interceptor hooks at the FSM's post-call address and the rep.ready getter, reads the wrapper, carrier, vtable, and fields, and uses MemoryAccessMonitor to watch writes to the 4-byte field at [carrier+0xE0]. It also declares the ActorContainerConnect address, though the script shows no Interceptor hook for that address.
- **Result:** Not stated in the script.
- `0x145A923A0`: GATE_GETTER; cmp dword [rcx+0xE0], 2; sete al
- `0x14644A6D1`: FSM_GATE_RET / FSM_AFTER_CALL; return address of the FSM's call
- `0x146420460`: ACTOR_CONNECT; CGame::ActorContainerConnect
- `0x14644A6C1`: FSM_CASE; WaitingForREPConnection case start
- `0x145A92380`: CARRIER_READY_GETTER; rep.ready getter
- **Addresses in the source:** `0x140000000`, `0x145a92380`, `0x145a923a0`, `0x146420460`, `0x14644a6c1`, `0x14644a6d1`

## frida-repl-gate.py

- **Question:** It tried to find out whether the client accepts the captured type-0x08 state bundles sent by the replay state stream, by reading the replication acceptance gate.
- **Method:** It attaches a read-only Frida Interceptor hook to the gate FUN_14643e7b0; on entry it reads the message sequence at msg+0x28 and instance id at msg+0x30, and on leave it reads the return value to count accepted and rejected calls and per-sequence/per-instance stats. It exposes snapshots via RPC and writes stats to a JSONL capture.
- **Result:** Warning in the lever comment: without the seq rewrite, bundles keep their captured counter, which is at or below the client's high-water, so the replication gate discards every one silently. Measured 2026-10-12: a session sent 697 state-stream events with 0 client-side errors and the world behaved exactly as if nothing had been sent; "No errors" is therefore not evidence that anything applied.
- `0x14643E7B0`: GATE; the unreliable-replication acceptance gate (FUN_14643e7b0)
- `0x1406D97B0`: SEQ_GETTER; FUN_1406d97b0 = return msg+0x28 (the sequence)
- `0x1406C10A0`: INSTANCE_GETTER; FUN_1406c10a0 = return byte [msg+0x30] (the instance id)
- **Addresses in the source:** `0x140000000`, `0x1406c10a0`, `0x1406d97b0`, `0x14643e7b0`

## frida-rmi-targets.py

- **Question:** It tried to find out which RMI target local ids the client actually has registered, whether the server-sent id is among them, and whether any registered target implements IPositionReceiver.
- **Method:** It is read-only: it attaches Frida Interceptor hooks to the RMI dispatch function and the 4216 delivery function, reads the target local id from message+8, and counts lookups/hits from the dispatch return value. It also dumps the registry hash map at registry+0x148 and the parallel array at registry+0x1b0 (stride 0x10) to list keys and check whether a target's vtable equals the 4216 object vtable 0x1482ea3e8.
- **Result:** Measured 2026-10-11 with MF_RELIABLE set: ReceivePlayerPositionClientMsg (wire 4216) decodes and its reader runs, but every application attempt logs "RMIDispatch: The facet target ID couldn't be found when trying to dispatch the RMI message. {"targetLocalId":1915519389091857855, ...}". Measured 2026-10-11 (live, one session): capacity 131072, 37063 registered keys; `1a954abc4b3185bf` (the actor id the server sends): 601 lookups, 0 hits; the blob the capture's own input-response messages carry (`93a3e477cb5fd51e`): 136 lookups, 136 hits; so `facet target ID couldn't be found` is a wrong-target problem, not a missing facet type.
- `0x1416BCBA0`: DISPATCH; FUN_1416bcba0, RMI dispatch: look the target local id up, log on miss
- `0x143F97BF0`: DELIVER_4216; 4216 object vtable +0x58: dispatch then IPositionReceiver
- `0x143FB2B90`: IFACE_GUID; returns the interface GUID the delivery looks up
- `0x148041db0`: string reference in FUN_1416bcba0 (the log line)
- `0x1417da460`: FUN_1417da460; map_find / map layout decompile
- `0x1482ea3e8`: 4216 object vtable used to flag IPositionReceiver target
- **Addresses in the source:** `0x140000000`, `0x1416bcba0`, `0x1417da460`, `0x143f97bf0`, `0x143fb2b90`, `0x148041db0`, `0x1482ea3e8`

## frida-send-caller.py

- **Question:** Trace who calls the carrier send virtual (0x146441b40) and resolve the caller's module/function to find the V3 registration send path.
- **Method:** Frida Interceptor.attach on the carrier send virtual at module base + (0x146441b40 - 0x140000000); on entry it reads the caller's return address from the stack pointer (this.context.rsp.readPointer()) and logs its offset from the module base.
- **Result:** Not stated in the script.
- `0x146441b40`: carrier send virtual; called with rcx = the message-port object
- **Addresses in the source:** `0x140000000`, `0x146441b40`

## frida-skip-eos.py

- **Question:** Whether the ClientSDK EOS skip at FUN_1444f5700 can be forced by patching the function to take its skip path.
- **Method:** Frida reads the original 12 bytes at 0x1444f5700 (module base + RVA offset), then uses Memory.patchCode to write `mov byte ptr [rcx+0x130], 1; mov al, 1; ret` (C6 81 30 01 00 00 01 B0 01 C3) and reads back the patched bytes to confirm.
- **Result:** Warning in docstring: "Our export stubs still left them failing in 48ms (Game.log 18:48:53)."
- `0x1444f5700`: FUN_1444f5700 — ClientSDK EOS skip function being patched
- `0x14a79a0e0`: global pointer read at 0x1444f5700 (`global = *0x14a79a0e0`)
- **Addresses in the source:** `0x140000000`, `0x1444f5700`, `0x14a79a0e0`

## frida-slot-watch.py

- **Question:** Wait for the next replay burst and dump the local-player slot state and record counts/IDs at the first record-visitor call.
- **Method:** Uses Frida Interceptor.attach on five stage functions to count split/portray/insert/remove/factory calls, plus a hook on record-visitor FUN_141717fc0; onEnter reads rcx (state) and rdx (record id), dumps the four local-player slots at state+0x608+i*0x10 and the manager singleton from 0x141026080 with [mgr+8]/[mgr+0x10], and samples the id==1 local slot at state+0x618 before/after; a setInterval sends counters/recordIds/dump every 5 s. Read-only.
- **Result:** Warning in docstring: "The type-0x08 pipeline runs only during a short burst right after the world entry. Attaching afterwards measures an idle process. Record counts and creation/removal hooks must be correlated to that run; a zero recorded outside the burst means the probe attached too late, not that the path never ran."
- `0x146af20d0`: hook 'split' (counter)
- `0x14178db00`: hook 'portray' (counter)
- `0x1415e68b0`: hook 'insert' (counter)
- `0x14178ec80`: hook 'remove' (counter)
- `0x141563e20`: hook 'factory' (counter)
- `0x141717fc0`: record-visitor FUN_141717fc0 (rcx=state, dx=record id, r8=fragment cursor)
- `0x141026080`: manager singleton getter called as NativeFunction to get manager
- **Addresses in the source:** `0x140000000`, `0x141026080`, `0x141563e20`, `0x1415e68b0`, `0x141717fc0`, `0x14178db00`, `0x14178ec80`, `0x146af20d0`

## frida-spawn-gate-dump.py

- **Question:** Dump live memory around the 13->14 gate: singleton, vtable, and function bytes.
- **Method:** Frida Interceptor.attach on singleton 0x141026080 (module base + RVA offset); onLeave, once, reads the manager object return value, [mgr+0] as a vtable candidate, [vt+0x30] as the virtual function pointer, then sends 96 bytes of fn and 0x40 bytes of vt for offline capstone.
- **Result:** Docstring notes the virtual at [vt+0x30] was "RVA 0x6800d10 last run".
- `0x141026080`: singleton (manager getter); return value is manager object
- **Addresses in the source:** `0x140000000`, `0x141026080`

## frida-spawn-gate-force.py

- **Question:** Whether the 4th spawn gate (13->14) can be forced by NOPing the FSM call-site check at 0x14644a8ed.
- **Method:** Frida Memory.patchCode at 0x14644a8ed replaces `test rax, rax` (48 85 C0) with three NOPs (90 90 90) after verifying the bytes match the original or are already patched; it keeps the getter body intact and uses module base arithmetic.
- **Result:** Comments note: `[carrier+0x252]` already forced 1; `virtual -> 0x146800d10`; `stuck here: returns [mgr+8] == NULL` (virtual returns [mgr+8], the local player entity created by the replica stream the client never processed); `patching the function body itself crashed the client (c0000005 @ NewWorld+0x104285d, WER 2026-09-19 20:01/20:11)`; getter body stays intact for `600+ other callers`.
- `0x14644a8bd`: FSM block (two chained gates)
- `0x14644a8c4` (not literal): call 0x145a923c0; comment: [carrier+0x252] (already forced 1)
- `0x145a923c0`: call target; comment: [carrier+0x252] (already forced 1)
- `0x14644a8c9` (not literal): test al, al
- `0x14644a8cb` (not literal): je 0x14644a9ac
- `0x14644a9ac`: je branch target (from 0x14644a8cb and 0x14644a8f0)
- `0x14644a8d1` (not literal): call 0x141026080 (singleton manager)
- `0x141026080`: singleton manager
- `0x14644a8df` (not literal): call qword ptr [rdx+0x30] (virtual call)
- `0x146800d10`: virtual target; comment: virtual -> 0x146800d10
- `0x14644a8ed`: test rax, rax (2 bytes: 48 85 C0); SITE NOPed to 90 90 90
- `0x14644a8f0` (not literal): je 0x14644a9ac; comment: stuck here: returns [mgr+8] == NULL
- **Addresses in the source:** `0x140000000`, `0x141026080`, `0x145a923c0`, `0x14644a8bd`, `0x14644a8ed`, `0x14644a9ac`, `0x146800d10`

## frida-spawn-gate-probe.py

- **Question:** Whether the GameConnection FSM block at 0x14644a8bd reaches state 14 by passing its three spawn-gate conditions, and which gate fails if it does not.
- **Method:** Frida Interceptor hooks the call site at 0x14644a8bd, reads the FSM state from [rbx+0x1530], hooks the singleton at 0x141026080 to resolve its vtable+0x30 virtual target at runtime, and logs each evaluation; it deliberately avoids hooking 0x145a923c0 because the 3-byte patched function cannot be intercepted.
- **Result:** Warning in comment: 0x145a923c0 must not be hooked because the ladder patch made it `mov al,1; ret` (3 bytes), Interceptor cannot attach, and the live error was 2026-09-19.
- `0x14644a8bd`: GameConnection FSM block / call site (lea rcx,[rbx+0x130])
- `0x145a923c0`: player-spawn getter (must not be hooked; patched to mov al,1; ret, 3 bytes)
- `0x141026080`: singleton (lazy init)
- **Addresses in the source:** `0x140000000`, `0x141026080`, `0x145a923c0`, `0x14644a8bd`

## frida-spawn-gate-watch.py

- **Question:** Whether the local player entity is now created after the VLQ fix made the world stream flow, re-testing the 2026-09-24 "never written" verdict.
- **Method:** Frida Interceptor attaches to the spawn-gate getter FUN_146800d10 and, per call, reads the entity pointer at [inner+8] and the ready holder at [inner+0x10] plus its first byte, logging transitions and periodic state.
- **Result:** Docstring records a prior verdict: 2026-09-24 "never written", taken while the replay was being truncated at 6370 B; the VLQ fix changed that, so the verdict must be re-tested before building on it.
- `0x146800d10`: spawn-gate getter (FUN_146800d10)
- **Addresses in the source:** `0x140000000`, `0x146800d10`

## frida-spawn-probe.py

- **Question:** Whether record-1 passes through portrayal, predicate, and create/delete, and what key and flag values are seen along that path.
- **Method:** Five read-only Frida Interceptor hooks log function arguments: record_id (u16 param_2), portrayal key at (param_2+0x20), predicate key and return al, creator key plus DAT_149e8f8b4 and DAT_149e8f68c, and deleter key; logs go to stdout and .azoth/logs/spawn-probe.log.
- **Result:** Not stated in the script.
- `0x141717fc0`: FUN_141717fc0 record handler entry (logs u16 record_id)
- `0x14178db00`: FUN_14178db00 portrayal entry (logs key at param_2+0x20)
- `0x146165f20`: FUN_146165f20 predicate (logs key and return al)
- `0x14178ec80`: FUN_14178ec80 creator entry (logs key and DAT flags)
- `0x1417b45c0`: FUN_1417b45c0 deleter entry (logs key being removed)
- `0x149e8f8b4`: DAT_149e8f8b4 flag read by creator hook
- `0x149e8f68c`: DAT_149e8f68c flag read by creator hook
- **Addresses in the source:** `0x140000000`, `0x141717fc0`, `0x14178db00`, `0x14178ec80`, `0x1417b45c0`, `0x146165f20`, `0x149e8f68c`, `0x149e8f8b4`

## frida-spawn-probe2.py

- **Question:** Whether record-1's portrayal call can be correlated with its portrayal key, predicate result, gate flags, list length, and downstream create/delete path.
- **Method:** It sets a wantRec1 flag on record-id 1 at FUN_141717fc0 so the next FUN_14178db00 portrayal call is treated as record-1's, then logs the key at (param_2+0x20), DAT_149e8f688/68c/740/744 flags, the (param_1+0x30) list node count/sample, predicate return al, and creator/deleter keys via Interceptor hooks.
- **Result:** Not stated in the script.
- `0x141717fc0`: FUN_141717fc0 record handler (sets record-1 flag)
- `0x14178db00`: FUN_14178db00 portrayal (logs key, flags, and list)
- `0x146165f20`: FUN_146165f20 predicate (logs return al)
- `0x14178ec80`: FUN_14178ec80 creator (logs key)
- `0x1417b45c0`: FUN_1417b45c0 deleter (logs key)
- `0x149e8f688`: DAT_149e8f688 gate flag
- `0x149e8f68c`: DAT_149e8f68c gate flag
- `0x149e8f740`: DAT_149e8f740 gate flag
- `0x149e8f744`: DAT_149e8f744 gate flag
- `0x1415e68b0`: FUN_1415e68b0 table lookup (named in docstring; no hook shown in JS)
- **Addresses in the source:** `0x140000000`, `0x1415e68b0`, `0x141717fc0`, `0x14178db00`, `0x14178ec80`, `0x1417b45c0`, `0x146165f20`, `0x149e8f688`, `0x149e8f68c`, `0x149e8f740`, `0x149e8f744`

## frida-spawn-probe3.py

- **Question:** Who builds actors—copy-constructor, factory, op-dispatch, factory-wrap, or creator—and what gate flags are seen while it happens.
- **Method:** Read-only Interceptor hooks count calls to the copy-ctor, factory, op-dispatch, factory-wrap, and creator, logging the prototype first qword and op code; a timer reads DAT flags (688/68c/740/744/8b0/8b4) and DAT_14a435a40.
- **Result:** Not stated in the script.
- `0x14161b570`: FUN_14161b570 actor copy-ctor (logs prototype first qword)
- `0x141563e20`: FUN_141563e20 factory (counts calls)
- `0x1415d91b0`: FUN_1415d91b0 op-dispatch (logs op / param_1)
- `0x1416957c0`: FUN_1416957c0 factory-wrap (counts calls)
- `0x14178ec80`: FUN_14178ec80 creator (counts bottom-loop reach)
- `0x149e8f688`: DAT_149e8f688 flag
- `0x149e8f68c`: DAT_149e8f68c flag
- `0x149e8f740`: DAT_149e8f740 flag
- `0x149e8f744`: DAT_149e8f744 flag
- `0x149e8f8b0`: DAT_149e8f8b0 flag
- `0x149e8f8b4`: DAT_149e8f8b4 flag
- `0x14a435a40` (not literal): DAT_14a435a40 (tick counter?)
- **Addresses in the source:** `0x140000000`, `0x141563e20`, `0x1415d91b0`, `0x14161b570`, `0x1416957c0`, `0x14178ec80`, `0x149e8f688`, `0x149e8f68c`, `0x149e8f740`, `0x149e8f744`, `0x149e8f8b0`, `0x149e8f8b4`

## frida-spawn-probe4.py

- **Question:** It tried to catch the 13 world actors being built and record-1’s fate.
- **Method:** It uses read-only Frida Interceptor.attach hooks on seven functions to count calls, with a flag set when record_id==1; for the record-1 portrayal hook it reads the key as a u64 at args[1]+0x20 and reports odd and high32zero, plus a tick every 8000 ms.
- **Result:** Not stated in the script.
- `0x14161b9b0`: FUN_14161b9b0: default prototype ctor (sets vtable 0x148033f90); count (hook name 'proto')
- `0x1415e68b0`: FUN_1415e68b0: portrayal table insert/lookup; count + found flag (hook name 'insert')
- `0x1415e4740`: FUN_1415e4740: table node insert; count (hook name 'nodeins')
- `0x1417ab0d0`: FUN_1417ab0d0: link existing; count (hook name 'link')
- `0x14172ce70`: FUN_14172ce70: record merge; count (hook name 'merge')
- `0x14178db00`: FUN_14178db00: portrayal; count + record-1-correlated keys (flag method; hook name 'portray')
- `0x141717fc0`: FUN_141717fc0: set flag when record_id==1 (hook name 'rec')
- **Addresses in the source:** `0x140000000`, `0x1415e4740`, `0x1415e68b0`, `0x14161b9b0`, `0x141717fc0`, `0x14172ce70`, `0x14178db00`, `0x1417ab0d0`, `0x148033f90`

## frida-spawn-probe5.py

- **Question:** It tried to follow each key’s fate through insert, creator-table lookup, and create/delete.
- **Method:** It uses read-only Frida Interceptor.attach entry hooks on six functions and stamps every event with the current record_id (last seen), reading keys from the arguments/pointers. For the lookup hook it uses onLeave to report hit/miss (0 = miss), and it notes it cannot log whether node count grew, so it logs the OUT param qword at +0x58 (0 = miss/new, else found).
- **Result:** Not stated in the script.
- `0x141717fc0`: FUN_141717fc0: record entry; sets flag when record_id==1 (single-threaded, synchronous; hook name 'rec')
- `0x1415e68b0`: FUN_1415e68b0: insert entry; key = *param_3; logs key and the OUT param qword at +0x58 (0 = miss/new, else found; hook name 'insert')
- `0x1416bdf00`: FUN_1416bdf00: lookup entry; log (isRec1, key param_2) + onLeave retval (0 = miss; hook name 'lookup')
- `0x14178ec80`: FUN_14178ec80: create entry; log (isRec1, key)
- `0x1417b45c0`: FUN_1417b45c0: delete entry; log (isRec1, key)
- `0x14178db00`: FUN_14178db00: portrayal entry; log (isRec1, key at param_2+0x20)
- **Addresses in the source:** `0x140000000`, `0x1415e68b0`, `0x1416bdf00`, `0x141717fc0`, `0x14178db00`, `0x14178ec80`, `0x1417b45c0`

## frida-stamp-callers.py

- **Question:** It tried to find out who consumes the connection’s 'last response' stamp.
- **Method:** It uses a read-only Frida Interceptor.attach hook on the stamp getter at 0x1406c6a00, takes an ACCURATE backtrace, skips its own hook frame, and prints each distinct call chain once with a hit count; frames are RVAs, and it caps backtraces after 20000 hits.
- **Result:** The docstring states the field is written exactly once at connection construction (measured process-wide: 0 writes against 9.3 M reads), and the getter has no direct callers anywhere (the calls are virtual). The code comment says 'keep the probe cheap; 20k hits is plenty.'
- `0x1406C6A00`: GETTER: mov rax,[rcx+8]; ret -- reads the stamp at conn+0xAA0+8 (also written as 0x1406c6a00 in the docstring/hook)
- `0x14486C740`: PERFRAME: per-frame reader that owns the connection object
- **Addresses in the source:** `0x140000000`, `0x1406c6a00`, `0x14486c740`

## frida-table-snap.py

- **Question:** It tried to walk the local-player manager table exactly like FUN_146801040 does and report its contents.
- **Method:** It attaches to NewWorld.exe with a Frida Interceptor.attach hook on gate FUN_146800d10 to capture mgr from args[0], then after 3 seconds reads buckets at mgr+0x110 (count = *(mgr+0x108)+1 cells of {u64 count, node*}), walks nodes {+0x00 next, +0x10 id, +0x28 actor}, checks actor vtable = *actor, and sends a one-shot JSON.
- **Result:** Not stated in the script.
- `0x146801040`: FUN_146801040: the local-player manager table walk/reference layout being copied
- `0x146800d10`: FUN_146800d10: gate used to capture mgr (args[0])
- **Addresses in the source:** `0x140000000`, `0x146800d10`, `0x146801040`

## frida-table-walk.py

- **Question:** It tried to walk the manager’s entity-id table with the layout FUN_146801040 really uses.
- **Method:** It attaches to NewWorld.exe with a Frida Interceptor.attach hook on gate FUN_146800d10 to capture mgr from args[0], then every 4000 ms reads the bucket array at mgr+0x110 and index mask at mgr+0x108, computes buckets = mask + 1, walks each cell’s count/head chain while reading entity ids at node+0x10, and sends only the largest-total walk.
- **Result:** The first attempt at this walk had the cell fields swapped and chased a bogus pointer (AV at 0x2); this version matches the disassembly. The bucket count is not stored explicitly, but mgr+0x108 is the index mask, so buckets = mask + 1 when the mask is a full low-bit run.
- `0x146801040`: FUN_146801040: manager’s slot lookup / entity-id table layout from a local per-build decompile
- `0x146800d10`: gate used to capture mgr (args[0])
- **Addresses in the source:** `0x140000000`, `0x146800d10`, `0x146801040`

## frida-teleport-handler.py

- **Question:** Whether the live client can move its own player when its own `teleport x y z` console command handler is handed a real-looking `IConsoleCmdArgs` object.
- **Method:** It uses no Interceptor hook: it calls the client's own handler 0x141020A40 directly through a NativeFunction and reads the position before and after with the client's own accessor 0x140FDDFA0 (floats at +0x14c/+0x15c/+0x16c). It builds the fake IConsoleCmdArgs by hand - a vtable with a NativeCallback at +8 returning the arg count and a NativeCallback at +0x10 returning a C string per index (getArgCount / getArg) - and keeps the callbacks, strings and buffers alive in a `keep` array so a collected NativeCallback or string cannot crash the target (a trick worth reusing).
- **Result:** Docstring states that the earlier `frida-teleport-test.py` probe called the dispatcher FUN_140fbf3b0 directly and the player did not move, and that the call had two confounds: it was made from a Frida thread rather than the client's own console path, and the object the dispatcher visited was never identified (it was not an AZ-reflected component). Warning: this MUTATES game state on success (it moves the player), so it is not read-only; say so when quoting the capture. Stated outcomes: Player MOVES -> the client CAN move its own player, so the blocker is a client-side gate on the normal input path (the ALC conversation), not missing server state; Player does NOT move -> the write path itself is inert for this entity, which supports the reading that the position is purely server-authoritative and our server must send it.
- `0x141020A40`: HANDLER - the `teleport` console command handler
- `0x140FDDFA0`: GETTER - the validated position accessor
- `0x140fbf3b0`: FUN_140fbf3b0 - the per-entity write called by the handler
- **Addresses in the source:** `0x140000000`, `0x140fbf3b0`, `0x140fddfa0`, `0x141020a40`

## frida-teleport-test.py

- **Question:** Whether the live client can move its own player, by reproducing the client's own `teleport x y z` console command and measuring the position before and after.
- **Method:** It uses no Interceptor hook: it calls the client's own generic per-entity dispatcher FUN_140fbf3b0 via NativeFunction with a hand-built 16-byte `{fn, 0}` holder (fn = the virtual-call thunk 0x14057148C, described as `mov rax,[rcx]; jmp [rax+0x18]`) and a 12-byte vec3, and reads position before and after with the client's own accessor FUN_140fddfa0 (floats at +0x14c/+0x15c/+0x16c). Its optional `--probe-dispatch` discriminator runs the same dispatcher with its own NativeCallback (kept alive in cbKeepAlive) in the holder's fn slot to count how many entities are visited, and it reports the visited object's vtable, its pointer at +0x28 and a type GUID if slot 0 behaves as a type getter.
- **Result:** Measured background quoted in the docstring: the client streams its input to the server (20 channel-1 records/s, wire `0x635`), and the local transform does not move at all. Warning: THIS MUTATES GAME STATE. It is not read-only: it moves the local player. Also noted: 0x14057148c is a virtual-call thunk (`mov rax,[rcx]; jmp [rax+0x18]`); the default target 9400,2800,90 is noted as '+~56 east of spawn'; the position is read with the client's own accessor (FUN_140fddfa0, floats at +0x14c/+0x15c/+0x16c), the same instrument validated in `frida-player-position.py`. The docstring says the dispatcher's only callers are the two branches of that handler plus two later sites, so calling it this way is the client's own code path, not an invention.
- `0x140FBF3B0`: DISPATCH - FUN_140fbf3b0(&{fn,0}, &vec3) - per-entity dispatcher
- `0x14057148C`: SETTER_THUNK - the per-entity virtual setter the command uses (a virtual-call thunk: `mov rax,[rcx]; jmp [rax+0x18]`)
- `0x140FDDFA0`: GETTER - the validated position accessor
- **Addresses in the source:** `0x140000000`, `0x14057148c`, `0x140fbf3b0`, `0x140fddfa0`, `0x141020a40`

## frida-transform-gate.py

- **Question:** Whether the GameTransformComponent registration path starting at FUN_141763b70 is ever reached at runtime, and if reached whether its gate returns null.
- **Method:** It uses Interceptor.attach on three code entry points and only counts/logs: the gate function FUN_141763b70 (counting calls and logging its argument on leave, using onLeave because it is a whole function so Frida's leave fires when it returns), the register function FUN_141582430 (counting calls and logging a0/a1), and the component lookup FUN_1413fb700 as a live-session control. It sends stats every 5000 ms; because the gate function itself returns void, the REGISTER call count is the real discriminator; it ends through device.kill because a bare detach is the measured execute-after-unload crash.
- **Result:** Docstring: the `Couldn't get Transform component` gap has been narrowed to one function, FUN_141763b70 (decompiled 2026-10-19), which calls param_1->vtable[+0x20](param_1, FUN_1407fbe80()) (the gate) and, only if that returns non-null, calls FUN_141582430, the ONLY function that registers {484AE67D-...} GameTransformComponent. Repairing the LOOKUP's answer (2026-10-19) was tried and rejected: it removed the 26 warnings and produced 26 `The slice has more than one root` errors plus an APPCRASH. The lookup runs thousands of times per second in a live session. Read-only: hooks three entry points and counts. Ends through device.kill because the client calls the hooked code continuously (a bare detach is the measured execute-after-unload crash). Stated interpretations: gate never reached -> the class map is never seeded and the fix is to reach the gate; gate reached, null -> the interface lookup fails and the fix is at the interface; gate reached, non-null -> registration DOES happen and the gap is later than believed.
- `0x141763B70`: GATE - the function above (FUN_141763b70, decompiled 2026-10-19)
- `0x141582430`: REGISTER - the only inserter of GameTransformComponent
- `0x1413FB700`: LOOKUP_VT - the component lookup, as a control that the session is live
- `0x1407FBE80`: FUN_1407fbe80(), the second argument of the param_1->vtable[+0x20] call commented 'the gate' in the decompiled snippet
- **Addresses in the source:** `0x140000000`, `0x1407fbe80`, `0x1413fb700`, `0x141582430`, `0x141763b70`

## frida-transform-lookup.py

- **Question:** Which component is missing on which entity in each null component lookup, and whether those null GameTransform lookups can be repaired by attaching a GameTransform component.
- **Method:** It uses Interceptor.attach on the component lookup FUN_1413fb700: onEnter reads args[0] (the entity) and args[1] (a pointer to the 16-byte type id), and onLeave reads the returned component and records every null lookup by the 16-byte type id it asked for (as hex), which measures the missing component instead of guessing the GUID byte order. When --mode attach (default off, cap 40) it calls the no-argument factory 0x14169A210, calls ADD_COMPONENT 0x1413789C0 on the entity, and rewrites the return value with ret.replace(t); it only acts for entity states 0 or 2, and each failure (factory threw, factory null, addComp threw, retval threw) is reported separately rather than swallowed in one catch. Trick worth reusing: hook the lookup entry/exit so the entity is a register argument, and rewrite retval (not merely install) so the caller sees the component.
- **Result:** Measured/warned in docstring and comments: hooking the two return sites measured the gap correctly (`hits=14965, nulls=26`, exactly matching the 26 `Couldn't get Transform component on the slice!` lines in Game.log) but could not repair it: at a return site the entity is a stack local, not a register, so there is nothing to pass to AddComponent. The repair is off by default and capped; `--mode attach` cap defaults to 40 and must not be removed: the 2026-10-03 A/B ran an unfiltered version of this, performed 12488 attaches, stalled the game thread, and the client left InGame with a connection failure. The factory is no-argument and returns a default-constructed transform, which may be an identity matrix, so a body appearing is the acceptance signal - not the absence of warnings. MEASURED 2026-10-19 from the null-lookup census: the type id that comes back NULL on the remoteplayer entities is 484ae67dabd04d9cb2c89bb0eec900e0, which is exactly {484AE67D-ABD0-4D9C-B2C8-9BB0EEC900E0} = GameTransformComponent; 116 nulls in one session; the lazy 'first type that nulls' heuristic picked 50b8cf6c... instead (75281 nulls), so the id is pinned as measured protocol data. The first version did args[1].readPointer().readByteArray(16), one dereference too many, so it compared garbage and reported `transformLookups=0` on 553742 calls. The signature was read from the disassembly: FUN_1413fb700(arg0 = ENTITY, arg1 = POINTER TO THE 16-BYTE TYPE ID); the lookup body is `r14 = rdx; ...; cmp qword ptr [rcx], rax` / `mov rax,[r14+8]`, comparing the type id as two qwords through the pointer in arg1; the call site in FUN_1416797d0 confirms arg0 is the entity: `mov rcx, rdi` where `rdi = [rbp+0x160]`. The previous run reported `attached=0` after the retval change because the whole block was inside one silent catch, so 'the fix failed' and 'the fix threw' were indistinguishable. MEASURED 2026-10-19: a run that only INSTALLED did `attached=26` and the session still logged all 26 warnings, because the caller tests `rax` for null and logs when it is null; installing the component does not change what the caller received. Rewriting `retval` is what makes the caller see it, and it is the only way the warning count can drop: the log line is emitted AFTER this return. Also noted: {484AE67D-ABD0-4D9C-B2C8-9BB0EEC900E0} is the entity-component Transform, NOT the AZ math struct ({5D9958E9-...}); pairing the wrong one is a documented trap.
- `0x1413FB700`: LOOKUP - the component lookup that the warning is decided by (FUN_1413fb700)
- `0x14169A210`: FACTORY - the factory (no-argument, returns a default-constructed transform)
- `0x1413789C0`: ADD_COMPONENT - the AddComponent function
- `0x1416797D0`: FUN_1416797d0 - the call site that confirms arg0 is the entity
- **Addresses in the source:** `0x140000000`, `0x1413789c0`, `0x1413fb700`, `0x1416797d0`, `0x14169a210`

## frida-transform-qi-answer.py

- **Question:** Whether answering the Transform gate's QueryInterface with the object itself lets the client's own Transform registration run and fixes the clone path by dropping the warnings while keeping a single root.
- **Method:** Attached an Interceptor to QueryInterface at 0x141445390; on leave, when the queried GUID matched 83482f9784da4fd4bf9e7fe34c8e091f and the return was null, it replaced the return value with the queried object (args[0]), while passing every other query through untouched. It also attached counter hooks at 0x141582430 and 0x141763B70.
- **Result:** Measured 2026-10-19: the gate runs 30 times, FUN_141582430 runs 0 times, and the QueryInterface at RVA 0x1445390 accepts {ED75FE05-…} and {B18D903B-…} (= ReflectContext) but returns null for {83482F97-…}. An earlier bypass removed the 26 warnings and produced 26 `The slice has more than one root` errors plus an APPCRASH in NewWorld.exe. The docstring also says that if the warnings stay at 26, FUN_141582430 ran but did not seed what the clone reads.
- `0x141445390`: job->vtable[+0x20] (QI; docstring: real QueryInterface at RVA 0x1445390)
- `0x141582430`: the only GameTransformComponent inserter (REGISTER)
- `0x141763B70`: the gate (GATE)
- **Addresses in the source:** `0x140000000`, `0x141445390`, `0x141582430`, `0x141763b70`

## frida-type-resolver.py

- **Question:** Whether the client's typed dispatcher resolves message type 4216 at all, by logging every type id it resolves with counts.
- **Method:** Hooked the type resolver at 0x1461ACFE0 with Interceptor.attach, saved the out pointer from args[1], and on leave read the 16-byte GUID written there, counting each hex value and sending the first sighting of each; an RPC `status()` returns the counts. The Python side maps GUIDs to indices from `typeindex.json`.
- **Result:** The docstring says the server sends `ReceivePlayerPositionClientMsg` (wire type 4216, GUID 39CA8BCA-2EE8-4104-B0E9-7C2A51B52FB4, 36-byte body) and `Game.log` shows no unmarshal or validation error, but the repo measured that an unused or unknown type is dropped silently. A live probe on the reader's own codec (`frida-position-consumer`) counted 0 calls to FUN_143f98750 / FUN_143f97d10 while the server logged dozens of `position-reply` events on both channel 1 (unreliable) and channel 0 (reliable). It also says the same instrument produced the "0x15d / 0x1096 / 0x1097" finding in `STATUS.md`.
- `0x1461ACFE0`: FUN_1461acfe0, the type resolver the client uses on the typed stream (RESOLVER)
- **Addresses in the source:** `0x140000000`, `0x143f97d10`, `0x143f98750`, `0x1461acfe0`

## frida-v3-send.py

- **Question:** What exact bytes the client's V3 registration would send when a JUGAR press is made.
- **Method:** Hooked 0x145A905D0, read [obj+0xb0] to find the slot-0 send function, and attached a second hook that prints rcx, four pointer slots from rcx, and 64 bytes at rcx; it re-attaches if the send function changes. The docstring describes this as dumping rcx+0x10 (buffer) / rcx+0x18 (length) if present, else rcx itself.
- **Result:** Not stated in the script.
- `0x145A905D0`: SEND_REG; stores the carrier at [obj+0xa8] and calls virtual [obj+0xb0] slot 0
- `0x146441b40`: virtual [obj+0xb0] slot 0, which eventually sends
- **Addresses in the source:** `0x140000000`, `0x145a905d0`, `0x146441b40`
