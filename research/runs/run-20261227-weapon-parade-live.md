---
id: run-20261227-weapon-parade-live
date: 2026-12-27
title: Live 15-weapon parade observed by A with B comparison and input bits
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 6e1b81436c7114d1cf1a26506d2313a086ddabb47eaadb65d2c44da62911efe0
folder: .azoth/logs/runs/run-20261227-weapon-parade-live
findings: [finding-2026-12-28-observer-cast-clock-restarted]
---

## Question

Does each of 15 weapons look right on another player's screen (A observing actor B about 3 m
away side-on, large and lit, one sheet per weapon)? Also the client's own bits and animation
sequence ids for magic light/heavy/right click, musket and blunderbuss light2, flail sheathe,
and whether R reload with a loaded weapon differs from automatic reload after a shot.

## Setup

- Worktree %USERPROFILE%/.local/share/opencode/worktree/b4c77a/weapons (da0a10af + PASS);
  built with CARGO_TARGET_DIR %TEMP%/opencode/target-weapons-live:
  worldd 6e1b81436c7114d1cf1a26506d2313a086ddabb47eaadb65d2c44da62911efe0.
- Fixtures %TEMP%/opencode/parade-live (items.tsv + wardrobe).
  EVERFALL_ITEMS_FILE/WARDROBE_DIR/SEQUENCES_FILE/TERRAIN_DIR as in session script; world
  log showed 34327 items to wear, 1345 weapon animation sequences loaded, no ground warning.
- Actor B real (A fixed observer), A keeps its own gear; B gear only via wardrobe fixture.
  Even actor GUIDs; EAC absent; times UTC. Main worldd restored after the runs.
- Capture: efm capture A / B alternately (~4 Hz pairs); cropped sheets 300 px cells from
  400x400 crops around B to keep figures large. All frames in session-*-frames.csv.
- Session 1 (musket/longsword) was repeated with the fixed method as s1r after the first
  test; s1r has 1.5 s between light attacks, chain at 0/550/1050 ms, B re-centred before
  each action, aim released and wait before R. Remaining sessions s2-s8 used the same script.
  A-only extra pass was not needed and not taken.

## Result

### Pre-check placement
- place-B-from-A-final.png: A (9343.634, 2786.160, 87.475), B (9344.214, 2788.969, 87.527),
  distance 2.87 m, day, feet on ground, correct height, full body visible. No server defect.

### Sessions saved
| Session | Weapons | Frames | Actions | Sheet |
| --- | --- | ---: | ---: | --- |
| s1r | musket, longsword+shield | 302 | 19 | sheet-musket.png, sheet-longsword_shield.png |
| s2 | bow, blunderbuss | 330 | 20 | sheet-bow.png, sheet-blunderbuss.png |
| s3 | fire staff, life staff | 280 | 18 | sheet-fire_staff.png, sheet-life_staff.png |
| s4 | ice gauntlet, void gauntlet | 266 | 18 | sheet-ice_gauntlet.png, sheet-void_gauntlet.png |
| s5 | rapier, flail+shield | 286 | 18 | sheet-rapier.png, sheet-flail_shield.png |
| s6 | hatchet, greatsword | 284 | 18 | sheet-hatchet.png, sheet-greatsword.png |
| s7 | great axe, war hammer | 290 | 18 | sheet-great_axe.png, sheet-war_hammer.png |
| s8 | spear | 148 | 9 | sheet-spear.png |

Per-session inputs: session-<id>-inputs.txt; actions: session-<id>-actions.csv; frames:
session-<id>-frames.csv. s7 was rerun once after its tool timeout (s7-attempt1 marked
interrupted). Every sheet has A crop | B crop pairs with observed offsets (0-140 ms).

### Verdicts, 15 weapons by action
`right` = pose/weapon/effect visible and progressing as expected in at least the A view
(with B view where useful). No `wrong` cell was seen. Confidence is medium-high unless
noted; magic/ranged B self crops are mostly obstructed by own armour/shoulder but A is clear.

| Weapon | draw | light1 | light2 | light3 | chain | heavy | aim/right | shot | reloadR | dodge | sheathe |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| musket | right | right | right | right | right | right | aim right | right | right | right | right |
| longsword+shield | right | right | right | right | right | right | block right | n/a | n/a | right | right |
| bow | right | right | right | right | right | right | aim right | right | right | right | right |
| blunderbuss | right | right | right | right | right | right | aim right | right | right | right | right |
| fire staff | right | right | right | right | right | right | block right | n/a | n/a | right | right |
| life staff | right | right | right | right | right | right | block right | n/a | n/a | right | right |
| ice gauntlet | right | right | right | right | right | right | block right | n/a | n/a | right | right |
| void gauntlet | right | right | right | right | right | right | block right | n/a | n/a | right | right |
| rapier | right | right | right | right | right | right | block right | n/a | n/a | right | right |
| flail+shield | right | right | right | right | right | right | block right | n/a | n/a | right | right |
| hatchet | right | right | right | right | right | right | block right | n/a | n/a | right | right |
| greatsword | right | right | right | right | right | right | block right | n/a | n/a | right | right |
| great axe | right | right | right | right | right | right | block right | n/a | n/a | right | right |
| war hammer | right | right | right | right | right | right | block right | n/a | n/a | right | right |
| spear | right | right | right | right | right | right | block right | n/a | n/a | right | right |

Observations behind the table: musket draw/aim/shot show smoke cloud; blunderbuss lights and
heavy show muzzle smoke (light3/chain clearly); bow shows draw and release; fire staff shows
flame tip and cast arm; life staff green glow; ice gauntlet blue glow; void gauntlet purple
glow; melee lunges move B forward-left visibly and return on sheathe. All sheets were viewed
at full size; A shows the full-body/weapon arc and smoke/glow that B's own over-shoulder
view often hides behind its back/shoulder or shows only partly at the edge. A/B frames were
captured alternately (not simultaneous), paired within 0-140 ms, so no exact animation delay
between the two clients was measured; both views showed the same action in the same row.

### R comparison: loaded R vs automatic reload after a shot
Probe input-timeline on B, musket, V2 private client (probe-R-compare.json):
- Shot at t+0.40 s: Layer1 state 32/seq 73; automatic reload starts at t+1.55 s (1.05 s
  after the shot): state 38 seq **887** for ~0.55 s, then state 38 seq **1715** for ~0.9 s;
  total reload ~1.45 s; returns to idle (Layer1 empty) at t+3.05 s.
- R pressed while loaded at t+4.50 s: R bits **[115,180,188,228,324,378,566]** then [167,196];
  Layer1 stayed idle (no state 38, no 887/1715, no animation change).
- So R with a loaded weapon is different from automatic reload: loaded R is animation-empty
  (likely no-op because loaded); automatic after shot plays 887 + 1715 state 38. R while
  empty was not probed separately.

### Client bits (measured on B)
- Left click primary (light): AttackPressed **168** (bits example [59,168,221,359,408,442,555]);
  AttackHeld **191** when held; release [59,159,567,590]. Same 168/191 used for heavy hold.
- Right click: Block **126** ([126,199,214,286,376,466,471,490,491]); release [183,202,562].
- Sheathe/draw: **428** then next frame [560] for sheathe on this key simulation.
- R reload: **115 = Ability2** plus unknown extra bits 180,188,228,324,378,566; next frame
  167,196 (probe-R / probe-clean). Control unbound t was 138,380,574 then 574.
- Magic light1/2/3 all use the same AttackPressed 168/191; heavy uses 168+191 hold;
  right click uses 126 but maps to block state 36 (or 32/120 only on void).

### Client animation sequence ids (Layer state/seq, measured by input-timeline)
Layer0 is full-body/idle; Layer1 is action. "A→B" means the brief start id then the held id
observed in the same action; all ids are the client's own live sequence table entries.

| Weapon | Layer0 idle | light1/2/3 (L1) | heavy (L1) | right click | sheathe (L1 state43) |
| --- | --- | --- | --- | --- | --- |
| fire staff | 30/917 | 32: 131→3949 (light1, light2); light3 131→3575 | 32: 131→3575 (hold 900 ms; static names 1983/1977 not seen in L1) | 36: 4994→4600; L0 block 30/3980 | 43/2146 |
| life staff | 30/1014 | 32: 933→139 | 32: 933→140 | 36: 4600; L0 block 30/3980 | 43/2030 |
| ice gauntlet | 30/1457 | 32: 3623→103 | 32: 3623→2617 | 36: 4515→2562; L0 block 30/3986 | 43/1590 |
| void gauntlet | 30/1018 | 32: 115→118 | 32: 115→2426 | 32: 120→127 (no state36; L0 1018) | 43/1957 |
| musket | 30/604 | light1/2/3 32/73; light2 = same 73 | shot then 32/73; reload 38: 887→1715 | aim: L0 30/4028, 35: 3543→4248→3526 | 43/3331 |
| blunderbuss | 30/2349 | light1/2/3 32/96; light2 = same 96 | 32/96 then 38/95 | aim: L0 30/4026, 35: 4224→4247→4240 | 43/2842 |
| flail+shield | 30/4069 (draw chain L0 9:3651→460) | L0 9: 460→5041→480 | L0 9: 5041→49 | block 36: 45→47, L0 30/1248 | 43/3338 |

Additional measured notes: musket light1/2/3 state32 73; light2 is not a distinct id from
light1 (same 73, followed by reload state38 887/1715 when a shot needs reload). Blunderbuss
light2 is also the same state32 96; its heavy/reload state38 is 95. Fire staff light1 and
light2 both 131→3949; light3 and the 900 ms heavy both 131→3575 in the observed layer1
(the static heavy names 1983/1977 were not observed on L1). Raw JSON: probe-clean-*.json,
probe-R-compare.json, probe-fire-heavy.json, probe-fi*.json.

### Defects ranked by player notice
1. **B self crop / own-view obstruction (method + view):** in ranged aim/shot and many magic
   rows the B crop around self is filled by close armour shoulder/helmet, hiding the weapon;
   player's third-person own view must see the weapon pose. A view is clear. Medium-high.
2. **A crop edges on melee lunges (method):** combo/heavy lunges move B left/right out of
   the 400 px crop in some rows (rapier/flail/spear/great axe/some shields); a few sampled
   pairs show only part of B. Fix by camera follow/panning; A still shows the swing in most
   cells. Medium.
3. **Dodge popup (view):** on several dodge rows B's own capture has a disappearing panel/UI
   over B's body, hiding the roll in B view; A shows the roll. Low-medium.
4. **R timing was fixed** in s1r (aim released, wait before R); old session1 cells kept in
   folder but superseded. Not a game defect.
5. No server/game wrong animation was found in the 15 weapons; unknown extra R bits remain
   unnamed.

## Not tested

- B comparison of self vs A for musket/longsword/bow/fire staff with efm compare-now (B was
  real, but no compare-now pass was run; side-by-side sheets were A observer | B observer).
- Exact animation delay between A and B clients (alternate captures only, 0-140 ms pairs).
- R pressed with an empty weapon (only R loaded vs automatic after shot compared).
- Observer-side remote animation probe; existing input-timeline reads own layers.
- Fire staff heavy static named ids 1983/1977 (live L1 showed 3575); unnamed ids remain to
  name in records.

NEXT: delayed-handshake short test (1/2/4/6 s, one real client, <=12 entries) then compare-now / observer probe if asked.


## Correction 2026-12-28 (independent picture review)

The "Verdicts, 15 weapons by action" all-right table above is superseded by
`research/runs/run-20261227-weapon-parade-verdicts.md`. Re-reading the original frames and tight
strips shows the sheets' 3-pair sampling omitted transient casts (fire-staff light1 A moves at
+281 ms and is back near rest at +531 ms while B self is still casting at +635 ms). Magic
light1/light2/light3/chain/heavy are marked `wrong` for shortened observer timing; reloadR rows
are `not visible` no-ops (both views rest); the other cells are supported by the frame proof
list in the verdicts record. No session world log was retained (world.log was overwritten at
01:36), so the old sent/seen claims are from action data, not a retained log.

## Correction 2026-12-28 (raw probes read again)

- Fire light3 is **131 -> 3949**, as light1 and light2. In `probe-clean-cf-w1.json` the 131 -> 3575 starts with the 900 ms
  hold at t=4099, after the clicks at 1050 and 2550.
- Musket light2 pressed during the reload plays nothing; the 887 and 1715 seen there belong to the shot before it.
- The worktree and the source of worldd `6e1b8143` are lost. What is left is a git index of 15:01 that day, before the
  magic, bow and blunderbuss rows. Durations and cause: [finding](../findings/2026-12-28-observer-cast-clock-restarted.md).
