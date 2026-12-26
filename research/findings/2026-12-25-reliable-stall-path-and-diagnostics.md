---
id: finding-2026-12-25-reliable-stall-path-and-diagnostics
date: 2026-12-25
title: Reliable records are retained until ACKed and now log one stall line after 8 resends
status: current
replaced_by:
evidence: [static-data, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x15d, 0x663, 0x08]
functions: []
cards: [flow.world-entry.rung.level-info]
runs: [run-20261225-world-entry-fixes]
source: analysis of server/crates/everfall-world/src/rep/reliable.rs and old world logs
---

## Measured (server code)

- Every reliable Carrier record enters `InFlight` and stays until an `SM_CT_ACKS` names its current
  envelope. There is no drop timeout. Resends keep the same `message_seq` and `reliable_seq` but use
  a new envelope; the wait is 300 ms, then 600 ms, then 1200 ms capped, at most 4 resends per pump.
- The current plan is 70 records: 8 single-record rungs (`0x40a`, `0x1be`, `0x651`, `0xa4` twice,
  `0x14f`, `0x18a6`, `0x663`), 12 chunks of `0x65c`, 43 chunks of the sealed spawn `0x08`, and
  7 chunks of the emitted state `0x08`. The periodic stream then adds 7 reliable `0x08` chunks every
  250 ms, and the heartbeat (`0x15d`) adds one reliable record every 1 s.
- `on_app_data_reported` removes a flight only when `outcome.acked` contains `flight.envelope`.
  Resending overwrites `flight.envelope` with the new envelope, so an ACK for an earlier envelope of
  that same record no longer matches it. This is a concrete server-side hazard when ACK coalescing or
  a lost resent copy outruns a resend; ACK behavior was deliberately not changed yet.
- Historical observation from `.azoth/logs/runs/run-20261223-efm-live/world.log` (2026-12-23, older
  server): `resent: 1114/587/25 bytes (22 reliable record(s) in flight)` repeated while the client
  kept sending `0x635` inputs and bare/continuous `SM_CT_ACKS` for later envelopes. That rules out
  total transport silence in that event and leaves either a subset of records/chunks the client did
  not acknowledge or an envelope-matching failure as the candidates. The exact 22 were not decoded
  then and were not reproduced on the current server.

## Implemented diagnostics

- `server/crates/everfall-world/src/rep/reliable.rs`: `STALL_RESEND_THRESHOLD = 8` (about 8.1 s of
  backoff). When a flight's resend count crosses it, one `ReliableStall` is pushed with wire id,
  optional ladder rung, envelope, `message_seq`, `reliable_seq`, chunk `(index, count)`, payload
  length, resend count and in-flight count. `take_stall_reports()` drains it; later resends of that
  flight never report again.
- `server/crates/everfall-worldd/src/sessions.rs` carries the report as `Pumped::Stalled`, and
  `outbound.rs` logs once per record: `reliable stalled: wire=... rung=... envelope=... message_seq=...
  reliable_seq=... chunk=... payload=... bytes resends=... in_flight=...`.
- Tests: `rep::reliable::tests::a_stalled_reliable_record_is_reported_once_at_the_resend_threshold`
  and `every_stuck_record_gets_its_own_one_shot_report`. Normal entries have zero resends, so the
  diagnostic stays silent there.

## Not tested

- The 2026-12-25 stuck entry was not reproduced, so the diagnostic has not yet printed a live 22-record
  stall. Whether those records are plan chunks, a state burst, the heartbeat, or a client-side reliable
  queue stall remains open.
