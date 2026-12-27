---
id: run-20261227-resend-policy-model
date: 2026-12-27
title: Silence probe reduces frozen-peer resends; high-water bundle overtaking measured in model
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: stock
server:
folder: .azoth/logs/runs/run-20261227-resend-policy-model
findings: [finding-2026-12-27-silence-probe-and-state-bundle-order]
---

## Question

A: does a 500 ms silence probe cut resends/piled state without changing no-silence traffic or dropping records? B: how often can a later 0x08 high-water bundle overtake spawn/create/stop under loss?

## Setup

- Controlled-clock unit/integration tests only; no live client/service. Before numbers from a temp copy of exact HEAD production code with the same model test; after in the worktree.
- `cargo test -j 4 -p everfall-world`; `cargo test -j 4 -p everfall-worldd --test silence_close`; `cargo test -j 4 --workspace`; `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `tools\blood.ps1 records check`; `tools\blood.ps1 checks all`.

## Result

- A production edits: `rep.rs` inbound timestamp + probe fields; `rep/reliable.rs` SILENCE_AFTER_MS=500, wrap-aware one-probe-per-backoff resend, wake due reset, next silent probe deadline; `rep/stream.rs` pause new state bursts while silent (comment records the 10 s worldd dependency); `rep/pacing.rs` ladder wait while silent. B no production behavior edit.
- A silence model (2.5 s silent stretch): before total resends 355, after 500 ms 269, state starts 10/8, in-flight growth 73, wake first 0; after 89, 3, 2/0, 17, wake first 4. Resends/s total 142.0 -> 35.6; after 500 ms 134.5 -> 1.5. Real measured freeze context: 132-264 resends in 2.46-2.99 s.
- New/changed checks: silence probe cadence/wake, fresh-envelope/no-drop probes, state pause/resume, returned wait (unit + post-registration zero-wait count), wrap-aware oldest probe, byte-identical active resends, worldd silent close 10.32 s (registered sim-client entry then silence closed 10.016 s after its last inbound), wake after leave / leave+return / gear change, model metrics, high-water overtaking model.
- Talking-peer driver: helper renamed `tick_with_talking_peer` (empty `SM_CT_ACKS` via `talking_peer_ack`) and commented why. Fifteen original stream tests failed without it and their drivers now call it (bytes/expectations unchanged): an_actor_that_leaves_is_stopped_alone_even_while_the_observer_walks; an_unacknowledged_record_is_resent_in_a_new_envelope_with_its_own_sequence; local_state_stream_goes_first_and_remote_state_shares_the_counter; pausing_the_player_state_stream_finishes_the_burst_and_resumes_next_variant; queued_remote_actor_sends_record_90_and_client_remove_entry; remote_queue_coalesces_before_sending_and_keeps_a_shared_replication_counter; a_still_remote_actor_keeps_sending_states_on_the_clients_clock; remote_moves_do_not_resend_client_add_entry_and_reentry_registers_again; the_periodic_state_stream_carries_the_seeded_selection_without_a_client_request; resends_wait_for_the_state_burst_to_end; the_periodic_state_stream_rotates_the_four_variants_in_the_reference_order; the_seeded_tracked_selection_reaches_all_four_rotating_bundles; the_heartbeat_never_lands_between_the_chunks_of_a_state_burst; the_local_player_state_stream_repeats_record_one_past_the_plan; time_replies_wait_for_the_state_burst_to_end. Shared stream drivers and `chunk_runs` also use the talking-peer ack; bytes emitted did not change.
- On origin/main `ef7fbf07` the existing sim-client freeze test expected B's leave inside the freeze drain; with remote bursts paused during silence the leave now arrives after wake, so the test accepts the leave after wake while still asserting the final state is absent and B was seen leaving; it passes.
- B model (200 seeds; create/stop x 4 phases; about 1.04 s): overtaken spawn 33.50/79.00/87.00%, create 1.12/3.12/6.62%, stop 13.87/43.00/60.87% at 1/5/20% loss; unresolved 0. Model assumptions in finding; carrier ordering unchecked.
- Final workspace tests: 551 passed, 0 failed; fmt and clippy clean; records check and checks all green.

## Not tested

- No live client, crash, loading screen, packet-loss network run or carrier-ordering measurement; whether the client discards an overtaken bundle is still unknown; B remedy not implemented. Incident stays open.
