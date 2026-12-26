---
id: run-20261225-weight-and-fast-slow-dodge
date: 2026-12-25
title: HUD weight with greatsword sheathed/unsheathed and live Fast/Slow dodges (distance, duration, sequence ids, remote and mid-roll)
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 47d9414f56e61f4022f4fad5a931d3b68c6deb6dcc98b83d7b784ae6733e297e
folder: .azoth/logs/runs/run-20261225-weight-and-fast-slow-dodge
findings: [finding-2026-12-25-weight-and-fast-slow-dodge-live]
---

## Question

1. Does HUD/weight change with a greatsword sheathed vs unsheathed? 2. Live Fast (light) and Slow
(heavy) dodge: distance, duration, sequence ids per direction, visible animation/cost, and what the
other client sees. 3. If possible, change load class mid-dodge and test bonusEquipLoad != 0.

## Setup

- D:\Dev\Azoth, private client 97f17df3..., local Rust gateway 04123cab... and worldd 47d9414f...,
  Caddy; EFM_AGENT=movement-live. EAC absent before/after and before every Frida probe.
- Services started with efm services start (gateway 19116, world 5916, caddy 3848); all stopped after.
- Task 1: A light outfit (.azoth/wardrobe/Azoth_Dev.txt) temporarily backed up and set
  weapon1 2hGreatSwordLegionT5, weapon2 2hMusket_Tanglevine, shield - for the greatsword test; original
  restored afterwards (62-wardrobe-restore.txt True). Clicks: Tab inventory, left click unsheathe, Tab.
- Task 2: clients A (light, Azoth_Dev.txt original) and B (heavy, Azoth_Dev_2.txt) entered together;
  both saw each other. Probes input-timeline on A and B (40 s, 813 frames each, 31-timeline-A/B.json)
  while A then B dodged W/S/A/D with direction held ~1.3 s and shift 80 ms; metrics in
  32-dodge-metrics.json.
- Task 3: A alone after restart; inventory double-clicks/equips and input-timeline probe
  (49/51/52/54 timelines; 54-midroll-metrics.json). EAC absent (49-eac.txt). No server code changed.
- Full artifacts: .azoth/logs/runs/run-20261225-weight-and-fast-slow-dodge/ (screenshots 10-54,
  31/49/51/52/54 timelines, 32/49/54 metrics, Game.log copies, 61-worldlog-narrative.txt, actions.txt).

## Result

- Task 1 measured: greatsword sheathed (11) and unsheathed (13) both HUD total 86,3/1239,5, load
  Ligero 10,0, FIS 713,1 ELE 626,6 (inventory 10 vs 16). Equal; temporary wardrobe restored.
- Task 2 Fast (A light): ahead/back/left/right seq 4844/4821/2148/2313; 10 frames each, span
  422-467 ms; first->last displacement 4.031/3.737/3.760/3.579 u (prev->last 4.329/4.012/4.033/
  3.844 u). Slow (B heavy): ahead/back/left/right seq 708/1858/4740/4700; 10 frames, span 444-451
  ms; displacement 2.432/2.313/2.164/2.090 u (prev->last 2.621/2.527/2.357/2.286 u). Animation is
  state 6 sequence on the player script; no numeric stamina read (static cost 45/45/50).
- Remote: both clients' probes recorded the other actor's animation script; it used Normal
  4840/4876/4037/1549 for ahead/back/left/right for both movers (start delay 82-211 ms). Both saw
  each other in 24/25 screenshots.
- Task 3: equipping heavy hands -> Media 15,9 and heavy chest -> Pesado 23,4 (inventory logs
  Accepted); unequipping chest -> Ligero 12,4. Mid-roll: Fast dodge state 6 seq 4844 began
  1798235164976; chest equip Accepted 1798235165364 (388 ms into 409 ms state 6); state 6 stayed
  4844; next dodge 1798235167791 used Slow 708. Feet were against a wall (~0.04 u). bonusEquipLoad
  source is still 0 (Outfit::from_inventory passes 0), not live tested non-zero.
- Note: after ~20 min idle both clients returned to the menu by themselves (known); the first
  re-entry attempt gave "tiempo de espera de aparición" popup for both and efm restart A recovered.
  Client B was closed before task 3; A closed after.

## Not tested

- Overburdened dodge/jump and exact 13.0/23.0/50.0 boundary weights live; numeric stamina cost live.
- bonusEquipLoad != 0 live (no config/source); matched-moment picture of remote Fast/Slow roll.
- Longer clean dodge distances without a wall (task 3 feet) and more than one sample per direction.
