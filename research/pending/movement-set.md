---
id: pending-movement-set
title: Finish every way a player can move, for the player and for others
area: movement
priority: next
state: open
blocked_by:
system: movement
sources: [user request 2026-12-24, run-20261224-jump-dodge, run-20261224-movement-set, pending-remote-motion-actions-gaps]
---

Finished when each row below was done by one client and shown by the other, with the right animation, place
and height, in a recorded run.

| Movement | State |
| --- | --- |
| Run, strafe, back away, stop, crouch, jump | done with the two weapons of the spawn |
| All of it with the weapon in the hand | done, but for the landings and the dodge named below |
| Draw and change weapon standing | done, also which weapon is in the hand |
| Draw and change weapon on the run, in a jump, in a dodge | animation done; the weapon in the hand seen on the run and in a dodge, not while it changes |
| Sheathe | done standing; the key does nothing on the run |
| Dodge ahead, back, left, right | done for one equip load only, the `Media` of the spawn |
| Dodge with a light, a heavy and an overburdened equip load | ids of Fast/Slow done; live not measured (see Progress) |
| Diagonal dodge and jump; dodge out of an attack, a guard or a crouch | done |
| Slow walk, lying down, and both in a crouch | done |
| Sprint | none: the run is what the script calls Sprint |
| Fall and climb | in the server and its tests; see the run for what was seen live |
| Weapon keys, dodge, jump, attack and guard from a crouch and lying | done, 98.6 to 99.0 % |
| Hard landing, other climbs (vault, step up), climbs with the second weapon | not measured |
| Swimming and wading | not started: no water was visited |
| Lying down while running | not measured on both clients |

## Notes

- 2026-12-24, `playeractions_dodge.actionlist`: the equip load picks the dodge. `Fast` plays
  `Dodge_Roll_Fast`, `Normal` plays `Dodge_Roll`, `Slow` plays `Dodge_Roll_Slow`, and `Overburdened` cannot
  dodge. Each has its own stamina cost id.
- The spawn wears 19.8. The inventory marks 13.0, 23.0 and 50.0 on its bar and calls it `Media`. That the
  marks are the limits between the loads is inferred.
- Equip load is what the player wears. Encumbrance is the backpack, and stops both jump and dodge.
- Sequences not seen, which take the nearest one: up from a crouch when sheathed; the first weapon's dodge to
  the right; the sheathed jump back right; landings of the first weapon to the sides and back and of the
  second straight back and to the right; falls and climbs with the second weapon.
- A player who backs straight into something low is still taken for one whose camera a wall holds, so others
  see them go on ([camera-distance](camera-distance.md)). Diagonally this is solved.
- The server can now dress a player in a light or a heavy load, one outfit per character
  ([run](../runs/run-20261224-own-outfits.md)). The dodge others see is still the `Media` one.

## Progress (2026-12-25)

- Done (static, build 30fe6461, [finding](../findings/2026-12-25-equip-load-and-dodge-by-load.md)): load is
  weight/base percent with base 500 + bonus; >100 Overburdened, >=46 Slow, >=26 Normal, else Fast. Dodge picks
  Dodge_Roll_Fast/Normal/Slow, costs 45/45/50 stamina, excludes Overburdened (and jump). Times 0.1 s pay, 0.5 s
  CanTransition, 1 s regen delay; translation 1.15/1.28-1.1/1.43.
- Not checked: real distance and duration of Fast and Slow; their sequence ids by weapon/direction; effect of
  bonusEquipLoad non-zero; changing load during a dodge; Overburdened jump live; exact 13.0/23.0/50.0 edges live.
- Rejected: field +4=500 of CAF as duration; finding category on primary vtable (it is on subobject +0x98).
- Next question: exact sequence ids of Dodge_Roll_Fast and Dodge_Roll_Slow per weapon/direction, then measure
  Fast/Slow distance and duration live before changing stance/animation.
- Round 2 (static + live table, [finding](../findings/2026-12-25-dodge-sequence-ids.md)): 144 Fast/Slow ids for
  18 weapons x 4 directions are resolved by CRC32 from .adb names to the live sequence table, with extra shield
  names; bonusEquipLoad is a signed int16; weight map +0x0e always sums and +0x0f only when unsheathed (slots
  deduced). Server needs 8 new cells.
- Not checked: whether unsheathed weapons add weight (greatsword sheathed vs unsheathed), exact slots/flags,
  bonus edges, Fast/Slow distance and duration live.
- Next question: do unsheathed weapons add weight (+0x0f + IsSheathed), and what slots carry +0x0e/+0x0f?
  Live: compare HUD weight with greatsword sheathed/unsheathed, dump slot map +0x25b0, test bonus values and edges.
- Live round 3 was stopped by the user and did not answer: raw files in .azoth/logs/runs/run-20261225-unsheathed-weight
  (client reached in_world, baseline sheathed probe ran). The call-values probe at 0x14684eb80 failed because the
  private copy's bytes differ from the stock build (live e983146704488974 vs file 48896c2410488974), so that
  address must be rechecked on the private client. No weight result was recorded; client A closed and world
  stopped by the director.