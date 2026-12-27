---
id: finding-2026-12-26-reliable-envelope-ack-mismatch
date: 2026-12-26
title: A late ACK for a resent reliable record was ignored; recent envelopes now remember it with a 4096 window
status: current
replaced_by:
evidence: [static-data, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x15d, 0x663, 0x08]
functions: []
cards: [flow.world-entry.rung.level-info]
runs: [run-20261226-reliable-envelope-ack-tests]
source: audit of server/crates/everfall-world/src/rep/reliable.rs, rep.rs and rep/pacing.rs; deterministic tests on HEAD, first patch and final; old world logs read-only in D:\Dev\Azoth\.azoth\logs
---

## Question

Does a resend that overwrites the stored envelope stop an ACK for an earlier envelope of the same reliable record from releasing it, and can a fix do that without an ACK releasing a record through an envelope number later given to another record?

## Measured: HEAD defect and client ACK shape

- Every client `SM_CT_ACKS` payload is decoded by `everfall-wire` in its three measured forms: flags `0x40` continuous range `[last u16][first u16]`, flags `0x80|n` bitmap, and a bare `last`; the 2-byte keepalive `20 06` acknowledges nothing (`server/crates/everfall-wire/src/system.rs`, measured from the 1.460 client on 2026-12-03). Range wrap-around is already covered by `a_continuous_ack_survives_the_sequence_wrap`.
- On HEAD `on_app_data_reported` retained a flight only when `outcome.acked.contains(&flight.envelope)`, and `resend_due` overwrote `flight.envelope` with the new resend envelope each time. An ACK for any earlier envelope of the record therefore did not match.
- Deterministic tests with a controlled clock (no sleeping) in `rep::reliable::tests`, run on exact HEAD production code: 6 of 15 failed:
  - `an_ack_for_the_first_envelope_releases_the_record_after_a_resend` (left `in_flight == 1` after ACK of the first envelope at +310 ms after a +300 ms resend).
  - `an_ack_for_the_first_envelope_releases_after_several_resends`.
  - `every_acknowledged_envelope_releases_a_record_at_high_round_trip_times` (400 ms released at 700 ms; 1300/2000 ms never converged, code arithmetic: RTT at/above the 1200 ms ceiling keeps every ACK one resend behind).
  - `resend_due_caps_at_four_and_original_acks_release_all` (left 10 in flight instead of 0).
  - `keepalive_advances_the_counter_and_keeps_late_ack_history` (left 2 instead of 1).
  - `remembered_envelopes_release_across_the_16_bit_wrap` (left 2 instead of 1).
- The other 9 reliable tests passed on HEAD: `a_reused_envelope_releases_only_the_new_record_and_a_is_still_resent`, `keep_envelope_ahead_of_jump_prunes_old_history_and_keeps_latest`, `latest_envelope_is_kept_past_the_window`, `latest_older_than_window_is_resent_before_reuse`, `lost_acks_converge_when_the_next_envelope_is_acknowledged`, `reordered_and_duplicate_acks_release_only_their_own_record`, `a_chunked_message_converges_when_one_lost_chunk_is_resent`, and the two existing stall-report tests.

## First patch's flaw (remember-only history)

- The first patch remembered the last 16 envelopes per flight with no window and no exclusivity on assignment. Counterexample, now the test `a_reused_envelope_releases_only_the_new_record_and_a_is_still_resent`: 42 acknowledged fills; A sent at envelope 42 and resent at +300 ms in envelope 43; 65,534 acknowledged fills (envelopes 44..65535, 0..41); B sent at recycled envelope 42; ACK 42 released BOTH A and B because A still remembered 42. First-patch result: `in_flight == 0`, expected `1`; it also failed `keep_envelope_ahead_of_jump_prunes_old_history_and_keeps_latest` (got 1, expected 2) because history older than the window was not pruned. The old test expecting both released has been replaced by the counterexample that checks ACK 42 releases only B, leaves A in flight and proves A is still resent at +900 ms before ACK 43 releases it.
- How unlikely: the overlap needs one reliable record to stay in flight while 65,536 envelopes are sent on the same connection. Assuming the periodic state stream (7 chunks per 250 ms = 28/s), heartbeat (1/s) and normal resends, that is about 36-39 minutes (65,536 / 28 to 30); under a heavy backlog with 4 resends per pump it is shorter. Not measured live; inferred arithmetic and deterministic unit test.
- The first patch also did not fail the HEAD late-ACK/high-RTT tests; its failure is only the retirement-history collision and the missing window prune, not the original late-ACK defect.

## Final rule

- Every in-flight record remembers its last 16 sent envelopes in a fixed `[u16; 16]` array with a `u8` count; the newest is always kept as the latest envelope. Non-latest entries further than `ENVELOPE_WINDOW = 4096` (1/16 of 65,536) behind the counter are pruned.
- When any datagram takes envelope N, N is removed from every other flight's history: `send_reliable` and `resend_due` allocate through `allocate_envelope`, which advances past any envelope held as another flight's latest, forgets N from other histories and prunes; the keepalive in `pacing.rs` uses `take_unreliable_envelope` (sharing the V3 answer's envelope with the registration flight as the reference requires, while forgetting other histories); the V3 registration answer uses `set_post_v3_envelope`; `keep_envelope_ahead_of` prunes after a jump. Thus after N is assigned to another record, the old record cannot be released by N.
- If a record's latest envelope is older than 4096, it is still kept; ACK releases it (`latest_envelope_is_kept_past_the_window`). A forced resend before reuse updates latest to the current counter (or uses its own latest if it is the counter) and the old value becomes non-latest and is pruned; `latest_older_than_window_is_resent_before_reuse` proves A at old 0 keeps 0, is resent at 0, B takes 1, and ACK 0 releases only A.
- Old ACK after legitimate reuse cannot be told apart because the ACK carries no generation. Bounded limit: 16 recent envelopes per record, 4096-send window for non-latest entries, 65,536-send full envelope cycle; a reused number is unique among live flights by the assignment rule, but a late ACK for an earlier send of that same number can still release the current owner (documented, not solved).
- Memory is fixed per record (array 16 + count, 34 extra bytes with payload unchanged); no allocation per ACK; work per ACK is at most 16 comparisons per flight per acknowledged envelope; work per send/advance is bounded by in-flight flights times 16 plus the bounded skip loop.

## Tests and controls (2026-12-26)

- Final `cargo test -j 4 -p everfall-world rep::reliable::tests`: 15 passed, 0 failed; workspace `cargo test -j 4 --workspace`: 543 passed, 0 failed; `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings` clean.
- New tests cover late ACK after one and five resends; RTT 400/700/1000/1300/2000 ms (all release at the first ACK); counterexample only B released and A still resent; wrap 0xFFFF to 0; `keep_envelope_ahead_of` jump; 10 records with 4-resend pump cap; latest past the window and forced resend before reuse; keepalive path; lost, duplicate and reordered ACKs; multi-chunk with one lost chunk.
- Test failure lists: HEAD 6 (above); first patch 2 (above). On final all 15 pass.

## Log evidence and incident (read-only D:\Dev\Azoth\.azoth\logs)

- `resent:` appears in older logs (2026-12-23 and 2026-12-25); `reliable stalled:` appears only in 2026-12-26 logs. The 2026-12-25 prologue log peer 27001 ACKed normally until 19:38:36, then range ACKs stopped, first resend at 19:38:37 with 15 in flight, growing to 863; peer 27000 grew to 871. 2026-12-26 `reliable stalled:` logs show the same shape (peer 27000 last ACK range up to 575 at 17:05:36, first stall envelope 1808 at 17:05:45, in_flight 239, no ACK ranges after). `22 reliable record(s) in flight` is a transient start-of-storm level.
- No log shows a fixed subset held while ACKs keep arriving for newer current envelopes. The loading-screen incident remains open in `research/pending/loading-stuck.md`; the logs fit the client stopping ACK ranges, and no evidence shows this server defect caused the loading-screen hang.

## Measured vs inferred vs unknown

- Measured: server code paths, deterministic tests on HEAD/first patch/final, log patterns.
- Inferred: RTT effect arithmetic, likelihood/timing (36-39 min) of first-patch overlap, and that logs fit stopped ACKs rather than late ACKs.
- Unknown/not tested: original 12-25 loading-screen hang not reproduced; no live client run; no deliberate packet-loss/delayed-ACK network run; old log client build not re-measured.
