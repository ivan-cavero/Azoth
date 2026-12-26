---
id: finding-2026-12-25-dodge-sequence-ids
date: 2026-12-25
title: The live sequence table gives 144 Fast and Slow dodge ids, and bonusEquipLoad is a signed int16
status: current
replaced_by:
evidence: [decompile, static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033, 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: []
functions: [0x146086300, 0x14684eb80, 0x146772d80, 0x1467f7da0]
cards: []
runs: [run-20261225-weapon-animations]
source: .azoth/tmp/prioridad/carga-esquivas.md round 2 (static analysis of build 30fe6461 + live table 97f17df3)
---

## Measured

- Mannequin picks the dodge fragment variant by tag count (most required tags present wins, tie by priority);
  the fragment definition key indexes a candidate list in the Slayer script instance; resolver 0x146086300
  returns the sequence table index (sent as id+1). The record also stores CRC32 of the lowercase canonical name
  (FragmentID plus tags). Resolving the Fast/Slow fragment names of the build 30fe6461 .adb files against the
  live 5,059-entry sequence table gives 144 ids (18 weapon contexts x 4 directions x Fast/Slow); examples:
  Fast Ahead unarmed 4844, sword 1997, greatsword 4006; Slow Ahead unarmed 708, sword 4766, blunderbuss 4747.
  The full table is in .azoth/tmp/prioridad/carga-esquivas.md section 2.
- Shield variants need the extra live canonical names (for example dodge_roll_fast_offhand_1h_melee_sword_shield_oh
  = 4808), not the base shield ids; the generator still lacks Fast/Slow and player_offhand.adb.
- bonusEquipLoad is a signed int16 at state+0x17e8 stored sign-extended at Paperdoll+0x2688; base is 500 + bonus.
  A negative value lowers the base and if base is 0 the client gives percent 0 (Fast).
- Weight map +0x25b0 is keyed by slot: +0x0e adds the slot weight always; +0x0f adds only when IsSheathed(slot) is
  0 (0x14684eb80). Which slots carry which flag is deduced (armour/shield +0x0e, weapons +0x0f), so an unsheathed
  weapon may add weight; not measured.

## For the server

Add 8 Fast/Slow sequence cells for the 18 weapon kinds using the table (including extra shield names), pick the
cell by load class at dodge start, keep Overburdened without dodge/jump, and add the signed bonus instead of a
u16. Still measure in live: whether unsheathed weapons count, exact slots/flags, bonus edges and real Fast/Slow
distance and duration.
