---
id: finding-2027-01-02-turkey-death-pose
date: 2027-01-02
title: A creature death pose comes from its ActionList Death action (r_Death); Vitals dead only empties the bar
status: current
replaced_by:
evidence: [static-data, live, inference]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: []
functions: []
cards: [codec.vitals-component-replicated-state, codec.alc-replicated-state]
runs: [run-20270101-turkey-test13, run-20270102-turkey-test14, run-20270102-turkey-test15]
source: turkey.grid, BaseAI_Death.actionlist, critter_controllerdefs.xml, turkey_anims.adb, live turkey vitals tests
---

## Question

What makes the client play the turkey's death pose, and what must the server send for it?

## Answer

The Vitals dead flag is only the over-head state: on test13 it emptied the health bar and removed the
name, while the body stayed standing. The body's death animation belongs to the creature's ActionList
graph, not to Vitals.

### Game files (static data)

- `sharedassets/springboardentitites/characters/prey/cage/turkey/turkey.grid` defines the turkey
  grid. Its `Aliases` include `Death`; the `Death` rule has `To="*" Transition="Never"` and
  `BaseAI_Death.actionlist` maps `ActionName="Death"` to `Alias="Death"`.
- `sharedassets/springboardentitites/characters/baseai/cage/baseai_death.actionlist` has
  `<Action Name="Death" FragmentName="r_Death" ServerStarted="true">` with
  `<IfDead ServerOnly="true"/>` activation, `SetReactionFragment` to
  `BaseAI_DeathTableHarness.actionlist`, `SetCameraLockTargetTargetable` (not targetable while
  dead), `AnimationDrivenMotion` and `AIAssignOrder Order="Despawn"`.
- `animations/mannequin/adb/npc_monster/critter_family/critter_controllerdefs.xml` defines the
  FullBody fragments `r_Death` and `Dead`.
- `animations/mannequin/adb/npc_critter_turkey_anims.adb` gives `r_Death` the animation
  `turkey_death` (with CharacterEvent `Death`/`VOX_Death` and `cFX_npc_Turkey.Death01`) and
  `Dead` the loop `turkey_death_idle`.

Extracted copies are in `.azoth/logs/runs/run-20270102-turkey-test14/`.

### Live

- test13 sent Vitals group 0 with dead=1, health=0; the PAVO bar emptied but the body held its idle
  pose. The ALC layer state we send for the turkey is still the remote-player Slayer pose (idle
  30/1080, moving 25/3049), not the turkey's ActionList/Mannequin death fragment.
- test14 confirmed `efm face` aims from the server place, which can differ from the client's feet;
  aiming a screenshot needs the probe's client feet/camera yaw. Its B screenshots did not show the
  creature in frame, so a second-client observation is still open.
- test15 (`pose3-30-3.png`, `pose3-30-5.png`): a raw ALC full-body state 30 with sequence **3**
  (fragment index of `r_Death` in the turkey FragmentList) collapses the turkey to the ground
  with tail flat; sequence **5** (fragment index of `Dead`) keeps the dead loop. Sequences 0/4/
  1080 with state 30 stay standing. Unknown states were previously rewritten by
  `Pose::checked_action`; a custom slice now carries its raw ActionList pose.

## Server consequence

Vitals dead is necessary for the bar/name, and the pose is the turkey's Mannequin fragment
sequence on the ALC full-body layer: sequence 3 = `r_Death` (one-shot) and sequence 5 = `Dead`
(`turkey_death_idle` loop). `worldd` now sets the dead pose to sequence 3 at zero health, switches
to sequence 5 after 1.2 s, and reset restores the standing pose at the origin. Vitals dead alone
still only drives the bar. A second-client health/death/reset capture remains open.

## Not tested

- Sending the turkey's ActionList death state/sequence live; its numeric state/sequence ids.
- Whether the ALC layer ids are resolved by a creature Slayer script or another ActionList path.
- Automatic respawn timing and its animation; second client seeing health/death/reset live.
