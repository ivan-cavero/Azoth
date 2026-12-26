---
id: finding-2026-12-25-weight-and-fast-slow-dodge-live
date: 2026-12-25
title: Greatsword sheathed and unsheathed weigh the same; Fast/Slow dodges measured live and the other client still sees Normal
status: current
replaced_by:
evidence: [live]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x635]
functions: []
cards: []
runs: [run-20261225-weight-and-fast-slow-dodge]
source: run-20261225-weight-and-fast-slow-dodge
---

## Measured (private client 97f17df3, local worldd 47d9414f, EAC absent, no server change)

- HUD weight, greatsword (A light outfit temporarily weapon1 2hGreatSwordLegionT5, shield -, load
  Ligero 10,0): sheathed (world 11-world-sheathed.png; inventory 10) and unsheathed (left click,
  13-world-unsheathed.png; inventory 16) both show total 86,3/1239,5, load Ligero 10,0 and FIS 713,1
  / ELE 626,6. Equal, as the static +0x0f=0 on all 47 slots expects.
- Fast (A original light outfit, sword+shield): own animation state 6 sequences by direction
  ahead/back/left/right are 4844 / 4821 / 2148 / 2313 (unarmed fast row). At 20 Hz each run is 10
  frames, first-to-last span 422-467 ms (about 0.45-0.5 s); within-state displacement first->last
  frame is 4.031 / 3.737 / 3.760 / 3.579 u; including one boundary frame prev->last 4.329 / 4.012 /
  4.033 / 3.844 u (prev->next 4.733 / 4.371 / 4.418 / 4.192 u).
- Slow (B heavy outfit, 5 Heavy pieces + greatsword): own state 6 sequences ahead/back/left/right
  are 708 / 1858 / 4740 / 4700 (unarmed slow row). 10 frames, span 444-451 ms; first->last
  displacement 2.432 / 2.313 / 2.164 / 2.090 u (prev->last 2.621 / 2.527 / 2.357 / 2.286 u;
  prev->next 2.883 / 2.727 / 2.598 / 2.517 u). Slow travels about 0.60 of Fast in the same frames.
  Live displacement is lower than the static inferred totals (Fast 5.18, Slow 4.29); do not encode
  those static totals as measured.
- Two clients: both in world and saw each other (24/25 screenshots). The other actor's animation
  script in each probe played Normal unarmed sequences 4840 / 4876 / 4037 / 1549 for
  ahead/back/left/right for both A (Fast) and B (Slow), with observed start delay 82-211 ms. So the
  other client still sees the Normal/Media dodge, not the mover's Fast/Slow sequence. Fixed on the
  server and re-measured 2026-12-26: the other client now plays A Fast 4844 and B Slow 708
  ([run](../runs/run-20261226-two-client-load-dodge.md)).
- Mid-dodge class change (A): double-click HeavyHands (slot 2 place 12) -> Media 15,9; double-click
  Coraza de placas heavy chest (slot 1 place 11) -> Pesado 23,4; unequip chest -> Ligero 12,4
  (server journal Accepted). In try4 state 6 Fast seq 4844 began at ms 1798235164976; equip chest
  was accepted at 1798235165364 (388 ms into the 409 ms state 6); all 10 state-6 frames stayed
  4844, and the next dodge at 1798235167791 used Slow 708. Feet were against a wall (dist ~0.04 u)
  but the sequence showed the class was frozen for the roll and updated for the next.
- Stamina cost was not read live here; static finding gives 45/45/50 and pay markers. The animation
  itself is state 6 on the player script with the sequence ids above.

## Inferred

- Fast/Slow duration is about 0.5 s (10 frames at 20 Hz; first-to-last span <0.5 s due to sample
  boundaries); direction order is roughly ahead >= back/left > right within sampling noise.
- The server keeps the class chosen at dodge start (Animator.dodge_load) and adopts a new class on
  the next dodge after an accepted equip/unequip; measured sequence transition agrees.
- bonusEquipLoad still has no non-zero source/config: Outfit::from_inventory calls
  inventory.equip_load(0), captured state is 0. Non-zero only unit-tested (signed int16), not live.

## For the server

- Worn weight is unchanged by unsheathing weapons (greatsword HUD check); keep counting armour +
  shield only.
- Fast/Slow dodge movement must use the class path; live distances are ~4.0 u Fast and ~2.3 u Slow
  (state-6 frames), not the static inferred 5.18/4.29.
- Send the class-specific dodge sequence to other players; currently they receive Normal
  4840/4876/4037/1549 for both Fast and Slow movers.
- Keep freeze load at dodge start; a weight change during the roll applies to the next dodge.

## Not known

- Live Overburdened dodge/jump and exact 13.0/23.0/50.0 boundaries; numeric stamina cost live.
- A matched-moment picture of the remote Fast/Slow roll (remote ids read from the other script
  layer, not from a picture); non-zero bonusEquipLoad source; longer direction-distance sample.
