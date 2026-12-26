---
id: finding-2026-12-26-client-actor-removal
date: 2026-12-26
title: 0xa8 ClientRemoveEntryMsg only revokes the client's actor routing authorization; it carries no reason and does not touch the remote entity
status: current
replaced_by:
evidence: [decompile, static-data, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0xa8, 0xa4]
functions: [0x1407ec920, 0x147f45d88, 0x1407c2080, 0x1407c8d90, 0x146b707d0, 0x146b71130, 0x146b71192, 0x146b6a710, 0x146b6df40, 0x146b6f370, 0x146b71910, 0x146b71460, 0x146b701b0, 0x14178ea40, 0x14178ec80, 0x141718de0, 0x14175dbe0, 0x1407f7f20]
cards: [msg.client-add-entry, flow.presence]
runs: [run-20261226-live-close-rejoin]
source: Zword decompile of stock NewWorld.exe (30fe6461...) on 2026-12-26 plus local client logs and the existing leave/ACK finding
---

## Question

What does lowering a remote actor (wire 0xa8, checked) mean on the client, and does
the client distinguish leaving the area, destroying an entity and disconnecting?

## Build and method

Stock `NewWorld.exe` SHA-256 `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`,
read with Zword (cached binary_id of the same hash). No live client, probe or server
was started. Runtime logs were read only to check what the client logged.

## 0xa8 is ClientRemoveEntryMsg, body is exactly one 16-byte actor id (measured static)

- `research/derived/message-names.json`: wire index 168, GUID
  `3C70B3A4-F1C9-4206-9C3B-2E8D132C95C4`, name `ClientRemoveEntryMsg`, trait
  `ClientActorRoutingAuthorizationTrait`; record_fn `0x1407ec920`, registration
  lambda `0x1407c8350`, type descriptor `0x14a138280`.
- Factory `0x1407ec920` reads the name string at `0x147f45368` ("ClientRemoveEntryMsg")
  and the GUID text at `0x147f45380`, and installs vtable `0x147f45d88` on a 0x10-byte
  message object (`0x1407ecadc` stores the vtable pointer).
- Vtable `0x147f45d88`: slot 4 = `0x1407c2080` (marshal) calls the stream vtable
  `+0x40` with `(object+8, 0x10)`; slot 5 = `0x1407c8d90` (unmarshal) calls
  `0x1408787b0(reader, object+8, 0x10, ok)` and on failure calls object vfunc `+0x38`.
  So the body is 16 raw bytes at object+8 = one actor id, with **no reason, cause,
  flags or second field**.
- The same trait registers 0x70 `ClientActorRoutingAuthorizationTrait` (112), 0x7f
  `State` (127), 0x95 `AddEntryMsg` (149), 0x9f `RemoveEntryMsg` (159), 0xa4
  `ClientAddEntryMsg` (164, GUID `e3578b38-...`) and 0xa8 (168). 0xa8 is the
  counterpart of 0xa4, not a separate actor-destroy message.
- Envelope: the committed capture has only 0xa4 (`0x8_T0xa4_R.bin`, 20 bytes total:
  marker `00 01`, type varint, 16-byte actor id). 0xa8 uses the same record shape;
  finding-2026-12-26-leave-delivered-acked-not-removed recorded the server's 21-byte
  typed record / 33-byte carrier datagram. The client-side 16-byte read/write above is
  independent of that.

## What the 0xa8 handler does: removes the actor from a send-routing authorization list only

Measured static on `30fe6461...`:

- Inbound path: `0x146b701b0` (vtable_148592a58::slot_2, packet decode + type dispatch)
  calls `0x146b707d0` at `0x146b70379`. `0x146b707d0` is the large per-message handler
  on the Javelin stream processor (the 0x770-byte processor whose ctor is `0x146b69ad0`;
  `rdi/rcx` is that processor). It identifies each message by comparing the decoded
  message type against the type singleton from the message's record_fn
  (`sub_146159ce0`, e.g. `0x146b70825` for type 3, `0x146b70f8a` for 0xa4).
- 0xa8 branch (exact instructions): `0x146b71130 call 0x1407ec920` (get the
  ClientRemoveEntryMsg type singleton), `0x146b71154 call 0x146159ce0` (type match);
  if it matches, `0x146b71192 mov r9,[rsi]` (message object), `0x146b71195 mov r8,[rdi+648h]`
  and `0x146b7119c mov rcx,[rdi+640h]` load the processor's 16-byte-entry vector
  `[proc+0x640, proc+0x648)`; the loop compares the message's actor id
  (`[r9+8]`, `[r9+10h]`) with each entry. On a match `0x146b711e4 call 0x147aae6a1`
  (vector erase/memmove) and `0x146b711e9 add qword [rdi+648h], -0x10`; then
  `0x146b711f1 jmp 0x146b71440`, which is the plain pop/ret epilogue (verified:
  0x146b71440..0x146b7145a are `mov rbx,[rsp+0E0h]; add rsp,0A0h; pop...; ret`).
  On no match it jumps directly to the same epilogue.
- **The 0xa8 branch makes no other call**: no listener notification, no logging, no
  call into the entity/portrayal/AOI layer, no slice unload.
- 0xa4 branch (for comparison): `0x146b70f66 call 0x1407ec060` (ClientAddEntryMsg
  singleton), type test at `0x146b70f8a`, then compare the message's 16-byte actor id
  (`[rbx+8]`, `[rbx+10h]`) with the two qwords of the singleton returned by
  `0x1407f7f20` (`0x146b70fcf`). If it differs: `0x146b7111a call 0x146b6a710`
  appends the 16-byte actor id to the same `proc+0x640` vector, and `0x146b71126
  call 0x146b6df40` flushes queued per-actor messages for that actor (see below). If it
  equals the target actor, a separate target-whitelist branch runs (not decoded here).
- Meaning of the `proc+0x640` list (measured static from its checker/caller):
  `0x146b6f370(proc, actorId)` returns true if byte `proc+0x6f0` is 0, or the actor is
  the `0x1407f7f20` target actor, or the actor id is in `[proc+0x640, proc+0x648)`;
  a hit is moved to the front (LRU). It is called by the outbound send method
  `0x146b71910` at `0x146b71a08`. When it returns false, the client logs
  `Tried to message an unauthorized target=%s` (string `0x148592670`, data read at
  `0x146b71b25`) and queues the message via `0x146b71460` into the per-actor hash table
  at `proc+0x6c0` keyed by target actor id. `0x146b6df40` is called only from the 0xa4
  branch (`0x146b71126`); it finds the queued messages for that actor and sends them
  through the outbound codec (`proc+0x118`, via `0x146b715f0`), then removes the queue
  entry.

Therefore, on this build, **0xa4 grants the client permission to route (send) messages
to one actor id and flushes messages already queued for it, and 0xa8 revokes that actor
id from the same authorization list.** Neither message is an entity spawn/despawn.
0xa8 is cause-agnostic: the wire body carries only the actor id, and the client branch
performs the same vector erase for every cause.

## Does the client distinguish area exit, entity destroy and disconnect?

- In the 0xa8 path: **no**. No reason/cause byte exists in the body (16 raw bytes,
  `0x1407c2080` / `0x1407c8d90`), and `0x146b707d0` has one branch that only erases
  the actor from `proc+0x640`.
- The rendered remote actor is managed elsewhere. The replica/portrayal removal
  function `0x14178ec80` (inside `0x14178ea40`, "Removes/destroys portrayal state for
  an entity") has one caller: `0x141718de0` at `0x14171965d` and `0x141719acf`;
  `0x141718de0` is called from `0x14175dbe0` at `0x14175e1ab`. None of these is
  reachable from `0x146b707d0`. So 0xa8 alone does not remove the remote entity,
  slice, render node or nameplate.
- This is consistent with the local measurements: in the client Game.log of B first
  generation (`.azoth/sessions/b-134427541557568935/Game.log`) there is no line at the
  leave time 10:24:45 (only the 26 `remoteplayer.dynamicslice` warnings at
  10:23:39.474), and the run's screenshots still show A at +8.17 s
  (run-20261226-live-close-rejoin). The ACK finding already measured that the 33-byte
  0xa8 datagram reached the client transport and was ACKed; this finding supplies the
  missing static half of its H1: the 0xa8 application handler only erases a routing
  authorization entry.
- Other actor-lifecycle messages exist in the client binary (e.g. 0x79
  `AddActorMessage`, 0x1c1 `ActorStatusNotificationMessage`, 0x397
  `DeleteActorMessage`) and the client has the separate AOI portrayal removal path
  above. None appears in committed captures or in our server's traffic, and their
  handlers were not traced here. Whether the official game uses any of them (or an AOI
  state/interest condition) to destroy a remote entity versus only leaving the area or
  disconnecting is **unknown** from local evidence.

## Reproducible recipe

PowerShell, stock binary hash checked at `D:\Games\New World\Bin64\NewWorld.exe`
(binary_id `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`):

- `zword find_string "ClientRemoveEntryMsg"` -> string `0x147f45368`, GUID
  `0x147f45380`; `zword xrefs 0x147f45368` -> factory `0x1407ec920`.
- `zword decompile 0x1407ec920`, `zword read_class 0x147f45d88`,
  `zword decompile 0x1407c2080`, `zword decompile 0x1407c8d90`.
- `zword decompile 0x146b707d0` (handler); inspect instructions at
  `0x146b70f66..0x146b71130` (0xa4 branch) and `0x146b71130..0x146b711f1` + epilogue
  `0x146b71440` (0xa8 branch). `zword decompile 0x146b6f370`,
  `0x146b6df40`, `0x146b6a710`, `0x146b71460`, `0x146b71910`,
  `0x146b701b0`.
- In PowerShell: `Select-String -Path .azoth\sessions\b-134427541557568935\Game.log -Pattern '10:24:4'`
  returns no line; `Select-String -Path research\atlas\javelin-messages.json -Pattern
  'ClientRemoveEntryMsg' -Context 1,4`.

Zword calls on the cached binary_id; no sweep; no live probe.

## Not tested / limits

- No live probe: the handler branch was not observed executing at runtime, and the
  `proc+0x640` vector was not read from memory. The static branch plus the separate
  ACK measurement is the evidence.
- No official capture contains 0xa8 (only 0xa4 exists in committed fixtures); the
  16-byte body shape is static, not a capture comparison from Amazon's server.
- The 0xa4 target-whitelist branch (when the actor id equals `0x1407f7f20`) and the
  `0x95`/`0x9f` AddEntryMsg/RemoveEntryMsg bodies and direction were not decoded.
- What removes a rendered remote player on a stock/private client (message, AOI state
  condition, slice unload) was not found; the `0x14175dbe0 -> 0x141718de0 ->
  0x14178ea40/0x14178ec80` path is identified only as the portrayal-remove function and
  its immediate callers, not its trigger.
- Stock client and other builds not tested.

## Server consequence

- **Client expectation / direction / rate:** server -> client on the REP state channel:
  one 0xa8 record per removal, body = 16-byte actor GUID, reliable, no cause field.
  0xa4 grants routing authorization; 0xa8 revokes it. The client returns only a
  Carrier ACK for the record; no application-level confirmation is on the wire.
- **Ownership and validation:** the server owns presence and which actor ids the client
  may route to. The client validates only that the body is 16 bytes; it does not
  interpret a reason. The server must not invent a reason byte, and must treat
  0xa4/0xa8 as authorization changes, not as entity spawn/despawn.
- **Invariant:** after 0xa8 for an actor, messages the client addresses to that actor
  are refused/queued with "Tried to message an unauthorized target"; re-entry must
  send 0xa4 before the client can route to that actor again. Sending 0xa8 does **not**
  by itself make the remote body disappear on this build: the live run still drew the
  actor +8.17 s and +38.75 s after leave. A proper server implementation needs the
  actual client teardown path before it can promise visual removal; until then a short
  timeout or more 0xa8 records cannot fix the ghost.
- **Smallest test/probe:** with two clients, hook `0x146b71130` (0xa8 handler) or read
  `processor+0x640..0x648` before/after a leave to confirm the authorization entry
  is erased, and hook `0x141718de0`/`0x14178ec80` to see whether any message or state
  condition triggers portrayal removal. A log-only check of server send/ACK cannot
  distinguish "handler ran" from "entity removed".
- **Unknown blocking perfect server:** which client message or AOI/state condition
  removes the remoteplayer slice/entity/nameplate, and whether the real server uses a
  different message for area exit, entity destruction and disconnect. Links:
  pending-peer-close-ghost, pending-client-rejoin-crash, and
  finding-2026-12-26-leave-delivered-acked-not-removed (supports H2; runtime dispatch remains unverified).
