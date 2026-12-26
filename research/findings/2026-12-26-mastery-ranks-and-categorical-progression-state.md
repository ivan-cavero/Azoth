---
id: finding-2026-12-26-mastery-ranks-and-categorical-progression-state
date: 2026-12-26
title: CategoricalProgressionReplicatedState holds 70 category keys with a rank and a progression value; the weapon mastery tables match its values
status: current
replaced_by:
evidence: [capture, static-data, decompile, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x8]
functions: [0x143cb6700, 0x143cf13a0, 0x143ce14d0, 0x1467e5660]
cards: []
runs: []
source: static analysis 2026-12-26 of stock build 30fe6461, wire-bodies.json spawn record and everfall-pak datasheet extraction
---

## Measured

Build `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`.

### Spawn fragment

`CategoricalProgressionReplicatedState` is spawn fragment key 65, type 911 (GUID
`9D621862-D7F9-44B0-9A64-E3ED8A154AE1`), 994 payload bytes in
`research/fixtures/wire/wire-bodies.json` wire 8. It parses exactly:

- byte 0: group mask `01`
- byte 1: member mask `07` (members 0, 1, 2)
- three parallel 70-element arrays; each body begins with the same 4 bytes
  `00 01 06 46` (`00 01 06` prefix, then count `0x46` = 70):
  - member 0, offsets 6..285 (280 bytes): 70 u32 BE keys
  - member 1, offsets 290..429 (140 bytes): 70 u16 BE values
  - member 2, offsets 434..993 (560 bytes): 70 u64 BE values
- `2 + 4 + 280 + 4 + 140 + 4 + 560` = 994 exactly. The repeated `00 01 06` prefix
  before each count is measured; its type name is not.

Every one of the 70 u32 BE keys is `CRC32(lowercase(CategoricalProgressionId))` of a row
in `javelindata_categoricalprogression` (all 70 found; 57 of the 127 rows are absent in
this capture). The 16 weapon mastery categories: 14 are present; `DaggerAbilityTable` and
`FlailAbilityTable` are absent from this character's state.

Measured pairs `(u16, u64)` for the weapon mastery keys:

| Category | u16 | u64 |
| --- | ---: | ---: |
| HatchetAbilityTable | 19 | 0 |
| SwordAbilityTable | 19 | 0 |
| WarHammerAbilityTable | 19 | 0 |
| BowAbilityTable | 19 | 0 |
| MusketAbilityTable | 19 | 0 |
| BlunderbussAbilityTable | 6 | 320 |
| LifeMagicAbilityTable | 15 | 3513 |
| FireMagicAbilityTable | 19 | 0 |
| GreatAxeAbilityTable | 8 | 317 |
| SpearAbilityTable | 19 | 0 |
| RapierAbilityTable | 19 | 0 |
| IceMagicAbilityTable | 19 | 0 |
| VoidGauntletAbilityTable | 16 | 4200 |
| GreatSwordAbilityTable | 6 | 320 |

For trade skills the u16 values sit in 0..202 (`Skinning` has 202, above its table
`MaxLevel` 200; `Weaponsmithing` 84, `Armoring` 69, `Arcana` 43, `Mining` 119,
`Harvesting` 200, `Logging` 200, `Woodworking` 200). Territory standing numeric keys
(`2`, `4`, `5`, `6`, `8`, `9`, `10`, `11`, `12`, `13`, `14`, `15`, `16`) carry u16 values
in 0..41. The u64 value is often 0 at the cap and nonzero below it.

### Mastery data tables in the client PAK

All under `sharedassets/springboardentitites/datatables/` (extracted read-only with
`everfall-pak datasheet`):

| Table | Rows | Columns that matter here |
| --- | ---: | --- |
| `javelindata_categoricalprogression` | 127 | `CategoricalProgressionId`, `MaxLevel`, `RankTableId`, `ProgressionPointPool`, `AutoRankUp`, `UsesGlobalProgressionMod` |
| `javelindata_weaponmastery` | 20 | `Rank` 0..19, `MaximumInfluence` 10..8000, `AzothRespecCost` 0..50 |
| `javelindata_progressionpools` | 36 | `ProgressionPoolId`, `PointCap`, `VersionNumber` (16 weapon ability pools: PointCap 20, VersionNumber 0..6) |
| `javelindata_progressionpointdata` | 631 | `ProgressionPointId`, `PointPoolId`, `IsAbility`, `MaxLevel`, `RequiredProgressionPointId`, `RequiredProgressionPointLevel`, `RequiredCategoricalProgressionId/Level`, `RequiredCharacterLevel` |
| `javelindata_skills` | 30 | `SkillID`, `CategoryID`, `MaxLevel` 25, `Perks` |
| `javelindata_skillexperience` | 50 | `SkillLevel`, `RequiredExp` (level 1 = 100, ..., level 19 = 11246, level 20 = 14619) |

- Every weapon mastery category row has `MaxLevel` 19, `RankTableId = WeaponMastery`,
  `ProgressionPointPool` equal to its own id, `AutoRankUp = true`,
  `UsesGlobalProgressionMod = true`.
- `javelindata_progressionpointdata` has 78 rows in `SwordAbilityTable`: six active
  abilities (`Ability_Sword_ReverseStab`, `WhirlingBlade`, `LeapingStrike`, `Bash`,
  `Rush`, `FinalStand`), their upgrades, passives and the ultimate. `IsAbility = 1` for
  all ability-tree rows, `MaxLevel = 10` for every sword row, and prerequisites are
  `RequiredProgressionPointId` + `RequiredProgressionPointLevel`. Same shape exists for
  all 16 weapon ability tables (`ProgressionPointId` values are CRC32 keys in other
  state fields).
- `javelindata_weaponmastery` rows 0..19: `MaximumInfluence` 10, 50, 70, 105, 155, 225,
  320, 450, 620, 830, 1100, 1450, 1870, 2370, 2950, 3560, 4200, 4830, 5410, 8000;
  `AzothRespecCost` 0 through rank 9, 6 at 10/11, 13 at 12/13, 19, 25, 31, 38, 44, 50.

## Inferred

- The u16 is the category's current rank/level and the u64 is its progression
  points/XP; the rank values match `MaxLevel` and the table caps, and several weapon
  pairs equal or sit under `javelindata_weaponmastery` `MaximumInfluence` values
  (Blunderbuss 6/320, VoidGauntlet 16/4200, LifeMagic 15/3513). The exact meaning of the
  u64 (total XP vs current-rank progress vs `MaximumInfluence`) is not proven.
- Ability unlocks are stored in the ability tree's progression point entries
  (`IsAbility = 1`, prerequisites, MaxLevel 10), not in the categorical progression rank
  alone; the `RequestAssignPoolPoints` (0x458) request and the AbilityComponent handlers
  enforce/refund the points.

## Not tested / unknown

- No live delta was captured on 2026-12-26. The `00 01 06` prefix before each count,
  why only 70 of 127 categories are replicated, and why Dagger/Flail weapon tables are
  absent while their `AbilityComponent` entries exist are unknown.
- The exact rank/XP threshold rule (why GreatAxe shows 8/317 while rank 8
  `MaximumInfluence` is 620) and whether `u64` is XP, points, or a packed pair is not
  proven.
- No live record of how a kill or ability use increments the state; no non-debug C2S
  message for CategoricalProgression was found (only `Debug*` server-facet requests).

## Server consequence

- A server can compute the category key itself: `CRC32(lowercase(CategoricalProgressionId))`;
  it must send the same three parallel arrays in the same member order when producing
  this fragment.
- It must own rank and progression values from the game tables, not trust client values;
  the client has no non-debug request to raise a mastery rank.
- Ability-tree unlock state belongs in the ability component: refuse equipping or
  mapping an ability that is not unlocked, refund spent points as the client does, and
  test rank caps (19 for weapon mastery, 200/PostCap for tradeskills).
