---
id: finding-2026-12-27-silence-probe-and-state-bundle-order
date: 2026-12-27
title: Silence probe limits frozen-peer resends; high-water 0x08 bundles can be overtaken under loss
status: current
replaced_by:
evidence: [static-data, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x08, 0x15d]
functions: []
cards: []
runs: [run-20261227-resend-policy-model]
source: analysis of server/crates/everfall-world/src/rep/{reliable.rs,rep.rs,stream.rs}, worldd and deterministic model tests
---

## Question

A: can a silent/frozen peer get fewer useless resends and less piled periodic state without changing no-silence traffic or dropping a reliable record? B: can the 0x08 high-water path discard a lower-sequence spawn, remote create or stop list after loss?

## Ruled out (heap model)

The client's queue without duplicate removal is used only by 0x08 bundles whose head flag (message+0x08) is 0; every 0x08 our server sends has head 1 and takes the high-water path, so today's server cannot block that heap (no heap model code or test kept).

## A. Silence probe (production change)

- Measured by model (controlled clock, active plan/stream with quiet peer activity, then 2.5 s without inbound; baseline exact HEAD vs after A, same test in both):

| metric in the 2.5 s silent stretch | before | after |
| --- | ---: | ---: |
| resends total | 355 | 89 |
| resends after first 500 ms | 269 | 3 |
| resends per second total | 142.0 | 35.6 |
| resends per second after 500 ms | 134.5 | 1.5 |
| state bundle starts total | 10 | 2 |
| state bundle starts after 500 ms | 8 | 0 |
| in-flight growth | 73 | 17 |
| resends on first call after peer speaks | 0 | 4 |

  The real measured freeze was 132-264 resends in 2.46-2.99 s (finding 2026-12-27-remote-return-crashes-dumps); the model shows the same order and about a 4x total reduction in that scenario, with one probe per 300/600/1200 ms step after 500 ms. Total still includes the normal first 500 ms before the threshold.
- Rule: `last_inbound_at_ms` is set on every decrypted inbound datagram; `peer_silent` is true at 500 ms. While silent, `resend_due` sends at most one due record per backoff step (chosen by wrapping age, so the oldest across u32 wrap is first; fresh envelope; resends count still tracks stalls), no reliable record is dropped, and `pump_state_stream` starts no new local/remote state burst (an active burst finishes). Any inbound datagram ends silence at once: every waiting flight becomes due (up to the normal 4 per call) and new state bursts restart on the next tick. `ladder_wait_ms` suppresses stale stream/remote deadlines and returns the next actual probe time while silent, so the driver does not poll at 0 ms. The 10 s silent-peer close is untouched.
- Liveness dependency: no liveness code was added. production worldd closes a peer after 10 s without any inbound UDP datagram (`everfall-net` `SILENCE_LIMIT`); proven at worldd level by `a_silent_udp_peer_is_closed_by_worldd_after_ten_seconds` (10.32 s test), and confirmed with a registered `everfall-sim-client` entry that went silent (closed 10.016 s after its last inbound). Thus the silent pause starts at 500 ms and ends by the 10 s close, always below the client's ~30 s InGame activity timer. Comment at the pause in `stream.rs`; do not raise the 10 s limit without revisiting this.
- Traffic without loss or silence stays byte-identical: existing oracle/post-registration/chunk tests keep exact expectations with a talking-peer test driver (renamed `tick_with_talking_peer`; a quiet empty ACK on every tick because the probe counts any inbound); `active_peer_resends_are_byte_identical_to_the_normal_policy` compares raw resend bytes. The 15 original stream tests that needed the talking driver are listed in the run.
- Wake tests with a journal: after a leave, after a leave plus return, and after a remote gear change during silence all pass: exact ordered stream events (stop before remove; stop/remove/add/returned state), new gear in the wake state, and an ACK range releases every reliable record (nothing lost).
- This is load hygiene, not a proven fix for the crash or loading screen; no live client was run.

## B. High-water 0x08 counter and overtaking risk (no behaviour change)

- Bundles and order on our side: spawn baseline 0x08 uses captured replication sequence 1, 43 chunks at plan offsets 344..512; the plan state rung uses captured sequence 36, 7 chunks at 542..566; both precede periodic floor 0x80 (128), which starts at offset 596. `next_state_seq` (from 0x80) is shared, in creation order, by periodic local state (7 chunks, every 250 ms), owner inventory-change/stop-list 0x08 bundles (stop list 18 chunks, then typed 0xa8), and remote record-90 create/update 0x08 bundles (1 chunk, after typed 0xa4). Local periodic state has priority over pending remote work when both are due; chunks leave 4 ms apart and bursts do not interleave. Typed 0xa4/0xa8 use the expected-sequence queue, not this counter.
- If the client applies each complete 0x08 on arrival by high-water (accept equal or higher, discard lower) and the Carrier does not deliver reliable messages in order, an important bundle that loses a chunk/datagram is resent 300 ms later while the next higher bundle is sent once per 250 ms (before that resend). Model assumptions: 1 ms pump, 4 ms chunk gap, current 300/600/1200 ms backoff and 4-resend cap, independent downlink loss, no added delay/reorder, high-water applied on bundle completion; 200 seeds (spawn) and 200 seeds x 4 phases (create/stop); deterministic; test runs in about 1 s.

| loss | spawn overtaken | remote create overtaken | stop list overtaken |
| --- | ---: | ---: | ---: |
| 1% | 33.50% | 1.12% | 13.87% |
| 5% | 79.00% | 3.12% | 43.00% |
| 20% | 87.00% | 6.62% | 60.87% |

  Model test: `high_water_bundles_can_be_overtaken_by_a_later_bundle_under_loss`; unresolved 0 in all cells. Spawn is highest risk (43 chunks, seq 1 overtaken by plan state 36 or periodic 128); stop list next (18 chunks); remote create low (1 chunk). The real outcome depends on carrier ordering, which another agent is checking; if the Carrier delivers reliable messages in order, overtaking cannot happen.
- Simplest remedy if the client discards: hold later 0x08 bundles (plan state, periodic local, remote) until the earlier spawn/create/stop 0x08 bundle is acknowledged (or repeat its body under a fresh sequence). Not implemented.

## Limits and unknowns

- Measured: source paths, model test outputs and before/after baseline copy; existing traffic tests unchanged; worldd closes a raw silent UDP peer at 10 s, and a registered simulated player that enters and then goes silent closed 10.016 s after its last inbound. Inferred: real client high-water/carrier ordering. Unknown: whether the client discards an overtaken bundle is still unknown; live loading-screen/crash effect; model has no network delay jitter and no carrier ordering; client side still being checked.
