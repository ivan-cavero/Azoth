---
id: run-20261225-equip-load-dodge
date: 2026-12-25
title: Server works out the equip load class and picks Fast, Normal or Slow dodge sequences
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: stock
server:
folder: .azoth/logs/runs/run-20261225-equip-load-dodge
findings: [finding-2026-12-24-worn-weight-rule, finding-2026-12-25-equip-load-and-dodge-by-load, finding-2026-12-25-dodge-sequence-ids]
---

## Question

Does the server turn the worn shown weights into the equip load class (Fast, Normal, Slow or
Overburdened), freeze the class when a dodge starts, pick the Fast/Normal/Slow dodge sequence per
weapon and direction, and keep Overburdened without dodge or jump?

## Setup

- No live client or service touched; only source and Rust tests.
- Worn weight: `server-items.tsv`'s `shown_weight_tenths` (floor of `WeightOverride`, already
  present in the generated table) is now read into `ItemDefinition.weight_tenths` and `Stored.weight_tenths`.
  Inventory sums slots 0..=4 and 27..=29 (`Counts Toward Equip Load` flags in `paperdoll.paperdolldb`);
  slots 24/25 are left out (`Counts Toward Equip Load When Unsheathed` is 0 on all 47 slots,
  [finding](../findings/2026-12-25-paperdoll-slot-flags-and-weight-filter.md)).
- Class: `EquipLoad::from_weight(weight_tenths, i16 bonus)` with base `500 + bonus`, >100
  Overburdened, >=46 Slow, >=26 Normal else Fast; base <= 0 gives Fast; Slow costs 50 stamina and
  Fast/Normal 45. `bonusEquipLoad` is passed as 0 by the outfit for now because the server has no
  non-zero source yet.
- Sequences: 8 new cells `dodge_fast_*` and `dodge_slow_*` (18 weapon kinds x Fast/Slow x 4
  directions = 144 rows) in `everfall-pak weapon-anims`, regenerated into
  `.azoth/animations/server-sequences.tsv` with the extra shield names.
- The class is captured at dodge start (`Animator.dodge_load`) and changing gear during the roll does
  not change the sequence; Overburdened skips dodge and jump.

## Result

- `cargo run --quiet --manifest-path reverse/everfall-pak/Cargo.toml -- weapon-anims .azoth/tmp/gen-anims2`:
  1,346 of 1,368 weapon*cell rows resolved; all 144 Fast/Slow rows equal the finding table (0
  mismatches), and the existing 1,202 rows are unchanged.
- `cargo clippy -p everfall-world -p everfall-worldd -p everfall-wire --all-targets --all-features -- -D warnings`
  from `server/`: clean.
- `cargo clippy --all-targets -- -D warnings` from `reverse/everfall-pak`: clean.
- `cargo test -p everfall-world -p everfall-worldd -p everfall-wire` from `server/`:
  all suites green (full output in `.azoth/logs/runs/run-20261225-equip-load-dodge/cargo-test.txt`),
  including:
  - `equip_load::tests::the_26_46_100_boundaries_land_on_the_right_class`
  - `equip_load::tests::bonus_equip_load_is_signed_and_shifts_the_base`
  - `inventory::tests::worn_armour_and_off_hand_count_and_the_main_weapons_do_not`
  - `animation::stance::tests::the_load_class_picks_the_dodge_cell`
  - `animation::tests::a_dodge_freezes_the_load_class_it_started_with`
  - `animation::tests::an_overburdened_player_cannot_dodge_or_jump`
  - `animation::tests::the_normal_and_slow_loads_still_dodge_and_jump`
  - `animation::sequences::tests::the_144_fast_and_slow_dodge_ids_match_the_canonical_names`
  - `alc_pose::tests::the_wire_carries_a_sequence_id_plus_one_and_zero_for_none`
- `tools\\blood.ps1 records check` (ok), `checks all` (all ok) and `records record 2026-12-25` passed.

## Not tested

- Live: no client or world restarted (another agent held them). Fast/Slow sequence play, distance,
  duration and exact boundary weights are not measured live.
- Live confirmation that unsheathed weapons keep the same HUD weight; static asset says +0x0f is 0 on all
  slots, so the server's sum is unchanged.
- `bonusEquipLoad` non-zero: unit tested on `EquipLoad::from_weight`, but the server still passes 0
  because it has no source for a non-zero value.
- Backpack encumbrance (`IfEncumbered`): the server had no bag-weight model to respect; not added.
- Captured fallback inventory in `ladder.rs` has weight 0; normal outfits load weights from
  `server-items.tsv`.
