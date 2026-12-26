---
id: finding-2026-12-26-leave-delivered-acked-not-removed
date: 2026-12-26
title: The server queues and sends the 0xa8 leave within 2.4 ms and the client ACKs it, yet the observer still draws the actor
status: current
replaced_by:
evidence: [live, static-data, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0xa8]
functions: [0x1407c8d90]
cards: [flow.presence]
runs: [run-20261226-live-close-rejoin]
source: local .azoth/logs/world.log, session Game.log files and server source audit
---

## What was checked

Local material only; no live client, probe or server run was started and no code was changed.
Builds: client `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`
(private copy `97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`), server
`9e4966eb6f52c5c7351b2a63f96ee8c1867a60afc994661835894bc7f7270d98` (as recorded in
[run-20261226-live-close-rejoin](../runs/run-20261226-live-close-rejoin.md)).

Server path (measured from logs, then matched to code):

1. `control::answer_line` removes the peer (`Sessions::close_generation`) and logs
   `Closed: control close ...`. In `world.log` line 57229:
   `10:24:45.0614458Z Closed: control close generation=1 transport_removed=true (peer 127.0.0.1:27000)`.
2. The next `world_tick` calls `Sessions::refresh_remote_actors(50.0)`
   (`server/crates/everfall-worldd/src/sessions/remote.rs`). It drops the actor from the
   observer's `remote_views`, increments `changes.left`, calls
   `RepSession::queue_remote_change(RemoteActorChange::Absent { actor })` and returns the log
   line. Line 57230: `10:24:45.0618873Z remote-actor leave actor=001122... (peer 127.0.0.1:27001)`,
   0.442 ms after `Closed`.
3. `pump_state_stream` / `remote_chunks(Absent)`
   (`server/crates/everfall-world/src/rep/stream.rs:321,208-232`) removes the actor from
   `registered_remote` and frames `client_remove_entry_record(actor)` =
   `typed_record(0xa8, 16-byte actor GUID)` (`everfall-world/src/remote.rs`). The record is
   one unchunked payload: 1-byte VLQ length + 2-byte `00 01` marker + 2-byte prefix varint
   `0xa8` + 16-byte body = 21 bytes; Carrier adds 4-byte envelope + 8-byte record header =
   **33 bytes**. `send_reliable` pushes it into `in_flight`.
4. `outbound::pump_ladder` logs `ladder sent: 33 bytes` for the first datagram of the
   Pumped::Ladder list. Line 57231: `10:24:45.0638072Z ladder sent: 33 bytes (peer
   127.0.0.1:27001)`, **1.92 ms after the leave log (2.36 ms after Closed)**.
   Same second direction: line 105760 `10:26:56.9194598Z Closed: control close generation=2`;
   line 105761 `10:26:56.9196502Z remote-actor leave actor=0a1b... (peer 127.0.0.1:27000)`;
   line 105762 `10:26:56.92093Z ladder sent: 33 bytes (peer 127.0.0.1:27000)` (+1.28 ms
   after leave, +1.47 ms after Closed). For comparison, an enter queues the same 33-byte
   `0xa4` record and is followed by the record-90 chunks (lines 23156-23168: 33 bytes then
   681 bytes); after the leave only local-player 1114-byte chunks follow, no remote record 90.
5. No retransmission or stall appears: the whole `world.log` has **0** `resent: 33 bytes`,
   **0** `reliable stalled` and no `0xa8` in a stall line. After the leave, no
   `remote-actor move/enter` for that actor is logged to that observer until the later
   re-entry (`10:26:02.680` for A; `10:28:52.078` for B).

Client ACK (measured from client `SM_CT_ACKS` records in the same log; decoded with the
`0x40 range [last u16][first u16]` rule in `everfall-wire/src/system.rs:acknowledged_envelopes`):

- Close A -> B (peer 27001): before the leave, the ACK at `10:24:45.0246797Z` covers
  envelopes **3869..=3874**. The next three server sends are `1114B@45.0250849` (3875),
  `587B@45.029134` (3876) and the **33B leave@45.0638072 (3877)**. The client ACK at
  `10:24:45.07583Z` has payload `40 0f 25 0f 1e 06` = envelopes **3870..=3877**, covering
  leave envelope **3877** **12.0 ms after it was sent**. The next ACK (45.276893Z,
  3878..=3883) covers the following six 1114-byte sends, confirming the envelope mapping.
- Close B -> A (peer 27000): the ACK at `10:26:56.7492985Z` covers **3287..=3294**; the
  681-byte send at 56.7287009 is 3294, so the 33B leave at 56.92093 is **3295**. The client
  ACK at `10:26:56.9499359Z` has payload `40 0c e4 0c df 06` = envelopes **3295..=3300**
  (leave 3295 plus five 1114-byte sends), covering leave **29.0 ms after it was sent**.

So the chain **queue -> framing -> send -> Carrier receive ACK** is measured for both
directions. What is **not** measured is client application: the observer's Game.log has no
line at the leave time (`b-134427541557568935/Game.log` has only the 26 remoteplayer slice
warnings at 10:23:39.474 and no line at 10:24:45; `temp-a/Game.log` has no line at
10:26:56), while the run's screenshots show the body still drawn at +8.17 s and +38.75 s
([run record](../runs/run-20261226-live-close-rejoin.md)). A Carrier ACK proves the datagram
reached the client transport, not that the 0xa8 handler ran or removed an entity.

## Reproducible recipe

From the repository root (PowerShell):

```powershell
# queue -> send, both directions
$l = Get-Content .azoth/logs/world.log
$l[57227..57232]; $l[105758..105763]
# client ACK records around each leave (payload is flags + last + first + sys id)
$l[57150..57380] | Select-String "sys 0x06|remote-actor|Closed:|ladder sent: 33"
$l[105650..106200] | Select-String "sys 0x06|remote-actor|Closed:|ladder sent: 33"
Select-String -Path .azoth/logs/world.log -Pattern "resent: 33 bytes|reliable stalled|0xa8"
```

## Hypotheses (inferred, not measured)

- **H1, client-side removal path fails or is incomplete.** `0xa8` is ACKed at the Carrier
  layer but either does not reach its application handler, or its handler only removes a
  routing/entry-authorization record and does not tear down the remote `remoteplayer`
  slice/entity/render node created by `0xa4` + record 90. Static evidence in
  [finding-2026-10-25-complete-rung-map](2026-10-25-complete-rung-map.md): `0xa8` is
  `ClientRemoveEntryMsg`; descriptor `0x1407ec920` installs vtable `0x147f45d88` whose
  unmarshal `0x1407c8d90` reads 16 raw bytes on `ClientActorRoutingAuthorizationTrait`.
  No client evidence shows what that trait does to the rendered entity. The remote body
  path is the `remoteplayer.dynamicslice`/GDE path, so routing-entry removal and slice
  teardown may be different paths.
- **H2, another client-side message or condition is needed for visual removal.** The real
  leave may require an additional teardown record/order, not `0xa8` alone. This is weaker:
  the 16-byte body and A/B wire shape are already captured/verified for `0xa8`, but no
  official capture of a *client-applied* remote leave is recorded here.
- **Ruled out by this evidence:** the server did not fail to queue or send the leave, and
  the leave datagram was not lost in transport before the client Carrier ACK (both
  directions, 12.0 ms and 29.0 ms to ACK, zero resends/stalls).

## Discriminating test (not run here; needs a live agent)

Two private clients, A in world and B entering then closed by `efm close B`, with EAC
confirmed stopped and a probe on observer A started only through `efm probe A`:

1. Verify the client hash `30fe6461...` and hook `0x1407c8d90` (the `0xa8` unmarshal)
   to count calls and read the 16-byte actor GUID; also hook a known-running control function
   (`0x14486e6f0`) so a zero count is falsifiable.
2. Save A's Game.log and screenshots at +0.2 s, +1 s, +5 s after `efm close B`, plus the
   worldd log.
3. Decision: handler count 0 with leave ACKed -> Carrier received it, application dispatch
   or decode failed. Handler count >=1 and entity/render node gone but screenshot still
   shows it -> renderer/nameplate teardown is separate. Handler count >=1 and entity/render
   node remains -> `0xa8` alone does not remove the rendered remote actor; find the missing
   teardown/order before changing the timeout.

Server-side recurrence check (no probe needed): after `control close`, expect `Closed:
control close`, then `remote-actor leave`, then `ladder sent: 33 bytes` to the remaining
observer within one pump slot, and the client's `SM_CT_ACKS` range must include the leave
envelope. This catches queue/send regressions; it cannot prove visual removal by itself.

## Server consequence

- The server **owns** per-observer remote-actor presence. On removal it must send **one**
  `0xa8` (`ClientRemoveEntryMsg`, 16-byte actor GUID) reliable, on the state-stream data
  channel, in the next available stream slot (measured 1.3-2.4 ms after queue when no burst
  is active), and must not send record-90 states for that actor afterward. The client
  returns only a Carrier `SM_CT_ACKS`; the server must treat that as transport receipt,
  never as proof that the client removed the actor.
- Invariants: per-observer view set drives presence; a leave must precede any later
  `0xa4` + record-90 re-enter for the same actor GUID; `registered_remote` must be cleared
  on `Absent` while an in-flight local state burst is allowed to finish; do not fake
  removal by shortening the silence timeout while client application is unproven.
- Smallest regression test: existing worldd control/remote tests cover queue and order; add
  a live log check (above) that the 33-byte send occurs and is ACKed. A local unit test
  cannot prove client visual removal.
- Blocking a perfect server implementation: whether `0xa8` alone removes the rendered
  entity/nameplate on the stock/private client and what client-side teardown is missing.
  Related open items: [pending-peer-close-ghost](../pending/peer-close-ghost.md) and
  [pending-client-rejoin-crash](../pending/client-rejoin-crash.md).
