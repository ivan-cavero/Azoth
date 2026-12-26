---
id: finding-2026-12-26-replication-control-seq-and-context-fields
date: 2026-12-26
title: ReplicationControl's two unknown fields are an optional seq u64 and a mandatory clientContextInstanceId byte, both gated by GameMessagePort before dispatch
status: current
replaced_by:
evidence: [decompile, static-data, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x9, 0x8]
functions: [0x14643fa70, 0x141718840, 0x14046de30, 0x1426a9eb0, 0x146ae8480, 0x146b09040, 0x146168410, 0x1461adf60, 0x140876e10, 0x14087a330, 0x140877c30, 0x14087b910, 0x14644c540, 0x1406c1240, 0x1406d9950]
cards: [flow.presence]
runs: [run-20261226-live-close-rejoin]
source: Zword decompile of stock NewWorld.exe 30fe6461 on 2026-12-26, extending finding-2026-12-26-remote-actor-visual-removal-trigger
---

## Question

What do the two still-unknown body fields of wire `0x09` `ReplicationControl` mean, and
under what conditions are they present? Static local analysis of serialization and
ordinary use only. No client, probe, server, capture replay or code change.

Build: stock `NewWorld.exe` SHA-256
`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033` (cached Zword
binary_id).

## Answer

The two fields are the message-port delivery metadata of the Hub replication stream,
not part of the stop/pause lists:

| body offset | wire form | name in client code | presence |
| --- | --- | --- | --- |
| +0x08 | 1-byte flag; if 1, prefix-varint u64 follows | `seq` (schema label in `0x141718840`; compared/incremented by GameMessagePort) | optional: flag 0 = absent, flag 1 = present; reader rejects flag > 1 (error 4) |
| +0x10 | 1 raw byte, no flag | `clientContextInstanceId` (name in the GameMessagePort log `Switch coming from clientContextInstanceId %d to m_clientContextInstanceId %d`, string `0x148500810`) | mandatory: always serialized and always read; missing byte = reader error 2 |

Neither field is a reason, actor type or stop flag. The stop/pause data is only the
`u16` vector after them (finding-2026-12-26-remote-actor-visual-removal-trigger).

## Measured static: serialization (writer `0x146ae8480`, reader `0x146b09040`)

Message class vtable `0x148503e48` (factory `0x146438530`, record_fn for wire `0x9`,
name `ReplicationControl` in message-names.json, type descriptor `0x14a2624c0`, GUID
string `0x1484c9150`); slot 4 `0x14644c530`
calls writer `0x146ae8480`, slot 5 `0x14646d630` calls reader `0x146b09040` on the
body object at +8. The helpers fix the exact bytes:

- **Field 1 (+0x08).** Writer calls `0x146168410(&local, rdx+8)`: it tests whether the
  qword equals `0xffffffffffffffff`, writes one byte `(value != -1)`, and when true
  calls `0x140877c30`, which is a prefix-varint u64 writer (1/2/3/4/5-byte branches;
  same scheme as `0x140877b10`, which writes the u32 stopCount/totalCount that follow).
  Reader calls `0x1461adf60(&local, status, r8+8, reader)`: it reads exactly 1 byte;
  `0` means absent (returns success, does **not** write the destination qword); `1`
  means present and then calls `0x14087b910` to read a u64; any byte `>1` returns error
  4; a short read returns error 3. Order in `0x146ae8480` / `0x146b09040`: field 1,
  then field 2, then stopCount varint at object+0x420, then totalCount varint, then the
  u16 big-endian entries.
- **Field 2 (+0x10).** Writer calls `0x140876e10(&local, rdx+0x10, r8)` which emits
  exactly 1 raw byte (`*(uint8_t*)rdx` passed to the stream's write-one-byte slot).
  Reader calls `0x14087a330(&local, status, r8+0x10, reader)`: if current+1 > end it
  returns error 2; otherwise it consumes exactly 1 byte into the destination without
  any range check. There is no presence flag and no defaulting path for this byte.

Object layout check (direct helper calls, not inferred virtuals): `0x14046de30` is
`return rcx + 8`; `0x1426a9eb0` is `return rcx[0x10]` (byte at +0x10);
`0x140a17660` is `return rcx + 0x18`; `0x145f24ae0` is `return rcx[0x83]` (byte
+0x418, the entry end); `0x146ab2960` is `return rcx + (*(u32*)(rcx+0x420) + 0xc)*2`
(start + stopCount*2). So +8, +0x10, +0x18, +0x418 and +0x420 are the fields the
handler and serializer actually read.

## Measured static: ordinary use in the client

### 0x141718840 (ReplicationControl handler)

- Calls `0x14046de30(rdx)` and dereferences it: `uint64_t v5 = *(uint64_t*)...`,
  and passes it to the log field schema `seq` (string `0x1480426dc`) while logging
  `Recv ReplicationControl` (`0x1480426e0`). That is the **only** use of field 1
  inside the handler: it is logged, not used to select stop/pause entries.
- Does not read field 2 at all; it walks the stop/pause halves through
  `0x140a17660`, `0x146ab2960`, `0x145f24ae0` and calls `0x141734880` (stop) or
  `0x1417344e0` (pause) per `u16`.

### GameMessagePort 0x14643fa70 (inbound gate before the handler)

For message type `0x9` (the branch entered at `0x14643ff11`, after matching singleton
`0x146438530`), instructions `0x14643ff15..0x14643ff5d` do:

1. `0x14643ff1b call 0x1426a9eb0` -> `bl` = byte at msg+0x10 (field 2).
2. `0x14643ff26 call 0x14046de30` -> `rdx` = pointer to msg+8 (field 1).
3. `0x14643ff2e movzx ecx, byte [r14+0x80]` (the port's current context id);
   `0x14643ff36 cmp bl, cl; jne 0x14643ff62`.
4. If equal: `0x14643ff3a mov rax,[r14+0x70]; 0x14643ff3e cmp [rdx],rax;
   jne 0x14643ff62`. If field 1 equals the port's expected sequence value:
   `0x14643ff43 inc rax; 0x14643ff46 mov [r14+0x70],rax`, then
   `0x14643ff50 call 0x141718840` (dispatch) and `0x14643ff58 call 0x146457150`
   (pending-reliable drain).
5. Mismatch path `0x14643ff62`: if field 2 equals the port byte (`bl == cl`), jump to
   `0x1464401EA` (silent return). Otherwise `al = bl - cl`; if `al != 1` silent return;
   if `al == 1` log with string `0x148500810`:
   `Switch coming from clientContextInstanceId %d to m_clientContextInstanceId %d`
   (`0x14643ff7d`), then return at `0x1464401DE`.

So field 2 is the **clientContextInstanceId** of the message, compared with the port's
`m_clientContextInstanceId` byte at port+0x80; field 1 is the message **seq** compared
with the port's expected sequence at port+0x70, incremented on every accepted
ReplicationControl. Same-context seq mismatch drops the message silently; a context
byte equal to current+1 takes the named `Switch coming...` branch (both cases do not
reach `0x141718840`).

### Second signal: ReplicatedStateBundle (0x08) uses the same peer fields

The same GameMessagePort checks the same port fields on wire `0x8`: getter
`0x1406c1240` returns byte at bundle+0x30 (clientContextInstanceId) and getter
`0x1406d9950` returns pointer to bundle+0x28 (seq). The reliable bundle check
`0x14644c540` compares `r9` (context) with `port+0x80`, requires `*seq == port[0xe]`
(port+0x70), increments it, and logs the same `Switch coming...` string; its pending
path rejects a `seq == 0xffffffffffffffff` (`-1`) and requires strictly increasing
numbers. This corroborates that the two fields are the port's per-context reliable
sequence/context envelope, distinct from the replication payload. (Their offsets differ
between 0x8 and 0x9, so the wire layout is per message.)

## Conditions of presence and acceptance

- **Field 1 (seq), on the wire:** present iff the leading flag byte is `1`, followed by
  a prefix-varint u64; absent when the flag byte is `0` (no value bytes follow; the
  reader succeeds without writing the destination). Flag values `>1` are rejected
  (error 4). The writer emits flag `0` exactly when its in-memory qword is
  `0xffffffffffffffff` (`-1`). This is a measured serializer rule; the default value of
  a freshly constructed message object was not traced (no constructor located).
- **Field 1 in ordinary dispatch:** for a received 0x9, the GameMessagePort requires
  the present value to equal port+0x70 and then increments port+0x70 by one. An absent
  seq (`-1`) can only pass if the port's expected value is itself `-1`; the initial
  value and reset sites of port+0x70 were not measured, so whether an absent seq is
  ever accepted is **unknown**.
- **Field 2 (clientContextInstanceId), on the wire:** always present; exactly one raw
  byte, no flag, no optional branch; a truncated buffer fails with error 2.
- **Field 2 in ordinary dispatch:** must equal the port's current
  `m_clientContextInstanceId` at port+0x80. If it is current+1 the port logs
  `Switch coming...` and drops this message; any other difference is dropped silently.
  The handler never inspects it, and no range/enum validation is in the reader.

## Facts vs inference vs unknown

- **Measured references/facts:** field offsets +8/+0x10; writer/reader byte sequences
  and error codes; `seq` schema label and `clientContextInstanceId` log label; port
  comparison and increment instructions; `Switch coming...` string; bundle getters and
  `0x14644c540` cross-check.
- **Inference:** that the pair is the general per-context reliable sequence/context
  envelope of the replication GameMessagePort (supported by two message types sharing
  the same port fields and check). The exact protocol-level name of `seq` beyond the
  client log label, whether it is a monotonic per-context counter reset at context
  switch, and how the server chooses values are not proven here.
- **Unknown / not guessed:** no committed capture contains wire 0x9 (only 0x8 bundle
  captures exist), so no real pair `(seq, clientContextInstanceId)` or absent-seq
  example was observed. Values must not be assumed (do not write 0, 1 or any literal
  without a capture or probe). The initial value of port+0x70/port+0x80, the condition
  under which a sender would set seq to `-1`, and whether the official server uses the
  standalone 0x9 or the embedded bundle control are all open. Stock/private client and
  other builds were not tested.

## Reproducible recipe (Zword on stock 30fe6461..., cached binary_id)

- `zword decompile 0x146ae8480` (writer) and `0x146b09040` (reader) plus callers
  `0x14644c530` / `0x14646d630`; `zword decompile 0x146168410`, `0x1461adf60`,
  `0x140876e10`, `0x14087a330`, `0x140877c30`, `0x14087b910`.
- `zword decompile 0x14046de30` (returns rcx+8), `0x1426a9eb0` (`rcx[0x10]`),
  `0x140a17660`, `0x145f24ae0`, `0x146ab2960`; `zword decompile 0x141718840`
  (log `seq` at `0x141718892`, strings `0x1480426dc`/`0x1480426e0`).
- `zword decompile 0x14643fa70` and inspect instructions around `0x14643ff15`:
  calls `0x1426a9eb0` and `0x14046de30`; compares against `[r14+0x80]` and
  `[r14+0x70]`; increments `[r14+0x70]` at `0x14643ff43..0x14643ff46`; dispatch at
  `0x14643ff50`; mismatch path `0x14643ff62`; log string `0x148500810` at
  `0x14643ff7d`.
- Cross-check: `zword decompile 0x1406c1240` (bundle byte +0x30),
  `0x1406d9950` (bundle +0x28), `zword decompile 0x14644c540`.

No sweep, no live probe, no code edit.

## Server consequence

- **Client expectation:** whatever message carries a ReplicationControl (standalone
  0x9 or embedded in 0x8), its first two serialized fields must be: (1) a flag byte
  plus, when flag=1, a prefix-varint u64 equal to the GameMessagePort's next expected
  seq (port+0x70, incremented by one per accepted 0x9); (2) one raw byte equal to the
  port's current `m_clientContextInstanceId` (port+0x80). Only then does the client
  reach `0x141718840` and apply the stop/pause interestIds.
- **Invariant / failure mode:** wrong context byte (not current) or wrong/absent seq
  means the message is dropped before the handler (silent for same-context seq
  mismatch, named `Switch coming...` for context+1). A server that sends a 0x09 stop
  with guessed fields will not remove the remote player; it will never reach
  `0x141734880`. The server must not guess the context byte or seq; both values and
  their lifecycle are currently unknown from captures.
- **Blocking a proper implementation:** the two fields now have static meaning and
  wire encoding, but there is no capture/probe evidence of their live values, their
  initial/reset state, or a real 0x9 message. Rust must not encode 0x09 until a
  capture or measured probe names and confirms the values (per protocol rules). The
  stop entry finding remains
  `finding-2026-12-26-remote-actor-visual-removal-trigger`; related
  `finding-2026-12-26-client-actor-removal` and pending-peer-close-ghost.
- **Smallest next check:** in a future approved live run, hook/read GameMessagePort
  fields +0x70 and +0x80 and the two getters `0x14046de30`/`0x1426a9eb0` on an
  observed 0x9, or capture an official 0x9. Until then: no value guessed, no encoding.