---
id: finding-2026-12-31-movement-kit-live-rules
date: 2026-12-31
title: Owner rules seen live in the movement kit: walking leaves the spear swing before the chain, charged heavy c2 is heavy_1, dodge recovery skips RunStart, and aiming while moving uses the walk pose
status: current
replaced_by:
evidence: [live]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x635, 0x8]
functions: []
cards: [msg.action-list-receive-input-from-client, codec.alc-replicated-state]
runs: [run-20261231-movement-live, run-20261231-movement-fix, run-20261231-movement-fix2, run-20261231-movement-fix3]
source: recorded live two-client movement-kit scenes on 2026-12-31; server fixes and replay/unit tests
---

## Question

Which owner rules were still missing after the 2026-12-31 movement-kit run, and what changed in
the server so the watcher plays them?

## Answer

- **Walking leaves a spear light swing before the next chain attack.** With forward held, owner
  spear strike_1 gives way at 900 ms to run_start 25:2089 (then run_stop 26:3246), while the
  server still started a queued chain strike 9:4293 at 850 ms. Check walking before the chain
  in `next_strike`; the server now also leaves at the walk time and follows the owner's run.
- **The second charged heavy uses the C2 clip.** `heavy_1` is `Attack_Heavy_Charged_C2`, not
  `Attack_Heavy_Charged` (the generator copied heavy_0's fragment). Great axe heavy_1 is 2991,
  greatsword 4416, hatchet 587 in the regenerated table; live great-axe heavy_1 9:2991 now
  matches (was 9:1335).
- **After a dodge the owner has a ~300 ms recovery idle** (`30:3872`, stand-from-crouch; server
  idle 30:1080 is equivalent for the check). A run key inside it starts `25:3049` run directly
  instead of run_start 25:2793. The server remembers when the dodge ended and enters Run (not
  RunStart) from Idle within `DODGE_RECOVERY_MS = 300` (was 250, which missed the 301 ms event).
- **Aiming while starting to run uses the walking AimPose.** On the first moving step while
  aiming, the owner keeps body state 25 (run_start) but AimPose plays the walking pose 406
  instead of the standing aim pose 407. The server applies `walk_pose` for Strafe and
  RunStart, while only Strafe replaces the body sequence with the walk cell.

## Server consequence

`server/crates/everfall-world/src/animation.rs` (`next_strike`, recovery field,
`walk_pose` filter), `animation_tests.rs` (three tests), `reverse/everfall-pak/src/weaponanims.rs`
(`heavy_1` fragment C2). Live: spear-lunge 0.01 m final / 0.40 worst, no PHANTOM/NEVERSHOWN;
greataxe-lunge 0.18/0.25 clean; blunderbuss-aim clean; bow-armed 0.45 clean; bow-rolls clean
animations (place worst 0.77 due a test-spot obstacle on one dodge ahead).

## Not tested

- Other weapons' heavy_1 sequences after the table change (names and table regenerated; only
  great axe live).
- Full-size pictures and the other seven movement-kit scenes on the final build.
