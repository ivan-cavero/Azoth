---
id: run-20270102-turkey-test14
date: 2027-01-02
title: Death pose traced to the turkey ActionList Death action; second-client screenshots inconclusive
result: inconclusive
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: a4e2fac49e789ad9f116cb0f93e9c97a6630a3d2a64dd13d7fd21b5f7a6510aa
folder: .azoth/logs/runs/run-20270102-turkey-test14
findings: [finding-2027-01-02-turkey-death-pose]
---

## Question

Which ActionList and animation assets define the turkey death pose, and can client B show the same
health/death/reset bar live?

## Setup

- Extracted `turkey.grid`, `baseai_death.actionlist`, `critter_controllerdefs.xml` and
  `turkey_anims.adb` from the installed client PAKs into the kit folder.
- Live kit A/B with worldd hash a4e2; tried `efm creature reset/damage` and screenshots on B.
- Camera aim was checked with the input-timeline probe, because `efm face` can use a server place
  that differs from the client's feet.

## Result

- The turkey grid maps the Death action to `BaseAI_Death.actionlist` Action `Death` with
  `FragmentName="r_Death"` and server-only `IfDead`; the Mannequin fragments `r_Death` and
  `Dead` play `turkey_death` and `turkey_death_idle`.
- A client A entry screenshot showed the turkey body, but the B captures stored here did not show it
  in frame; the B health/death/reset observation is not confirmed by these screenshots. Vitals dead
  alone did not play the death pose (test13).

## Not tested

- Sending the turkey's ActionList death state; automatic respawn; a clean second-client capture.
