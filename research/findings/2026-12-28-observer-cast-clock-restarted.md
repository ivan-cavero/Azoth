---
id: finding-2026-12-28-observer-cast-clock-restarted
date: 2026-12-28
title: The other client held every cast, shot and reload in its first 0.14 s because the server began the sequence again each step
status: current
replaced_by:
evidence: [live, inference]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x635, 0x8]
functions: []
cards: [codec.alc-replicated-state, msg.action-list-receive-input-from-client]
runs: [run-20261225-weapon-animations, run-20261226-ranged-live, run-20261227-weapon-parade-live, run-20261227-weapon-parade-verdicts]
source: offline reading of existing input-timeline probes on 2026-12-28; no client or server ran
---

## Question

Why does an observer see fire staff, life staff, ice gauntlet and void gauntlet casts end about
0.3 s after they start, while the caster holds them for more than a second?

## Setup

Read again, with no client running: the `probe-*.json` of the parade (17 with layers, attacking client only),
`r1` to `r5` of `run-20261225-weapon-animations`, and `live2-B-sees-musket.json` of
`run-20261226-ranged-live`, the one probe that holds the **observer's** layers during an action. A probe
samples every 50 ms, so each duration below is a count of samples and is good to one sample.

## Cause

Measured on the observer (server `e9ed8cf2`, 2026-12-26). Second column: how long the server kept the sequence.
Third: the time of the sequence in the observer's client.

| Layer, state:sequence | Kept | Clock on the observer |
| --- | ---: | --- |
| 1, 35:4248 aim | 0.80 s | stays between 0.04 and 0.14 s |
| 1, 35:1534 aimed shot | 0.30 s | stays between 0.04 and 0.14 s |
| 1, 38:887 reload | 0.70 s | stays between 0.04 and 0.14 s |
| 1, 38:1715 reload | 0.90 s | stays between 0.04 and 0.14 s |
| 1, 32:73 shot (`live-A-sees-musket`) | 1.20 s | stays between 0.04 and 0.14 s |
| 2, 45:405 aim pose | 1.80 s | 0.14 to 1.89 s, as it should |
| 1, 43:3172 draw | 0.85 s | 0.14 to 0.67 s, as it should |

`Animator::step` called `upper_body.play(..)` on every step while an action was active, and `play` sets the
time the sequence began to now (`server/crates/everfall-world/src/animation.rs:232`, in commit `ae26ec4e`). The
aim pose kept its time, so it played. A test on that commit fails with a start of 2150 ms where 2100 is right.

Second cause: the recovered source has no row for any magic weapon, so it shows no cast at all.

**Not proven for the build of the parade.** That build (worldd `6e1b8143`) had magic rows, and its source is lost.
The record says it sent two phases of 100 ms. The pictures agree with that (movement at +281 to 320 ms, rest by +531 to
650 ms), and the same restart was probably in it. Neither can be checked now.

## Measured durations

Milliseconds, the owner's client. "Ends" is a sequence that ended by itself; ×n is how often it was seen. Every
repeat gave the same count of samples.

| Weapon | Windup, light | Light cast ends | Next cast of a chain | Windup, heavy | Heavy ends | Guard cuts the heavy |
| --- | --- | --- | --- | --- | --- | --- |
| fire staff | 131: 50 to 100 ×4 | 3949: 1200 ×3 | 950 ×3 | 131: 650 ×3 | 3575: 1100 ×2 | 900 ×1 |
| life staff | 933: 50 to 100 ×8 | 139: 1200 ×5 | 950 ×4 | 933: 650 ×3 | 140: 1250 ×2 | 900 ×1 |
| ice gauntlet | 3623: 50 to 100 ×5 | 103: 1350 ×5 | 900 ×3 | 3623: 650 ×2 | 2617: 1050 ×1 | 800 ×1 |
| void gauntlet | 115: 50 to 100 ×4 | 118: over 1450; 119: 1700 ×1 | 900 ×3 | 115: 650 ×3 | 2426: 1650 ×1 | 800 ×1 (its right button) |

- The windup lasts while the button is down. Up before 650 ms is a light cast, also when the client reports
  `AttackHeld` for one step. At 650 ms it is the heavy one.
- A press 400 ms or more into a cast chains the next one. With the button up it follows without a windup; with
  the button down it draws back again. A press 50 ms in does nothing.
- The second void cast of a chain is 119. After a cast that was not chained in time it is 118 again.
- The right button of the void gauntlet is no guard: 32:120 while held (300 and 1300), then 32:127 for 1350 ×2.
- A third click about 1.5 s after the second plays the same cast as the first, for all four. The parade record gives fire
  light3 as 131 -> 3575, but that one followed the 900 ms hold; the three clicks before it all played 3949. Those clicks
  were no chain, so this says nothing about the third cast of a chain.

| Ranged | Shot from the hip | Aim pose of that shot | Reload | Aim: ready, held, lower |
| --- | --- | --- | --- | --- |
| musket | 73: 1100 ×6 | 415: from 100 to 1100 | 887: 600 ×6, then 1715: 900 ×5 | 3543: 250 ×4, 4248, 3526: 1000 ×3 |
| blunderbuss | 96: 900 ×5; the second one 800 ×4 | 415: all of it | after the second shot, 95: 600 ×3 | 4224: 150 ×2, 4247, 4240: 100 ×2 |
| bow | 4719: 1600 ×2, chained at 950 ×1 | 4169: from 50 to 950 | none | 2224: 400, 3301, 2957: 800, ×1 each |

- The musket's shot, reload and total agree with the server's older numbers. The reload starts 1100 ms after the shot;
  887 lasts 600, not 550.
- A press during a musket or blunderbuss shot, or during the musket's reload, does nothing. The server used to shoot again.
- Aiming cuts 1715 but not 95. A button still down when the weapon is up shoots (35:1534, 300 ms).
- The body stops aiming 100 ms after the button is up, or as an aimed shot ends.
- In every one of these the body (layer 0) keeps its idle. `9:488` is `attack_primary_strike3`, the bare-handed punch
  that the files give to a weapon without a swing, and 9:468 is not played either. The server is right to send neither.

State instances: the client starts state 32 again for the cast after a windup and for each cast of a chain
(`slayerStateIdStarted` moves). 887 to 1715, ready to aim to shot to lower, and 120 to 127 stay in one.

## Melee

Its sequences keep their time, so it does not have this fault. One difference is left as it was: the owner's client
begins state 9 again for a swing after its windup, and the server does not, so the observer keeps the older start.

## What the server does now

`animation/action.rs` has these rows and an action keeps the time it began. It sends only fields the card
`codec.alc-replicated-state` names: state, state started, sequence and time of layers 0 to 2.

## Not tested

- **No live client has shown this fix.** It rests on tests that replay the buttons above.
- No probe of an observer exists for a magic weapon.

## Not measured, and what the server does there

| Case | Now |
| --- | --- |
| Natural end of void 118 | 1450, the longest seen |
| A press between 50 and 400 ms into a cast (50 and 500 for the bow) | ignored |
| The third cast of a chain with fire, life or ice | the same cast again |
| The third cast of a chain with void | starts over at 118 |
| Aimed shot of the bow, and how long 35:93 of the blunderbuss lasts | the shot from the hip |
| Guard during a light cast | at once |
| Dodge, sheathe or another weapon during a cast | ends it at once; the moment the client allows it is unknown |
| Dodge during a shot or a reload | it goes on afterwards |
| A press during a heavy cast or the void channel | ignored |
| Walking pace with the void channel | that of an ordinary walk |
| Ready of a blunderbuss that aimed during its reload | 150; the one seen took 300 |
| First click with a staff, gauntlet or gun put away | a bare-handed punch, as before |
| Reload with R before the weapon is empty | not seen, so the count of the blunderbuss can be one off |
| Another weapon, or none, after a shot and before its reload | the count starts again: a blunderbuss that shot once shoots twice more, and a musket that shot comes back loaded, without a reload |
| A click while the weapon is still being drawn | ignored ([draw times](2026-12-28-draw-and-sheathe-times.md)) |
