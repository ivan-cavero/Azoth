---
id: finding-2026-12-25-panel-armour
date: 2026-12-25
title: Leads on how the paperdoll panel computes physical and elemental armour
status: current
replaced_by:
evidence: [decompile, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x8]
functions: [0x145bc3230, 0x145bc1310, 0x145bc3230, 0x14363de20, 0x1443ab200, 0x14449a700, 0x1444b1050, 0x1444b5570, 0x144f418b0, 0x1446e97e0, 0x14473e530]
cards: [codec.worn-item]
runs: [run-20261225-change-gear]
source: zword decompile of stock 30fe6461 on 2026-12-25; run-20261225-change-gear observations
---

## Answer (measured live 2026-12-25, run-20261225-shield-and-bag)

**The panel adds up the worn pieces, but takes pieces whose instance ids are nearly equal for one.** Our server gave the
five plate pieces ids that differed only in the last byte. The panel showed one piece (377.4), and 0 when any piece
came off. With ids that differ in every part it shows 1887.2, the sum of 283.1 + 660.6 + 283.1 + 377.4 + 283.1, and
1604.1 without the helmet. Different gear scores and perks with the old ids changed nothing, so the guess below that the
key is made of those fields is wrong. Physical is 1.05 times elemental.

Inferred: the client keeps the pieces in a map by part of the id, or by a weak hash of it. The code was not found.

For the server: every item needs an instance id that is random in all its bytes.

The rest of this file is the analysis from before that test.

## Question and observation

Which fields of a worn item in the Paperdoll full-item record enter the client's physical/elemental armour value, and what gives 0?

Observed in run-20261225-change-gear (two clients, private server):
- A equips a plate chest from its backpack (four chosen perks) while playing: the panel rises by 456; later puts on one plate piece with gear score 600 (per the run note).
- B wears five plate pieces loaded from the server wardrobe text file before entry: B's panel shows 0 physical and 0 elemental armour.

## Measured leads (code, build 30fe6461)

- The client's item stat keys are strings: `PhysicalArmorRating` (0x148462848), `ElementalArmorRating` (0x148462860), `PhysicalArmorRatingOverride` (0x1484505b8), `ElementalArmorRatingOverride` (0x1484505d8), `PhysicalArmorRatingModifier` (0x148346e78), `ElementalArmorRatingModifier` (0x148346e98), `PhysicalArmorRatingSetScaleFactor` / `ElementalArmorRatingSetScaleFactor` (0x1484634b8/0x1484634d8), and the display/aggregate keys `PhysicalArmor` (0x14833e7f8), `ElementalArmor` (0x14833e828), `PhysicalArmorMaxHealthMod` (0x14833e808).
- 0x145bc3230 parses a stat row (data table row reached from a name pointer in rdx): reads `GearScore`, `BaseDamage`, `BaseMaxHealth`, `InitialHealth`, `PhysicalArmorRating`, `ElementalArmorRating`, `LootGSBonus`, `LootGSBonusChance`, `ContainerLootGSFloor`, `AILootGSCeiling`. Shows armour ratings are data-table columns keyed by these exact strings, not fields of the wire record.
- 0x145bc1310 (large evaluator, 258 calls) reads overrides `GearScoreOverride` (0x148450588), `BaseDamageOverride`, `PhysicalArmorRatingOverride`, `ElementalArmorRatingOverride` and builds a big stat/descriptor struct (offsets up to 0x2e8); the override values are stored at rcx+0x2c8 / rcx+0x2cc. It also reads `GearScore` and many stat keys; not yet fully traced.
- 0x14363de20 registers a struct whose fields include `m_encumbranceModifier` (0x320), `m_equipLoadModifier` (0x324), `m_physicalArmorRating` (0x328, string 0x148206ee8), `m_elementalArmorRating` (0x32c), `m_inventorySlots` (0x330), `m_healthModifier` (0x334), `m_damageModifier` (0x338); confirms the item/armour stat schema has separate physical and elemental rating fields.
- UI providers referencing `PhysicalArmor`/`ElementalArmor`: 0x1443ab200 (large condition/attribute builder), 0x14449a700 and 0x1444b1050 (parse stat strings from a dataset into attribute entries; 0x1444b1050 compares "PhysicalArmor"/"ElementalArmor" and parses the string as a number, then calls 0x144495110 with "Elemental" or physical), 0x1444b5570 (reads dataset keys PhysicalArmor/ElementalArmor into floats).
- Item binding registry 0x144f418b0 references `GetArmorAttributes` twice (0x144f45c3d, 0x144f4710a); `UiArmorAttributes` is referenced by 0x144d617e0, 0x14557e260, 0x145947be0, 0x145a314fe (two sites), 0x145a4fae0.
- Armor data tables: `ArmorItemDefinitions` (0x148206d98) is referenced by 0x14363a180, 0x1444371d0, 0x1446e97e0, 0x144727b50, 0x144760b90, 0x1446e9882; `ArmorItemDataManager` (0x1483457a0) by 0x1446e97e0/0x14473e530.
- Server side (read-only): wardrobe default gear_score is the item table's max_gear_score; default.txt has B's five Heavy*_PlateDropT5 worn and A's HeavyChest_PlateDropT5 in the bag with four chosen perks; the server sends gear_score and perks in the worn record, and the item number per table (with the known +5 shift question from finding-2026-12-24-item-and-perk-numbers).

## Hypotheses for B = 0 and A = +456 (not yet separated)

1. **Item number / definition lookup**: the server's item number for B's worn pieces resolves to a row with physical/elemental ratings 0 (wrong table/number, or the build's +5 shift) while A's chest (or newly created item) resolves to a real armour row. Test: compare the sent item numbers of B's pieces against server-items.tsv rows and the +5 shift; inspect the row columns.
2. **Gear score**: armour rating may be scaled by the record's gear score (v2) or a threshold; B's worn pieces may carry a different gear score than A's 600. Test: give B's plate explicit gear_score 600 in the text file and compare.
3. **Perks**: A's chest has four chosen perks (including Attribute lines) while B's comes from the item table's default perks; a perk or the perk-number conversion may gate or add armour (candidate Attribute/armour perks). Test: wear A's four-perk chest on B at spawn, and B's plain chest on A mid-session.
4. **Spawn vs change event**: the panel may only recompute armour on a paperdoll change event (equip/apply of a state record with a new change number), so items already worn at entry (B) may never trigger the recompute while a mid-session equip (A) does. Test: on B at spawn, unequip and re-equip one plate piece (or change change-number) and see whether the panel updates to the correct value.
5. **Flags/durability/serial**: the record carries flag (has-durability), durability/max durability, serial (v1) and GUID; a flag or zero durability could make the armour 0 (candidate has-durability flag or item definition lookup needing flags). Test: vary durability/flag on one worn piece.

## Open

- Trace 0x145bc1310 → where PhysicalArmorRating/ElementalArmorRating are summed from worn full-item records and which fields of the record are read (item number lookup, gear score, perks, durability, flag, serial, GUID).
- Trace the UI provider (0x1444b5570 / 0x1444b1050 / 0x144f418b0 GetArmorAttributes) and whether it runs on spawn apply 0x146772d80 or only on change events.
- Best separating experiment (one run, both clients): (a) B at spawn reads panel; (b) B unequips and re-equips one plate piece and reads panel; (c) B's client receives a new paperdoll change number with identical items; (d) A puts on B's exact plain plate chest (table perks, same number/GS) vs its four-perk chest. Whichever step turns B from 0 to the correct value identifies whether the missing trigger is an event, a perk, or the number/GS.
- Server consequence: until proven, the server must not derive armour for the panel; it must send the same worn-item fields the client reads (correct item number for this build, gear score, perks, flag, durability) and a new change number on every change; a zero panel at spawn is a client-recompute issue if re-equip fixes it. Pending item: pending-panel-armour.

## Live numbers (measured 2026-12-25, client B, five plate pieces GS 600 worn at spawn, no shield; helmet and boots tooltips each 283.1 physical and 283.1 elemental)

- at spawn: physical 396.3, elemental 377.4 (physical = elemental x 1.05)
- helmet taken off (server sends slot 0 with item number 0, all fields zero): 0.0 / 0.0, although four plate pieces are still worn
- same helmet put on again: 297.3 / 283.1, exactly the helmet alone (x 1.05 physical)
- client A (captured clothes and shield): 747.1 / 660.6 at spawn, unchanged by a new amulet and ring; a plate chest added 456 earlier

## Interpretation (measured numbers + data)

- The armour rating tooltip scales with the item's ArmorRatingScaleFactor at GS 600: head/hands/feet 0.15 -> 283.1; legs 0.20 -> 377.4; chest 0.35 -> 660.6 (equipment.jsonl: Heavy*_PlateDropT5). Physical is always x1.05 of elemental for B.
- Therefore at spawn B shows exactly the legs piece (377.4), not a sum of five; after the helmet slot changes it shows exactly the changed slot's piece (0 when empty, 283.1 when the helmet); A's 660.6 is a single chest piece. The panel holds ONE slot's rating, overwritten on the slot change event. Non-armour slots (amulet/ring) do not change it.
- Candidates for the mechanism (before code trace): the UI's physicalArmorRating/elementalArmorRating properties are overwritten by each Paperdoll slot update rather than summed; the spawn value is whichever armour slot's update ran last; a slot emptied resets to 0. Server must either trigger a correct sum update (if code supports it) or accept that the displayed value follows the last changed armour slot.

## Best separating live experiment

At spawn on B (five pieces): (1) change only an amulet/ring -> expect unchanged; (2) equip a different armor piece in a slot whose current item has a DIFFERENT rating from the last-shown value -> panel becomes the new item alone; (3) send a full paperdoll state with all five pieces and a new change number without changing the last slot -> panel should keep the old value; (4) if a slot update for a piece can be made to send a sum (e.g. via a base attribute fragment), test whether clearing the base shows the overwrite. This separates "sum of a slot list" (would change with state list) from "base replicated value" (would stay with server value) from "last change overwrite" (changes only with the changed slot).

## Trace status after live numbers (2026-12-25)

- Bound methods GetPhysicalDefenseRating / GetElementalDefenseRating live in the LocalPlayerUIRequestsBus provider 0x1468edfc0 (thunks 0x140571a14/0x140571a20 -> vtable +0x300/+0x308). The handler object class was not yet named; its vtable slots do not match PaperdollComponent primary 0x14853a220 (+0x300 = ranged attack data 0x1467ebbd0), nor PaperdollComponentClientFacet 0x14853b750 (+0x300 empty). The stored value and its writers were not traced in this pass.
- What the live numbers prove: panel tracks ONE armour slot's rating, overwritten/cleared on that slot's change event (spawn = last processed armour slot, helmet change = 0 then helmet only). This is not a sum and not a constant replicated base from the capture (a base would not become 0 when one slot goes empty and 283.1 when it returns).
- Candidate mechanism (c): the client keeps one contribution per key; our server sends equal key fields for B's five Heavy*_PlateDropT5 pieces: gear_score 600, durability 750, maxDurability 750, quantity 1, perks all 0 (table), flags 1, and the packed constant 17. Serial (1,000,000+slot) and instance GUID differ and cannot be the colliding key. The exact key field was not proven in code.
- Server experiment that names the key: change ONE worn piece's gear_score (e.g. 601), then one with a distinct perk number, then flags if allowed, sending a new change number; whichever change makes the panel show a two-piece sum identifies the key. If none does, the UI overwrite is independent of item key (event replaces total by design) and the server must supply the summed total via the base/attribute path or one synthetic item/stat value.
- Server consequence: until the key is proven, the server can only control the shown value by the last armour slot message; do not rely on local summing. The smallest fix candidate to test is giving every worn item a distinct gear_score (or distinct perk) and sending the full list with a new change number; if the panel then sums, the server must assign unique gear scores/perks per slot (and the client side is fine). If it stays one-slot, the UI has no sum path and the sum must come from a replicated attribute/stat fragment.
