---
id: run-20270101-turkey-test13
date: 2027-01-01
title: Changing Vitals health lowers the PAVO bar, dead flag empties it, reset restores it
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: a4e2fac49e789ad9f116cb0f93e9c97a6630a3d2a64dd13d7fd21b5f7a6510aa
folder: .azoth/logs/runs/run-20270101-turkey-test13
findings: [finding-2027-01-01-mob-vitals-name-level]
---

## Question

Does a server-side change of the test creature's health show on the client's PAVO health bar,
does zero health with the Vitals dead flag show as dead, and does reset restore full health and
the origin?

## Setup

- Server: test creature uses Vitals key 5, turkey_11 row, turkey category, level 11, max 100;
  health lives in `everfall_sim::TestCreature`; worldd refreshes the Vitals payload and touches
  its timestamp so the remote view differs. Control command `creature <token> damage N` and
  `efm creature damage N`.
- Client A entered the world and faced the turkey at close range; screenshots under the kit
  folder.
- Sequence: `efm creature damage 20` (80/100), `efm creature damage 80` (0/100 dead), then
  `efm creature reset` (100/100 alive, origin).

## Result

- `damage 20` replied `health 80 max 100 dead 0`; the PAVO bar visibly shrank to about 80%
  (`80-health.png`).
- `damage 80` replied `health 0 max 100 dead 1`; the bar was empty and the name left the bar
  (`dead.png`). The turkey body stayed in place and the client did not crash.
- `reset` replied reset; the turkey returned to the origin with the PAVO name and a full red
  bar (`reset-full.png`).
- No client crash; worldd build SHA matched the kit's `everfall-worldd.sha256`.

## Not tested

- A second client (B) seeing the health change and death live in the same run.
- Death animation: the body did not fall or change pose, only the Vitals dead flag and bar.
- Automatic respawn timer; reset is manual.
- Level badge on the creature row (still not visible on the turkey row).
