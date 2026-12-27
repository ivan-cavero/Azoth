---
id: run-20261226-reliable-envelope-ack-tests
date: 2026-12-26
title: Deterministic reliable-ACK tests on HEAD, first patch and final windowed history
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: stock
server:
folder: .azoth/logs/runs/run-20261226-reliable-envelope-ack-tests
findings: [finding-2026-12-26-reliable-envelope-ack-mismatch]
---

## Question

Does an ACK for an earlier envelope of a resend release the reliable record, including high RTT, high counter advance, wrap, jumped counter, resend pump cap, keepalive, loss, reordering and a lost chunk, and does a reused envelope release only its current owner?

## Setup

- Source and unit tests only in the worktree; no live client, service or server process touched. Controlled clock, no sleeping.
- `cargo test -j 4 -p everfall-world rep::reliable::tests` on exact HEAD production code, first patch (remember-only history) and final; then `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -j 4 --workspace` from `server/`.

## Result

- Exact HEAD production code with the final tests: 6 failed, 9 passed. Failures: `an_ack_for_the_first_envelope_releases_the_record_after_a_resend`, `an_ack_for_the_first_envelope_releases_after_several_resends`, `every_acknowledged_envelope_releases_a_record_at_high_round_trip_times`, `resend_due_caps_at_four_and_original_acks_release_all`, `keepalive_advances_the_counter_and_keeps_late_ack_history`, `remembered_envelopes_release_across_the_16_bit_wrap`.
- First patch (remember-only 16 envelopes, no window/exclusivity) with the final tests: 2 failed, 13 passed. Failures: `a_reused_envelope_releases_only_the_new_record_and_a_is_still_resent` (got `in_flight==0`, expected 1: ACK 42 released both A and B), and `keep_envelope_ahead_of_jump_prunes_old_history_and_keeps_latest` (got 1, expected 2: old history not pruned).
- Final: all 15 reliable tests pass (109 everfall-world lib tests; workspace 543 tests total, 0 failed), clippy clean, fmt clean.
- Tests added/kept: late ACK after one and five resends; RTT 400/700/1000/1300/2000 ms at first ACK; counterexample (A remembers 42/43, B reuses 42 after production counter advance, ACK 42 releases only B and A is still resent at +900 ms); wrap 0xFFFF to 0; keep_envelope_ahead_of jump; 10 flights with 4-resend pump cap; latest past window; latest older than window forced resend before reuse; keepalive counter advance with late ACK; lost ACK convergence; reordered/duplicate ACKs; multi-chunk with one lost chunk.

## Counterexample reproducibility (first patch)

- From `RepSession::new()`: send and ACK 42 fill records; send A at envelope 42; `resend_due(300)` puts A in 43; send and ACK 65,534 fills (44..65535, 0..41); send B at envelope 42; ACK range 42..=42. First patch releases both (in_flight 0); final releases only B (in_flight 1), `resend_due(900)` still returns A, ACK 43 releases A. HEAD has no remembered history, so it passes this test (stores only A's latest 43), while HEAD fails the six late-ACK tests.

## Not tested

- No live client, no live stuck loading entry, no deliberate packet-loss or delayed-ACK network run; old logs only searched read-only. Incident remains open.

## Independent review measurements (reviewer)

- Reproduced on a temporary copy of exact HEAD production files with the new tests: 6 failed, 8 passed (the review copy omitted the final chunked test).
- Release benchmark on a temporary copy, one peer, synthetic in-flight records: about 4.5 microseconds per send with in-flight growing from 870 to 1,870, and about 36.6 microseconds per four-record resend pump up to 1,870 in flight. Temporary only; not a live measurement.
- No live client has been tested with this fix, and it is not shown to be the cause of the loading screen or of the observer crash.
