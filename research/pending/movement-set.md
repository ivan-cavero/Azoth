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
| Dodge with a light, a heavy and an overburdened equip load | not started |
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
