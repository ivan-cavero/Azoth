---
id: finding-2026-12-24-worn-weight-rule
date: 2026-12-24
title: Worn weight is WeightOverride over ten without the two main weapons, and the load limits are 13, 23 and 50
status: current
replaced_by:
evidence: [live, inference]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: []
functions: []
cards: [codec.worn-item]
runs: [run-20261224-own-outfits, run-20261225-change-gear]
source: run-20261224-own-outfits, javelindata_itemdefinitions_armor and _weapons in SharedDataStrm-part5.pak
---

## The rule

An item's `ItemStatsRef` names a row (`WeaponID`) of the armour or weapon definitions. Its `WeightOverride`,
divided by ten and cut (not rounded) to one decimal, is the weight in the tooltip. The `Weight` of the item
tables is not used when that row exists.

The equip load is the sum of those cut numbers for the armour and the shield slot. The weapons in slots 24 and 25
do not count. Jewels and bags have 0.

## Measured against the client

| Shown | Items | Sum by the rule |
| --- | --- | --- |
| 2.6, 8.5, 3.0 (tooltips) | medium head 26.76, greatsword 85, void gauntlet 30 | 2.6, 8.5, 3.0 |
| 31.4 `Pesado` | B: 47.38, 110.56, 47.38, 63.17, 47.38 | 4.7 + 11.0 + 4.7 + 6.3 + 4.7 = 31.4 |
| 12.7 `Ligero` | A: three of 15.09, 35.20, 20.11, shield 27.23 | 4.5 + 3.5 + 2.0 + 2.7 = 12.7 |
| 19.8 `Media` | the spawn before the number fix: three of 26.76, a musket 70 as chest, 20.11, gauntlet 30 | 7.8 + 7.0 + 2.0 + 3.0 = 19.8 |

Without the cut B would be 31.6; with the weapons it would be 44.

## The limits

Row `Player` of `javelindata_encumbrancelimits` (also in `.azoth/items/summary.json`, `equip_load`):
`EquipLoadBaseMax` 500, so 50.0 as shown, and the ratios in per cent of it.

| Load | From | As shown |
| --- | --- | --- |
| `Fast`, light | 0 % | 0 |
| `Normal`, medium | 26 % | 13.0 |
| `Slow`, heavy | 46 % | 23.0 |
| `Overburdened` | 100 % | 50.0 |

The three measured loads fall in the right class. Which class a load exactly on a limit has is not tested, nor what
raises the base. The same row gives damage +15 % light and -15 % heavy, healing 1.3 light and 0.7 heavy, no change
of speed or of stamina cost, and `EncumbranceBaseMax` 2000 for the backpack.

## In the backpack

Measured with the small backpack of run-20261225-change-gear:

| Group | Rule | Sum | Shown |
| --- | --- | --- | --- |
| Weapons and shield | as worn | 8.5 + 3.0 + 2.7 + 6.0 + 7.0 + 4.0 | 31.2 |
| Armour | `WeightOverride` x 0.85, over ten, cut | 1.2 + 2.9 + 2.2 + 2.2 + 4.0 + 9.3 + 4.0 + 5.3 + 4.0 | 35.1 |
| Potions | `Weight` over ten, times the quantity | 40 x 0.5 | 20.0 |

Inferred: the 0.85 is a perk of the three bags the player wears. The same armour worn has its full weight.

## Not known

- Perks that change weight.

## For the server

`server-items.tsv` carries the raw `Weight`. It needs the `WeightOverride` too before the server works out the load.
