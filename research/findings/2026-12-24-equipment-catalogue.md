---
id: finding-2026-12-24-equipment-catalogue
date: 2026-12-24
title: Every equippable item, joined from the client's data tables and icons
status: current
replaced_by:
evidence: [static-data, capture]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x8]
functions: []
cards: [codec.remote-player-paperdoll]
runs: []
source: everfall-pak equipment
---

## Measured

- Installed client `D:\Games\New World\Bin64\NewWorld.exe` SHA-256 is
  `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`.
- 43 master item definition tables (`javelindata_itemdefinitions_master*` and
  `javelindata_itemdefinitions_mtx_*`) hold 45,538 rows, all with distinct
  `ItemID`. Filtering them by `ItemType`/`ItemClass` gives 34,311 equippable rows
  written to `.azoth/items/equipment.jsonl` (91 MB, one JSON object per line,
  sorted by id).
- The catalogue also joins other tables: `javelindata_itemdefinitions_weapons`
  (101 columns, 563 rows), `..._weapons_isleofnight` (98, 14),
  `..._armor` (94, 1,645), `..._consumables` (32, 586), `..._ammo` (7, 102),
  `..._ammo_isleofnight` (7, 5), `..._runes` (94, 10),
  `javelindata_itemappearancedefinitions` (56, 8,928),
  `..._weaponappearances` (44, 3,760), `..._instrumentsappearances` (34, 356)
  and `javelindata_encumbrancelimits` (52, 11; copied raw into
  `summary.json.equip_load`).
- Names come from `localization/en-us` and `localization/es-es` files
  `javelindata_itemdefinitions_{master,mtx,blueprints,transmog}.loc.xml`, looked
  up case-insensitively after stripping `@`: 33,865 rows have both names, 445 have
  an empty `Name` cell and 1 key is unresolved. `name_key` is the stripped key.
- Columns used from every master row include `ItemID`, `Name`, `ItemType`,
  `ItemClass`, `Tier`, `ForceRarity`, `MinGearScore`, `MaxGearScore`,
  `GearScoreOverride`, `Weight`, `Durability`, `MaxStackSize`,
  `ItemStatsRef`, `ArmorAppearanceM/F`, `WeaponAppearanceOverride`, `IconPath`,
  `HiResIconPath`, `Perk1..Perk5`, `Notes`, `ObtainableReleaseVersion`,
  `RetiredInReleaseVersion`. Shared master schema: 127 columns (129 in
  `master_makegoods`); the 22 mtx tables have 88 columns.
- Item and perk numbers: `.azoth/items/client-numbers.json` is the client's own
  key list (placed there by `run-20261224-client-numbers`; the tool only reads
  it). The number is the place of CRC32 of the lowercase id in `items` (46,637
  places) or `perks` (1,822 places), place 0 being 0. On this build all 34,311
  equippable items are found and get `number_certain: true`; 31,030 keep the
  number that table-file order gave, 3,281 change (tables `makegoods`, the
  `mtx_*` tables, `playtest` and `pvp`). The file's own metadata records build
  `97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`.
- Without `client-numbers.json` the fallback is 1-based rows over **all**
  declaration rows of the 43 item tables concatenated in table file-name order
  (`javelindata_itemdefinitions_master_` prefix dropped; the mtx tables key as
  `mtx_*` and sort between makegoods and named): ai 1, ai_isleofnight 350,
  artifacts 364, battleroyale 437, common 644, conquerorsitems 2891, crafting
  2941, faction 10532, loot 14653, makegoods 21256, mtx_2023-01 21279 …
  mtx_2024-5 21698 (0 rows), mtx_generic 21744 (6 rows), named 21750,
  named_depricated 25991, omega 29061, playtest 31885, pvp 34165, quest 35533,
  seasonalserver 40417, seasons 40690, setitems 43088, skins 43377, store
  44781. Only the four measured tables (crafting, faction, loot, named) are
  then certain. The 6 rows that made the earlier count short are
  **`javelindata_itemdefinitions_mtx_generic.datasheet`** (`PrimeGenericCache1`..`3`,
  `TwitchGenericCache1`..`3`), not `mtx_2024-5`, which really has 0 rows.
  A changed row count prints a warning, clears `number_certain`, records the
  warning in `summary.json.numbering` and still writes every file; a missing id
  in `client-numbers.json` is warned too (0 here).
- Category and slots: category is normalised from `ItemClass` tokens
  (tool, mount, shield, armor, jewelry, bag, rune/HeartGem, ammo, consumable,
  other throwable, weapon). `type` is the raw `ItemType`; `slots` keeps the
  slot words from `ItemClass` (`Equippable*`, `Ammo`, `Bag`, `HeartGem`,
  `Throwable_Object`). `weight_class` is the `Light`/`Medium`/`Heavy` token in
  `ItemClass`, else the joined armour row's `WeightClass` (raw `WeightClass` is in
  `stats.armor`). `rarity` is `ForceRarity` when non-zero else null;
  `gear_score.fixed` is `GearScoreOverride` when non-zero else null.
- Icons: 7,306 distinct textures referenced by `IconPath`/`HiResIconPath` or the
  appearance row's `IconPath`; all 7,306 are present in the PAKs and decoded to
  PNG at their real DDS width/height, 481,746,740 bytes in `.azoth/items/icons/`.
  Three malformed folder paths were found by unique icon file name
  (`1hrapierisabellat5`, `1hclubt2`, `imbue_debug`).

- Shown weight: `ItemStatsRef` is looked up case-insensitively as `WeaponID` in
  `javelindata_itemdefinitions_armor` then `_weapons`; `floor(WeightOverride)` is
  `shown_weight_tenths` (new last column of `server-items.tsv`) and `shown_weight`
  (`tenths / 10`, JSON; raw `weight` kept). 31,491 items have a shown weight; 2,820
  do not (no `ItemStatsRef` or no definitions row: armor 1,818, consumable 444,
  weapon 236, mount 125, rune 80, ammo 53, tool 24, jewelry 23, shield 11, other 6).
  Checks: HeavyHead_PlateDropT5 47, HeavyChest 110, HeavyLegs 63, 2hGreatSwordLegionT5
  85, LightChest_Tanglevine 35, 1hRshield_Tanglevine 27, RingDropT5 0.

### Totals by category, slot and type

| category | rows | | slot word | rows |
| --- | ---: | --- | --- | ---: |
| armor | 16810 | | EquippableMainHand | 6564 |
| weapon | 12616 | | EquippableTwoHand | 5789 |
| jewelry | 2528 | | EquippableChest | 3816 |
| shield | 1255 | | EquippableHead | 3456 |
| consumable | 445 | | EquippableHands | 3247 |
| tool | 369 | | EquippableFeet | 3197 |
| mount | 125 | | EquippableLegs | 3094 |
| rune | 80 | | EquippableOffHand | 1277 |
| ammo | 53 | | EquippableRing | 974 |
| bag | 24 | | EquippableAmulet | 836 |
| other | 6 | | EquippableToken | 718 |
| | | | EquippableTool | 369 |
| | | | EquippableMount | 125 |
| | | | HeartGem | 80 |
| | | | EquippableMouth | 76 |
| | | | Ammo | 53 |
| | | | Bag | 24 |
| | | | Throwable_Object | 6 |

Raw `ItemType` totals: Armor 19,398, Weapon 14,409, Consumable 442, Ammo 53,
ThrowableItem 6, Resource 3. Rows per master table are in
`summary.json.totals.table`; the largest are `master_loot` 5,505,
`master_crafting` 4,343, `master_named` 4,240, `master_faction` 3,847,
`master_named_depricated` 3,070, `master_omega` 2,394, `master_playtest`
1,775, `master_seasons` 1,694, `master_skins` 1,401, `master_common` 1,395.

### How they join and what does not join

| join | rule | attempted | joined | blank key | missing |
| --- | --- | ---: | ---: | ---: | ---: |
| weapon stats | `ItemStatsRef = weapons.WeaponID` | 13,983 | 13,089 | 257 | 894 |
| armour stats | `ItemStatsRef = armor.WeaponID` | 17,614 | 17,521 | 1,873 | 93 |
| rune stats | `ItemID` or `ItemStatsRef = runes.WeaponID` | 80 | 80 | 0 | 0 |
| consumable | `ItemID = ConsumableID` | 445 | 443 | 0 | 2 |
| ammo | `ItemID = AmmoID` | 53 | 53 | 0 | 0 |
| male armour appearance | `ArmorAppearanceM = ItemID` | 16,810 | 16,454 | 0 | 356 |
| female armour appearance | `ArmorAppearanceF = ItemID` | 16,810 | 16,438 | 0 | 372 |
| weapon appearance | `WeaponAppearanceOverride = WeaponAppearanceID` | 13,726 | 13,271 | 514 | 455 |

- Weapon stats join for categories weapon, shield and tool; armour stats join for
  armor, jewelry, bag and mount. The missing ids are listed in
  `summary.json.unjoined.<join>.missing_ids`. Examples: 894 weapon stat rows
  (e.g. `09A_S16_WarhammerT5`, `2hWarhammerAncient*`), 93 armour stat rows
  (`RunicBear*`, `RunicFox*`), 2 consumables (`PumpkinSeeds`,
  `SunflowerSeeds`), and appearance misses such as
  `CRX_Reward_LightEtherealT4_*` and `1HswordBT*`.
- Flags: `deprecated` 3,070 (table stem contains `depricated` or
  `RetiredInReleaseVersion` non-empty), `test` 1,794 (stem `playtest` or
  `Debug`/`_test` in id/name/notes). `ObtainableReleaseVersion` and
  `RetiredInReleaseVersion` are empty in every included row, so no
  `not_obtainable` flag fired from a source column.

## The eight captured player ids are item numbers

17893, 25720, 17655, 12465, 16291, 25729, 18109 and 25325 are the prefix-varint
ids of `PaperdollComponentReplicatedState.visibleItemVisualData`
(`codec.remote-player-paperdoll`, wire 0x8). They are not a foreign-key column
in any appearance or item table (a search of every such table found no integer
or numeric string column holding them), but they are item **row numbers**:

| number | item id | name | slot/class | table | certain |
| ---: | --- | --- | --- | --- | --- |
| 17893 | MediumHeadBeastEliteT5 | Monstrum Mask | EquippableHead, armor | master_loot | true |
| 25720 | 1hGauntletVoid_Tanglevine | Tanglevine Void Gauntlet | EquippableMainHand, weapon | master_named | true |
| 17655 | MediumHands_FirstLightRevampT5 | Hesperian Vambrace | EquippableHands, armor | master_loot | true |
| 12465 | MediumFeet_OR1T5 | Rusher Leather Boots | EquippableFeet, armor | master_faction | true |
| 16291 | 2hGreatSwordLegionT5 | Legion Greatsword | EquippableTwoHand, weapon | master_loot | true |
| 25729 | 2hMusket_Tanglevine | Tanglevine Musket | EquippableTwoHand, weapon | master_named | true |
| 18109 | LightLegs_Dungeon7T5 | Dryad Patroller Leggings | EquippableLegs, armor | master_loot | true |
| 25325 | 1hThrowingAxe_BrawlingAxe | Brawling Axe | EquippableMainHand, weapon | master_named | true |

All eight fall in the four measured tables and resolve to one item each. Note
that 25325 resolves to the Brawling Axe hatchet and 25729 to the Tanglevine
Musket (the earlier slot guesses are not slot-verified).

## What it changes in the server and web

- `everfall-pak equipment` with no arguments finds the game folder from
  `.azoth/private-install.json` (`source`), reads
  `.azoth/items/client-numbers.json` if present, writes
  `.azoth/items/equipment.jsonl` first, then `.azoth/items/server-items.tsv`
  and `.azoth/items/server-perks.tsv`, then `.azoth/items/icons/`, then
  `.azoth/items/summary.json` via temporary files and renames, and prints the
  totals. `--no-icons` skips PNG decoding but checks existing icon files;
  `equipment OUT` writes another JSONL with its server TSVs, summary and icons
  beside it.
- `.azoth/items/server-items.tsv` keeps its existing columns and adds `perks`
  as the last column: header
  `number id slots max_durability weight tier min_gear_score max_gear_score weight_class two_handed perks`
  (tab separated), 34,311 rows sorted by number. Slots are the `Equippable*`
  words of `ItemClass` plus `Bag`, `Ammo`, `Consumable`; missing numbers are
  `0`, missing weight class `-`, two-handed `1` when `EquippableTwoHand` is
  present. The new `perks` column holds the real fixed PerkIDs from `Perk1..Perk5`
  matched case-insensitively to the perk tables (buckets dropped), comma
  separated, empty when none; 25,131 items have fixed perks (83,308 entries,
  1,036 distinct ids). Each JSONL row has `perk_details` beside `perks`:
  `[{"number","id","name_es","name_en"}]` for those fixed perks.
- `.azoth/items/server-perks.tsv` has header `number id name_es name_en` and all
  1,821 perks of the seven `javelindata_perks*` tables (272+300+442+42+659+92+14),
  sorted by client number 1..1,821; 1,466 have both English and Spanish names,
  355 are empty (the deprecated table and a few others). Names come from
  `javelindata_perks.loc.xml` / `javelindata_perks2025.loc.xml`, using
  `DisplayName` else `SecondaryEffectDisplayName`.
  `equipment find --number N` prints the number and certainty.
- `everfall-pak equipment find FILE [--slot S] [--type T] [--text WORDS]
  [--weight-below N] [--weight-above N]` searches a written catalogue, three
  lines per hit. `--type` matches category, type, weight class, slots, ItemClass
  and weapon stats words; `--slot head` matches `EquippableHead`.
- Output keys per JSONL row: `id`, `number`, `number_certain`, `name_es`,
  `name_en`, `name_key`,
  `category`, `type`, `slots`, `tier`, `rarity`,
  `gear_score{min,max,fixed}`, `weight`, `durability`, `weight_class`,
  `appearance{male,female,weapon}`, `numeric_ids{...}`, `stats` (raw joined
  weapon/armor/consumable/ammo/rune rows under those keys plus
  `item_stats_ref`), `perks`, `perk_details`, `icon`, `flags`, `table`, and raw
  `source`.
- The catalogue and icons are game data in git-ignored `.azoth/items/`; repo
  changes are the tool, invented-row tests, README section and this finding.

## Not known

- The numbers belong to the client build in `client-numbers.json`
  (`97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`); a new
  client needs its lists read again.
- The eight captured ids resolve as item numbers; the client's runtime mapping
  from those item rows to appearance rows was not needed here.
- 894 weapon-definition, 93 armour-definition, 2 consumable definition and
  356/372 male/female armour appearance rows do not join by the columns above.
- 445 rows have an empty `Name` cell, and 1 localisation key has no English value.
- `numeric_ids` is empty for every row; no table used has a numeric or hashed
  appearance id column.
- Master AI rows are kept as normal rows (table name is not a column); no
  not-obtainable flag came from `ObtainableReleaseVersion` or
  `RetiredInReleaseVersion`.
