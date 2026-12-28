---
id: finding-2026-12-27-weapon-action-path
date: 2026-12-27
title: One weapon action path carries the measured musket aim/shoot/reload and keeps sword+shield actions; other weapon rows wait for the contract
status: corrected
replaced_by:
evidence: [static-data, inference]
builds: []
wires: [0x635, 0x8]
functions: []
cards: [msg.action-list-receive-input-from-client]
runs: [run-20261226-ranged-live, run-20261226-musket-pictures]
source: e0d8c631 brought onto origin/main da0a10af; source and tests in this worktree; no live client
---

## Musket: measured from the existing logs

- The owner and observer played the musket on three layers in run-20261226-ranged-live:
  aim idle 30:4028, upper aim 35:4248, AimPose 45:405; aimed shot 35:1534 for
  about 300 ms with 45:405; automatic reload 38:887 about 600 ms then 38:1715
  about 900 ms; hipfire 32:73 with 45:415 was seen in the earlier timeline. The
  server now reproduces these numbers.
- Input bits proven: right mouse is Block bit 126 (aim for ranged, block for
  melee; static actionlists also call it aim_draw), attack is AttackPressed 168
  and AttackHeld 191. The R reload bit is still unnamed (candidate bits only), so
  the server starts reload by its own timer after a shot, not from a declared R
  press. The shot claim list 2, ammo, ray and damage are still unparsed.

## What the server does with input and what an observer gets

- Aim: while a musket is drawn, Block held makes action state Aim; full body
  switches to the aim idle, upper body to aim ready, and layer 2 AimPose to 405.
  Releasing it returns to ordinary arms Free. Aim while moving keeps the motion
  full body but action upper/aim; draw/inventory arms suppress the override.
- Shoot: AttackPressed starts Shoot; with Aim held it plays 35:1534 for 300 ms,
  otherwise 32:73 for 1100 ms; layer 2 is 45:405 or 45:415. After the shot timer
  the reload timer starts automatically: 38:887 for 600 ms then 38:1715 for
  900 ms, total 1500 ms. If Aim is still held, layer 2 stays 405 during reload.
- Edges: releasing aim during an aimed shot does not cancel the aimed clip;
  AttackPressed during reload clears reload and starts a new shot; changing or
  sheathing the weapon resets shot, reload and aim. These are the current model,
  not separately measured transitions.
- Observer: every remote state carries full body, upper body and layer 2
  (AimPose) with the state-began index and sequence seconds; none is invented
  when idle (captured empty aim layer). A late observer receives the current
  layer and progress. States are reliable record 90; periodic 250 ms refresh and
  the silence probe (paused during peer silence, latest pose on wake) may skip a
  short intermediate clip under loss or silence; a lost reliable state is
  resent by REP. These are code paths, not a loss run.

## Guessed or still absent

- Exact ready/lower aim transitions, moving while aiming, shot-during-reload
  cancellation and exact reload timing on a slow or loaded client are not
  measured. The 1100 ms hipfire and 300/600/900 ms clips come from a few live
  frames. Reload R input is not modelled. Musket pictures were inconclusive
  (smoke hid the observer's shot/reload; reload row not judged); the shared
  character crash cause is unrelated but pictures still are not a match.
- fire staff right button logged Guard (state 36), not Aim; magic weapons have no
  load ammo/reload.

## General structure, guard and simulator

- animation/action.rs is the single action path: one ActionInput reads bits
  126/168/191; ActionId names Block, LightAttack, HeavyAttack, Aim, Shoot,
  Reload; ActionData holds per-weapon data. Explicit measured rows today are
  SwordShield (Block/Light/Heavy through the existing motion/arms tables) and
  Musket (all ids and durations above). MELEE and PENDING_RANGED are fallbacks
  for rows the contract has not filled; Bow/Blunderbuss/FireStaff have no
  guessed row.
- Guard: an unsupported action id or invalid clip falls back to neutral
  (upper Free state 44, aim None) and increments Actions::invalid_count;
  Pose::checked_action does the same at the observer boundary, counted in
  RepSession::invalid_action_poses and logged by worldd as
  remote-actor invalid-action.
- Simulator: --actions accepts comma-separated light, heavy, block, aim, shoot,
  reload and idle, optional :MS, and + chords (for aim+shoot); it emits the
  measured bits only: AttackPressed on the first frame, AttackHeld while heavy,
  Block while held; reload is a no-button wait for the automatic reload because
  R is unproven. Empty script keeps idle/walk bytes and timing unchanged.

## Still waits for the everfall-internals contract

- Per-weapon rows for all WeaponKind, action ids and input bits (especially R),
  and whether the server can relay the client's declared action instead of
  animating from data. Contract-dependent rows replace MELEE/PENDING_RANGED;
  do not add more guessed sequence ids or durations first. A live two-client
  picture run with the real client watching the simulator doing these actions is
  still needed (musket pictures and bow/blunderbuss live rows remain open).

## Correction

2026-12-28, [observer cast clock](2026-12-28-observer-cast-clock-restarted.md): the musket's numbers hold, but its clips
were begun again on every step, so the other client never played past 0.14 s. A press during a shot or a reload does
nothing in the owner's client; the server no longer shoots again. Aim starts with 250 ms of 3543. Magic weapons, blunderbuss and
bow now have rows, and `Actions::invalid_count` is gone: `Pose::checked_action` alone guards what is sent.
