---
id: finding-2026-12-27-rejected-claim-anchors-held-position
date: 2026-12-27
title: A refused claim left the validator anchored at the refused point while the simulator held the old position
status: current
replaced_by:
evidence: [static-data, inference]
builds: []
wires: []
functions: []
cards: [sys.movement-authority]
runs: []
source: server/crates/everfall-sim/src/movement.rs and its unit tests; original Python movement.py in git 7bb88942^
---

## What changed

- **Deliberate in the validator**: the Python reference and the Rust port both
  re-anchor `MovementValidator._last`/`last` and the speed window at a refused teleport
  point (commit 537e4146; test `a_teleport_resets_the_speed_window`), so a client that
  really moved is not speed-rejected from its old position on its next claim.
- **Bug in the simulator**: `MovementSimulator::consume` kept its own held position but
  left the validator anchored at the refused claim. A second honest claim at the held
  position was then measured against the refused point.
- Measured before the fix (20 Hz claims, default limits 12 u/s, 50 u teleport, 500 ms
  window):
  - held P, refused F = P + 60 u at 100 ms: an honest claim back at P or at P + 0.1 u at
    150 ms was refused again (violation 2); the following claim at 200 ms was accepted.
    One extra honest claim and 50 ms lost.
  - client staying at F and walking there (F + 0.1 u per 50 ms): every further claim was
    refused (position held at P); the 5th violation froze the stream at 300 ms and the
    20th disconnected at 1050 ms, 19 further refused claims (950 ms after the refusal).
  - others see the held position P in `view_of` while height/pose come from the client's
    body; the actor walks in place at P until the 20th violation removes it.
  - speed abuse: refused speed claim F = P + 20 u at 400 ms, then P + 1 u at 450 ms was
    accepted as `moved=1` (20 u/s from held P) because the window was measured against F
    and the older P sample; P + 0.7 u (14 u/s) was also accepted.
- **Fix**: after any refused claim the simulator calls `MovementValidator::anchor(before,
  at_ms)` with the server-held position P **and the refusal timestamp**. The standalone
  validator still re-anchors at a refused teleport point as tested; accepted claims are
  unchanged, so existing recorded movement tests and all normal decisions are identical.
- Tests added in `everfall-sim/src/movement.rs` with the fix:
  `honest_claim_at_held_position_accepts_immediately_after_a_refused_teleport`,
  `honest_walk_from_held_position_accepts_immediately_after_a_refused_teleport`,
  `refused_claim_does_not_skip_small_steps_towards_the_refused_point`,
  `refused_claim_does_not_let_the_next_claim_beat_the_speed_limit`,
  `speed_clock_after_refusal_starts_at_the_refusal_not_earlier`, and
  `a_client_walking_at_the_refused_point_is_refused_until_disconnect`. FIVE of these
  six tests failed on the original code: the two immediate-recovery tests, the small-steps
  test, the speed-limit test, and the speed-clock test. The refused-point walk test
  passed before the fix and documents the measured refusal/freeze/disconnect timeline.
- **Review follow-up: exact-limit f32 rounding.** The anchor leaves a one-sample speed
  window, so a runner at exactly 12 u/s whose f32 positions measure 12.00000047 u/s was
  refused forever after a refusal (reviewer measured 0 accepted in 10 s; on the original
  code 195). The speed comparison now allows only f32 coordinate rounding:
  each endpoint coordinate is within half its local f32 spacing, so the measured f32
  distance can differ from the true step by at most the per-axis spacing sums:
  `f32_distance_uncertainty = hypot(0.5*(spacing(a.x)+spacing(b.x)),
  0.5*(spacing(a.y)+spacing(b.y)))`. Near (9343, 2786), x spacing is 2^-10 u and y
  spacing is 2^-12 u, so the bound is hypot(2^-10, 2^-12) = 0.0010066 u (a 3600-direction
  scan at (9343, 2786) measured max 0.000498 u; at (9341.434, 2790.1025) max 0.000880 u).
  The allowed speed is `max_speed + uncertainty / span`, i.e. relative tolerance
  `uncertainty / (max_speed * span)`: at 20 Hz (50 ms) near (9343, 2786) it allows at
  most 0.02013 u/s extra (0.168%); over the 500 ms window 0.002013 u/s extra (0.0168%).
  Near the origin within 120 u the 50 ms bound is 0.00022 u/s extra. Tests:
  `a_runner_at_twelve_units_per_second_is_accepted_for_ten_seconds` (origin and
  (9343, 2786), 8 directions, 200 claims, with and without a refusal);
  `a_runner_at_twelve_and_a_half_is_refused` (both starts, 5 directions, both refusal
  cases); `alternating_refusals_and_steps_cannot_beat_the_speed_limit` (ten
  refusal/step cycles stay at 6 u/s net, below 12).
- **Review follow-up: timestamp order.** `PeerMovement::observe_input` drops any
  claim whose timestamp is not strictly newer, and `everfall-world` tests cover equal
  (existing `non_monotonic_timestamps_are_dropped_before_the_simulator`) and earlier
  (`an_earlier_timestamp_is_dropped_before_the_simulator`). Production's driver stamps
  claims with monotonic `elapsed_ms(start)`, so no path lets an earlier timestamp reach
  the simulator. `MovementSimulator::consume` itself still accepts equal or earlier
  timestamps without a speed check (up to 50 u per claim); it is unchanged and has no
  production caller bypassing PeerMovement.

## Unknown / not tested

- No live client, correction message, or other-player visual test; the observer description
  is from `view_of` and the correction policy.
- The limits (12 u/s, 50 u, 500 ms) were not changed.
