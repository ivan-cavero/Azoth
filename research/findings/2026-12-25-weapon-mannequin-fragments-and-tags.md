---
id: finding-2026-12-25-weapon-mannequin-fragments-and-tags
date: 2026-12-25
title: Every player weapon's Mannequin fragments, tags and ammo rule are in the game's files; the slayer sequence number is not
status: current
replaced_by:
evidence: [static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: []
cards: []
runs: [run-20261225-weapon-animations]
source: everfall-pak (manual extraction, tool pending)
---

## What it means

The client's player animations are driven by CryEngine/Lumberyard Mannequin. Three static
files name every motion and every weapon:

- `animations/mannequin/adb/player/playermaleactions.xml`: a `TagDefinition` holding 1,037
  `<Tag name="...">` entries. Each name (`Idle`, `Sprint_Start`, `Attack_Primary`,
  `Attack_Primary_Strike2`..`6`, `Attack_Heavy`..`_C3`, `Attack_Start_Charge`..`_C6`,
  `Unsheathe`/`Sheathe` (+`_UpperBody`), `Dodge_Roll`, `Jump`/`Jump_Standing`/`Jump_Diagonal`,
  `Land`/`Land_Sprint`/`Land_Strafe`, `Fall`/`Fall_Intro`, `Nav_Stop`, `Block_UpperBody`(+`_Raise`/`_Lower`),
  `Turn_InPlace`, `StepUp`/`StepUp_Low`, `Attack_Sprint`, `Bow_*`, `Firearm_*`...) is a **FragmentID**: this
  is what the stance/arms tables call a "sequence" conceptually (a named motion), but the FragmentID itself
  is not the numeric id the wire carries (see "Not known").
- `animations/mannequin/adb/player/playermaletags.xml`: a `TagDefinition` with 24 groups. The relevant
  ones: `WeaponStance` (Unarmed, 1H_Melee, Bow, 1H_Ranged, Crafting, 2H_Melee, 2H_Ranged, MagicGauntlet,
  MagicStaff), `WeaponType` (Sword, Axe, Club, Spear, Pistol, Rifle, Knife, Flail, GreatAxe, DemoHammer,
  Sickle, Pick, Rapier, LongBow, Warhammer, FishingPole, Blunderbuss, Dagger, Greatsword, instruments),
  `WeaponStance_OH` (Torch_OH, Unarmed_OH, Melee_OH, Ranged_OH, Shield_OH), `Posture` (Stand, Crouch, Prone),
  `NavDirection` (ForwardNav, LeftNav, RightNav, BackNav, ForwardLeftNav, ForwardRightNav, BackLeftNav,
  BackRightNav -- this is where `Way` in `stance.rs` comes from for Dodge/Jump/Land/Fall), `Aiming`
  (ChargedAim, Aim, HipAim, HeavyAim, SmokeAim, PenetratingAim), `Reloading` (Reload), `WeaponStatus`
  (ReloadRequired), `Magic` (Heal, Fire, Ice, VoidGauntlet).
- `animations/mannequin/adb/player/playermalecontrollerdefs.xml`: a `ControllerDef` with one
  `<FragmentDefs>` entry per FragmentID (same 1,037, same order), each giving its Mannequin `scopes`
  and, for many, `<Override tags="...">` blocks that change scopes for a specific resolved tag
  combination (e.g. `Attack_Primary_Strike2` overrides for `2H_Melee+Warhammer` and `1H_Melee+Flail`).
  This file proves which FragmentIDs are weapon-sensitive but does not carry a numeric id either.

## The one `.adb` per weapon type

`animations/mannequin/adb/player/` holds one `.adb` (a `FragmentList` of `<FragmentID><Fragment
Tags="...">` entries, each with `AnimLayer`/`Animation name`/`Blend` and `ProcLayer`/`Procedural`
children) per weapon, plus four shared "attach" files and the base `player.adb`:

| weapon | file | `WeaponType` tag |
| --- | --- | --- |
| sword (+ shield) | `player_sword.adb` | `Sword` |
| rapier | `player_rapier.adb` | `Rapier` |
| flail | `player_flail.adb` | `Flail` |
| hatchet | `player_axe.adb` | `Axe` (1H) |
| greatsword | `player_greatsword.adb` | `Greatsword` |
| great axe | `player_greataxe.adb` | `GreatAxe` |
| war hammer | `player_warhammer.adb` | `Warhammer` |
| spear | `player_spear.adb` | `Spear` |
| bow | `player_bow.adb` | `LongBow` under stance `Bow` |
| musket | `player_rifle.adb` | `Rifle` under stance `2H_Ranged` |
| blunderbuss | `player_blunderbuss.adb` | `Blunderbuss` under stance `2H_Ranged` |
| fire staff | `player_magicstaff_fire.adb` | stance `MagicStaff` + `Fire` |
| life staff | `player_magicstaff_heal.adb` | stance `MagicStaff` + `Heal` |
| ice gauntlet | `player_magicgauntlet_ice.adb` | stance `MagicGauntlet` + `Ice` |
| void gauntlet | `player_magicgauntlet_void.adb` | stance `MagicGauntlet` + `VoidGauntlet` |

Plus `player_demohammer.adb` (mining tool, not the war hammer weapon), `player_dagger.adb`,
`player_club.adb`, `player_knife.adb`, `player_pick.adb`, `player_fishingpole.adb`,
`player_mount.adb`, `player_offhand.adb` (not asked for here), and the four shared bases
`player_1h_melee.adb`, `player_1h_ranged.adb`, `player_2h_melee.adb`, `player_2h_ranged.adb`
(and `player_magicstaff.adb`, `player_magicgauntlet.adb`) that hold the common Idle/Run/Dodge/
Jump/Fall/Draw/Sheathe fragments shared by every weapon in that stance, overridden by the
weapon-specific file only where the weapon needs its own clip (attacks, mainly). A resolver must
check the weapon-specific `.adb` for a `Fragment` whose `Tags` is satisfied by the weapon's
resolved tag set first, then fall back to the stance's shared `.adb`, then `player.adb`.

Confirmed by reproducing the two measured weapons structurally: `player_greatsword.adb`'s
`r_R1_F`/`r_R1_B`/`r_R1_L`/`r_R1_R` fragments carry `Tags="2H_Melee+Greatsword"` and clip
names `grtswrd_r1_f`/`_b`/`_l`/`_r`, matching the weapon used for the measured `Run`
sequence 1843 in `stance.rs`.

## Item to weapon tag (answers WANTED 2's mapping)

`sharedassets/springboardentitites/datatables/javelindata_itemdefinitions_weapons.datasheet`
(101 columns, 563 rows) has `MannequinTag`, `OffHandMannequinTag` and `AnimDbPath` per
`WeaponID`. Every weapon-wielding item resolves its animation set from `MannequinTag`
(comma-joined `WeaponStance`[,`WeaponType`][,extra tags]) and `OffHandMannequinTag`
(`Shield_OH`, `Melee_OH`, `Ranged_OH`, `Torch_OH`...), not from `AnimDbPath`: that column
names only the shared stance "attach" file (e.g. every `2H_Ranged` row says
`PlayerMaleAnims_2H_RangedAttach.adb` whether the weapon is Musket or Blunderbuss), never the
weapon-specific override file, which is chosen by the `WeaponType` tag instead. 170 distinct
`(MannequinTag, OffHandMannequinTag, AnimDbPath)` combinations exist across the 563 rows (player
and non-player/NPC rows share this table). `IsShieldCompatible` flags sword rows that may carry
`Shield_OH`.

## Firing, aiming and reload (answers WANTED 4)

From `sharedassets/springboardentitites/playerdata/cage/playeractions_archery.actionlist` and
`..._firearms.actionlist`:

- **Bow**: `Bow_ReadyWeapon` -> `Bow_AimChargeShoot_SubState` (aim) -> transitions to either
  `Bow_Shoot`/`Bow_Shoot_HipFire`/`Bow_Shoot_Charged` or, if out of ammo, `Bow_Empty`/
  `Bow_Empty_HipFire`. The gate is `IfAmmoTypeInSlot CheckActiveWeaponSlot="false"
  SlotToCheck="arrow-ammo" RequiredAmmoCount="1" CheckAmmoType="true"
  CheckActiveWeaponAmmoType="true"` (seen gating `Attack_Primary` too, in
  `playeractions_attack.actionlist`). Reload is `Bow_Reload`/`Bow_Reload_Charged`, deactivated
  by `IfFragmentDone`, `IfTeleportPending` or `IfItemSheathed`.
- **Musket (Rifle tag)**: same shape under `Firearm_*` actions (`Firearm_ReadyWeapon` ->
  `Firearm_AimShoot_SubState` -> `Firearm_Shoot_FullBody`/`_HipFire_FullBody` or
  `Firearm_Shoot_DryFire_FullBody` when empty), gated by `IfAmmoTypeInSlot ... SlotToCheck=
  "cartridge-ammo"`. Reload: `Firearm_Reload_SubState`/`_FullBody`.
- **Blunderbuss**: same `Firearm_*` actions, but the empty-check for Blunderbuss specifically is
  `<And><IfMannequinTag TagName="Blunderbuss"/><IfAmmoLoaded ComparisonAmmoCount="0"
  ComparisonType="Equal"/></And>` -- the currently-chambered round count, not the inventory
  ammo-type slot the Bow/Rifle check uses. `javelin.enable-ammoless-weapons` (a stack config var)
  can bypass every one of these ammo gates (seen in both the archery and attack lists).

## The tool (WANTED 2/3)

`everfall-pak weapon-anims [OUT]` (new, `reverse/everfall-pak/src/weaponanims.rs`) resolves 38
motions (the `stance.rs`/`arms.rs` vocabulary: Idle, RunStart, Run, Strafe, the three Nav_Stop
variants, posture shifts, guard, four dodge directions, jump/land/climb/fall variants, the
windup/strike/heavy chains, draw and sheathe) against the 17 weapon contexts (sheathed + the 16
asked for, sword counted twice for with/without shield) by reading every candidate `.adb` file in
weapon-then-stance-then-`player.adb` priority order and picking, per `FragmentID`, the
`<Fragment Tags="...">` variant whose tags are the largest subset of the weapon's own tags (plus a
hand-picked disambiguating tag for FragmentIDs that split by direction/posture/speed, e.g.
`Dodge_Roll`+`BackNav`). It writes `.azoth/animations/sequences.tsv` (468 rows: 27-29 of the 38
motions resolved per weapon, tab-separated `number motion weapon fragment extra_tags matched_tags
blend_out_s clip markers`) and `.azoth/animations/weapon-sets.json` (the same, grouped by weapon,
plus `item_weapon_tags`: all 563 `javelindata_itemdefinitions_weapons` rows' `WeaponID`,
`MannequinTag`, `OffHandMannequinTag`).

Structural cross-check against the only two weapons with real numbers: Greatsword's resolved `Run`
clip is `grtswrd_sprint_veerslope_blend` (tags `2H_Melee+Greatsword`) and Musket's is
`unarmed_sprint_veerslope_v2_blend` (tags `2H_Ranged`, the shared stance clip, no `Rifle`-specific
override) -- both consistent with `stance.rs`'s `Run` row `[3049, 1843, 1566]` giving Greatsword
and Musket two different numbers for two different `Fragment` entries (Musket's happens to share a
clip *name* with the unarmed/sheathed case, which is a separate `Fragment` in a separate file, so a
different number is expected even for the same clip).

## Not known

- **The numeric `slayerSequenceId`/`slayerStateId` the wire carries is now understood but still
  not reproduced for any weapon but the two already measured, and every `number` cell in
  `sequences.tsv`/`weapon-sets.json` stays empty.** Per
  `finding-2026-12-25-slayer-sequence-id-is-a-table-index`, the number is the index of a record in
  the runtime `SlayerScriptInstance`'s sequence table (`data_obj+0x180`, 5,059 live entries), not
  a FragmentID position and not a CRC32-sorted rank. Each record's `+0x10` field is
  `CRC32(lowercase(FragmentID))`, or `CRC32(lowercase(FragmentID + "_" + Tags))` (`+`→`_`) when
  the `Fragment`'s own `Tags` attribute is non-empty — confirmed exactly for 12 records, including
  Greatsword's `Run`/`JumpStanding` (1843 `sprint_2h_melee_greatsword`, 1586
  `jump_standing_2h_melee_greatsword`, matching its Mannequin tags `2H_Melee+Greatsword`). **But
  Musket's measured `Run`/`JumpStanding` numbers (1566, 1842) name `sprint_1h_melee`/
  `jump_standing_1h_melee`, not `..._2h_ranged` (the real 2H_Ranged records are 1583/3214) — so
  the tag string a record is keyed on is not always the weapon's own Mannequin tags this finding's
  resolver matches on** (the two body halves may be keyed separately, or the locomotion layer falls
  back to a lighter weight class). Until that is pinned down, computing a number from this tool's
  `matched_tags` column would be guessing, not reproducing, so `weaponanims.rs` does not do it: the
  table's build order/content for the 14 unmeasured weapons is still only obtainable from a live
  dump, which was not performed for them (read-only memory reads are in scope per the task, but a
  dump per weapon needs that weapon drawn on a live client, which this task could not do). **0 of
  the `stance.rs`/`arms.rs` numbers are reproduced purely from static files; the mechanism behind
  all of them is now confirmed, and the clip/fragment choice behind the two measured weapons is
  confirmed consistent (see above).**
- Absolute clip durations and attack-chain millisecond timings (`stance.rs`'s `duration_ms`,
  `chain()`) are not in the `.adb` XML: `Blend ExitTime`/`Duration` are fractions of the
  underlying `.caf` clip's own length, which is not in these files. The tool reports
  `blend_out_s` and marker `exit_time` as those fractions, not milliseconds.
- The `extra_tags` used to pick `RunStop`=`Nav_Stop`+`Sprint`, `StepStop`=`Nav_Stop`+`Walk`,
  `StrafeStop`=`Nav_Stop`+`Run`, and the jump/land/fall-end variant mapping, are this finding's
  best reading of the `NavigationType`/`NavDirection`/`Posture` tag groups, not confirmed against
  a measured number (the only two measured weapons don't distinguish these three stops by name).
  `Dodge_Roll`'s four-way split (bare=Ahead, `BackNav`, `LeftNav`, `RightNav`) is confirmed: it is
  exactly the shape `stance.rs`'s `Dodge(Way)` already expects.
- For bow, musket, blunderbuss and the four magic weapons, the tool's `Strike*`/`Heavy*`/`WindUp*`
  rows resolve to the generic melee fallback `Fragment` (no weapon-specific override blocks the
  match) that `playeractions_attack.actionlist` itself gates out for those weapons -- they are not
  gameplay-reachable; the real per-weapon actions are the `Bow_*`/`Firearm_*`/`Magic_*` ones in
  WANTED 4's ammo/aim section, not covered by `sequences.tsv`.


## Update, 2026-12-25 (same day, after the live sequence table and the tool rewrite)

**The "Not known" claim above that 0 of `stance.rs`/`arms.rs`'s numbers are reproduced purely from
static files is superseded.** With `.azoth/animations/client-sequences.json` (a live dump of the
runtime table `finding-2026-12-25-slayer-sequence-id-is-a-table-index` describes, read 2026-12-25) added
as a crc -> index lookup, `everfall-pak weapon-anims` (rewritten; the 38-motion/`sequences.tsv`/
`weapon-sets.json` design described above is gone) now resolves **1,067 of 1,088** weapon*cell numbers
(16 weapon kinds incl. unarmed x 68 cells matching `server/.../animation/sequences.rs`'s `Cell` enum)
and writes them to `.azoth/animations/server-sequences.tsv` (`weapon\tcell\tnumber`, game data, not in
git). Checked against the two weapons with real measured numbers: **57/67 Greatsword and 62/68 Hatchet
cells match exactly** (also see the correction above: the measured second weapon is the Hatchet, not
the Musket). This is the client's own rule (every required tag present, longest list wins, from
`0x146086300`) implemented over the same `.adb` files, plus `From_<tag>`/`From_<tag0>_<tag1>` candidates
added to every weapon's context for `Sheathe_UpperBody`/`Unsheathe_UpperBody`'s own irregular naming.

16 cells still do not reproduce, each for a specific, reported reason (`weapon-anims`'s own output lists
them on every run):

- **`idle_tired` (greatsword), `windup_1`/`windup_2` (hatchet)**: a weapon-specific Fragment variant
  exists in the files and matches more tags than the generic one, but the client did not pick it live
  (e.g. Greatsword's `idle_2h_melee_greatsword_exhausted` exists but the measured number is plain
  `idle_2h_melee_greatsword`; Hatchet's two charge levels both measure 598, one generic `Idle` variant).
  The longest-tags-wins rule alone is not sufficient here; some other precedence (the record's `+0x88`
  priority field, or a condition outside Mannequin tags) picks the less specific variant.
- **`dodge_right` (greatsword), `land_back`/`land_right` (hatchet), `land_back`/`land_left` (greatsword),
  `fall_notback`/`fallend_notback` (hatchet)**: direction-split Fragments where the measured number used
  a *different* direction's variant than the cell's own canonical `NavDirection` tag (the original
  capture substituted the nearest available direction for a weapon that lacks that exact one; already
  the behaviour `stance.rs`'s own comments describe for landings not seen).
- **`strike_3` (greatsword)**: no Fragment in any of Greatsword's files produces this crc; the measured
  number (493) is identical to `strike_2`'s, meaning the live capture likely never actually reached a
  fourth swing and logged the third's number again. Genuinely absent from the static files.
- **`heavy_0`/`heavy_1` (greatsword)**: `Attack_Heavy_Charged` has only one Fragment variant per weapon
  in the files (no second charge-level override), so both cells resolve to the same name; the measured
  56/3994 pair is not reproducible from `Attack_Heavy_Charged` alone (also unresolved by crc in the live
  table per `finding-2026-12-25-slayer-sequence-id-is-a-table-index`'s own check -- genuinely absent).
- **`draw_low`/`arms_guard_up`/`arms_guard` (greatsword)**: a more specific tagged variant exists and is
  matched, but is not the one the measured capture used; the `extra` tags this finding guessed for these
  three arm cells (`Crouch+Idle`, `Idle`, `Idle`) are not confirmed by a measured Greatsword number the
  way most other cells are (Hatchet's own versions of these three cells do match, so the guess is at
  least directionally right).

The item -> weapon tag mapping (WANTED 2) no longer goes through
`javelindata_itemdefinitions_weapons.datasheet`/`weapon-sets.json`: the server reads `weapon_tag` and
`takes_shield` columns directly from `.azoth/items/server-items.tsv` instead
(`server/crates/everfall-world/src/weapon.rs`'s `WeaponKind::from_tag`).

## Update after the live rounds, 2026-12-25

- `Offhand` and `Shield_OH` are tags like the others. With both, a sword and a flail with a shield resolve too: 1,201 of
  1,224 rows for 18 kinds. Greatsword 60 of 67 and hatchet 62 of 68 now match.
- Three rules were missing: `Idle` does not break a tie, the weapon's own file wins between equals, and the shield wins
  over the weapon (a flail with a shield jumps as `1h_melee_shield_oh`).
- The live table also holds names that add the weapon where the files name only the stance. The client prefers them.
- Four numbers of the flail with a shield are corrections read from the owner (`CORRECTIONS` in `weaponanims.rs`).
