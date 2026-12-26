---
id: finding-2026-12-26-ability-component-state-and-mapped-abilities
date: 2026-12-26
title: AbilityComponentReplicatedState maps three ability ids per table to three fixed input button indexes, and its spawn fragment parses exactly
status: current
replaced_by:
evidence: [decompile, capture, static-data, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x8, 0x47e, 0xa8d]
functions: [0x1468db0c0, 0x1468f0a90, 0x146910aa0, 0x146910fb0, 0x1467e5660, 0x14694e570, 0x146596b00, 0x1430c9f70, 0x1430c9fb0]
cards: []
runs: []
source: static analysis 2026-12-26 of stock build 30fe6461, wire-bodies.json spawn record and Zword decompilation
---

## Measured

Build `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`.

### Spawn fragment

`AbilityComponentReplicatedState` is spawn fragment key 46, type 185 (GUID
`35877C3E-4EF8-43DD-ABE7-ABF35104F1B5`), 986 payload bytes in
`research/fixtures/wire/wire-bodies.json` wire 8. Its header parses as:

- `01`: group 1 mask
- `19`: member mask of group 1 (bits 0, 3, 4; wide prefix varint)
- member 0 starts at offset 2: `1d` = 29 entries, then 29 entries of 29 bytes
  (offset 3..843).
- member 3 starts at offset 844: `10` = 16 pairs of 8 bytes (offset 845..972).
- member 4 starts at offset 973: 13 bytes `00 01 06 01 00 00 01 06 01 3a b6 03 a5`,
  not parsed.

Every one of the 29 member-0 entries has the same shape:

| Bytes | Type | Meaning in the capture |
| ---: | --- | --- |
| 4 | u32 BE | `CRC32(lowercase(CategoricalProgressionId))` of an ability table |
| 1 | u8 | always `03` (3 mappings) |
| 3 x 8 | 3 x (u32 BE ability id, u32 BE input button index) | mapped abilities |

The 29 table keys identify 26 tables by their data names:
the 16 weapon mastery tables (`SwordAbilityTable`, `BowAbilityTable`, ... including
`GreatSwordAbilityTable`, `DaggerAbilityTable`, `FlailAbilityTable`) plus
`GlobalAbilityTable`, `ItemsAbilityTable`, `RuneAbilityTable`, `ArtifactsAbilityTable`,
`SeasonalItemsAbilityTable`, `PerksAbilityTable`, `GemperksAbilityTable`,
`AttributeThresholdAbilityTable`, `AIAbilityTable`, `EquipmentSetBonusesAbilityTable`.
Three hashes remain unmatched: `0c20c4de`, `9e461eef`, `ff59aef3`.

The mapping values are measured:

- All tables except `VoidGauntletAbilityTable` carry `(ability id 0, index)` for all
  three slots with button indexes `402`, `115`, `139` in that order.
- `VoidGauntletAbilityTable` carries three real ids, each `CRC32(lowercase(AbilityID))`:
  - `b4885352` = `Ability_VoidGauntlet_VoidBlade` -> `402`
  - `9d35d4b6` = `Ability_VoidGauntlet_Scream` -> `115`
  - `65dd6ce5` = `Ability_VoidGauntlet_NullChamber` -> `139`

Member 3 is a 16-entry map of the same table keys to u32 BE values. All 16 values equal
`VersionNumber` in `javelindata_progressionpools` for the 16 weapon tables:

| Table | State value = VersionNumber |
| --- | ---: |
| VoidGauntlet | 0 |
| GreatSword, Blunderbuss | 1 |
| IceMagic | 2 |
| Spear | 3 |
| GreatAxe, Rapier, Musket, WarHammer | 4 |
| Sword, LifeMagic, Hatchet | 5 |
| Bow, FireMagic | 6 |

The client reflection names the structures this way (not proof of the replicated-state
member names):

- `AbilityInputMapping` has fields `m_abilityId` (u32) and `m_inputButtonIndex` (u32),
  reflection registration `0x1468db0c0`.
- `PersistentAbilitiesData` has fields `m_abilityInputs` and `m_tableVersionNumbers`,
  reflection registration `0x1468f0a90`.
- `AbilityComponent` range checks are the strings in `0x146910aa0`:
  `"abilityIndex outside of range for m_abilityInputs abilities! ("` and
  `"table outside of range for m_abilityInputs! ("`.
- `AbilityComponent::equip` (`0x1467e5660`) checks that an equipped ability is unlocked
  and logs `"Attempting to equip ability '0x%x' which isn't unlocked. Preventing equip and
  locking/refunding points spent on ability."`; unequip (`0x14694e570`) checks potency
  matching (`"Mismatched equip/unequip of potencies for Ability "`).

### Related message body measured

`AbilityComponentServerFacet_RequestChangeSelectedTable`, wire `0x47e`, is the shared
16-byte head plus one u16 BE table index = 18 bytes. Writer `0x1430c9f70`, reader
`0x1430c9fb0`; apply `0x146596b00` calls `0x146910fb0(component, index)`, which writes the
component's selected-table index at `+0x698`, copies the table id at
`*(table+0x3e8)+index*4` into `+0x684`, or logs
`"RequestChangeSelectedTable: Selected table index (%d) out of range (%d)."` for an
out-of-range index.

## Inferred

- Member 0 is the `m_abilityInputs` map: one entry per ability table, each with three
  `AbilityInputMapping` records (ability id and input button index). The three button
  indexes `402`, `115`, `139` look like the three fixed active-ability slots; whether
  they are the 0x635 action-bit positions or a UI button index is not proven.
- Member 3 is `m_tableVersionNumbers`: a version per weapon table. The replicated state
  keeps the table version and the three slotted ability ids; `RequestChangeMappedAbility`
  (0xa8d) is the request that changes them.
- `RequestChangeSelectedTable` (0x47e) selects which table's ability tree the client
  displays/edits; the handler accepts only a u16 index below the table count.

## Not tested / unknown

- No live client was touched on 2026-12-26; no live record exists for 0xa8d, 0x47e or the
  AbilityComponent fragment delta after an ability change.
- The three unmatched table hashes and member 4's 13 bytes are not named.
- The client's `AbilityInputMapping.inputButtonIndex` values 402/115/139 are not yet
  matched to 0x635 bits or to `ability1`/`ability2`/`ability3`.
- The exact effect of `RequestApplyAbilityPoints` (0xb29, head-only) and
  `RequestRefundSpentPoints` (0x8d3, head-only) on the persisted ability state was not
  traced beyond the handlers.

## Server consequence

- A server that accepts `RequestChangeMappedAbility` must validate the ability is
  unlocked in the table's ability tree and bind it to one of the three slots; a server
  that accepts `RequestChangeSelectedTable` must validate the u16 index against the
  ability table list.
- The 29-table ability mapping and the 16-entry version map can be parsed without new
  guesses; keep their field names as member candidates until a live delta confirms them.
- Tests to add when the state is written: reject unknown table index, reject an ability
  id not belonging to the table, reject a fourth mapping, keep version per table.
