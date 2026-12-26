---
id: finding-2026-12-25-equip-load-and-dodge-by-load
date: 2026-12-25
title: Equip load classes use 26/46/100 percent of 500 and each class picks a dodge fragment with 45/45/50 stamina
status: current
replaced_by:
evidence: [decompile, static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x146957d50, 0x1467f7da0, 0x1467f7d90, 0x1467f7f70, 0x1467f7f90, 0x142bdecb0]
cards: []
runs: []
source: .azoth/tmp/prioridad/carga-esquivas.md (static analysis of build 30fe6461)
---

## Measured

- PaperdollComponent holds weight tenths at +0x2684 (shown weight = /100), bonusEquipLoad at +0x2688, category
  byte at +0x2690 (0 Fast, 1 Normal, 2 Slow, 3 Overburdened), limits flag at +0x2820, base max at +0x27f8,
  ratio thresholds at +0x2804/+0x2808/+0x280c.
- The selector 0x1467f7da0 computes percent = weight / (base + bonus) * 100. Overburdened is > 100, Slow is
  >= 46, Normal is >= 26, else Fast. The player row has base 500 and ratios 26/46/100, so the shown boundaries
  are 13.0 (Normal), 23.0 (Slow) and 50.0 (Slow; > 50.0 is Overburdened).
- The Dodge action excludes Overburdened and picks Dodge_Roll_Fast for Fast, Dodge_Roll for Normal, and
  Dodge_Roll_Slow for Slow. Overburdened also cannot jump. Stamina cost ids are 45, 45 and 50. Markers in the
  animation data are PayStaminaCost 0.1 s and CanTransition 0.5 s for all three, and stamina regen is delayed 1 s.
- Actionlist translation multipliers are Fast 1.15 (0.92 sprint delay, 0.5 in air), Normal 1.28 front/back and
  1.1 side (1.024 and 0.88 with sprint delay), Slow 1.43. CAF root motion is about 4.5 (Fast), 2.85/3.0 (Normal),
  3.0 (Slow).

## Inferred

The total distances (about Fast 5.18, Normal 3.65/3.84/3.30, Slow 4.29 units) are CAF root motion times the
actionlist multiplier and were not measured live. Fast and Slow duration is inferred 500 ms from equal markers.

## For the server

Compute load from worn armour and shield only, truncating per item, then apply the exact 26/46/100 boundaries and
bonusEquipLoad; Overburdened cannot dodge or jump. Use the class cost and motion; send the class sequence to
others. Live is still needed for the Fast/Slow sequence ids, real distances and duration, and exact boundary
weights.
