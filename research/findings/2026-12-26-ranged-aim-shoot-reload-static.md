---
id: finding-2026-12-26-ranged-aim-shoot-reload-static
date: 2026-12-26
title: Ranged aim, shoot and reload use three client layers, named sequence ids and the shared block/aim input bit; list 2 is skipped by the server
status: current
replaced_by:
evidence: [static-data, live, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033, 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x635, 0x63d]
functions: [0x142a29470, 0x14487dc90, 0x142a26320, 0x14256d960, 0x1425785b0, 0x145c825e0]
cards: [msg.action-list-receive-input-from-client, field.shot.origin, field.shot.direction, field.shot.ray-impact, field.shot.aim-candidate-offset, field.shot.shooter-identity, field.shot.ray-hit-identity, field.shot.aim-candidate-identity, field.shot.slice-override, field.shot.ranged-attack-profile-key, field.shot.attack-id, field.shot.damage-table-row]
runs: [run-20261225-weapon-animations, run-20261224-input-timeline]
source: read-only static analysis (2026-12-26) of stock 30fe6461 .adb XML, .azoth/animations/client-sequences.json, research/pending and existing run logs; no live client, probe or server edit
---

## Question

Which aim, shoot and reload sequences/states exist by weapon, which 0x635 input bits and
actions carry aim, reload and fire, what is the shot body in list 2 / 0x63d, and what is the
smallest server model that can later show remote aim, shoot and reload correctly?

## Measured (static and existing logs)

Client builds: stock `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`
(`.adb` names, packet code and input contract) and private-patched
`97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`
(`client-sequences.json` table dump and the 2026-12-25 run logs). No new live probe ran on
2026-12-26; the owner-layer numbers below were re-read from
`.azoth/logs/runs/run-20261225-weapon-animations/r1-A.json`, `r1-B.json`, `r2-A.json`,
`r3-B.json`.

### (a) Layers, states and named sequence ids

- The client's `player` script has four layers. In the live logs the local player uses
  layer 0 (full body / idle/move), layer 1 (weapon action, state 44 `Free` when idle),
  layer 2 (`AimPose`, state 45) and layer 3 empty. The server's pose only carries
  `full_body` and `upper_body` and `server/crates/everfall-world/src/remote.rs` writes
  only ALC layers 0 and 1; layer 2 is never sent to observers.
- `playermalecontrollerdefs.xml` gives the scopes: `Aim` = `AimBlend`;
  `Bow_Aim_UpperBody` / `Bow_Shoot_UpperBody` / `Bow_Shoot_Charged` /
  `Bow_Shoot_HipFire` = `UpperBody+Weapon` or `FullBody+Weapon`;
  `Firearm_Aim_UpperBody` = `UpperBody`; `Firearm_Shoot_Primary` = `FullBody+Weapon`;
  `Firearm_Shoot_HipFire` = `UpperBody+Weapon`; `Firearm_Reload_Start/Loop/Finish_*`
  = `UpperBody+Weapon` (or prone variants). `playeractions_aim.actionlist` has the
  one action `AimPose` with `FragmentName="Aim"`.
- Named sequence ids below are canonical `FragmentID + "_" + Tags` names lowered and
  hashed to the live sequence table (`client-sequences.json`); sizes are exact from the
  `.adb` fragments and actionlist XML. Fire staff is the weapon whose datasheet
  `RangedAttackProfile` is `FireBall`; magic weapons have no loaded ammo or reload.

| Weapon | Role / fragment (canonical name) | Seq id | Table tag bits |
| --- | --- | ---: | --- |
| Bow | layer0 aim idle `idle_bow_aim` | 4007 | 0110 |
| Bow | layer2 aim `aim_bow_aim` / `aim_bow_aim_idle` / `aim_bow_hipaim` | 420 / 421 / 4169 | 0110 / 011053 / 1051 |
| Bow | layer1 ready/aim/lower `bow_readyweapon_upperbody_bow` / `bow_aim_upperbody_bow` / `bow_lower_upperbody_bow` | 2224 / 3301 / 2957 | 10 |
| Bow | shoot `bow_shoot_upperbody_bow` / `bow_shoot_hipfire_bow` / `bow_shoot_charged_bow` | 4963 / 4966 / 4967 | 10 |
| Bow | empty `bow_empty_upperbody_bow` / `bow_empty_hipfire_bow` | 1580 / 4985 | 10 |
| Bow | reload `bow_reload_upperbody_bow` / `bow_reload_charged_upperbody_bow` / exhausted variants | 2205 / 4974 / 4805, 3056 | 10 |
| Musket | layer0 aim idle `idle_2h_ranged_aim` | 4028 | 016F |
| Musket | layer2 aim `aim_2h_ranged_aim` / `aim_2h_ranged_aim_idle` / `aim_2h_ranged_hipaim` | 404 / 405 / 415 | 016F / 01536F / 516F |
| Musket | layer1 ready/aim/lower `firearm_readyweapon_upperbody_2h_ranged` / `firearm_aim_upperbody_2h_ranged` / `firearm_lowerweapon_upperbody_2h_ranged` | 3543 / 4248 / 3526 | 6F |
| Musket | shoot ADS `firearm_shoot_primary_upperbody_2h_ranged_aim`; hipfire `firearm_shoot_hipfire_2h_ranged`; dryfire `firearm_shoot_dryfire_2h_ranged` | 962 / 2757 / 2327 | 016F / 6F / 6F |
| Musket | reload start/loop/finish `firearm_reload_{start,loop,finish}_upperbody_2h_ranged` | 4201 / 4205 / 1049 | 6F |
| Blunderbuss | layer0 aim idle `idle_2h_ranged_blunderbuss_aim` | 4026 | 010F6F |
| Blunderbuss | layer2 aim `aim_2h_ranged_blunderbuss_aim` / `aim_2h_ranged_blunderbuss_aim_idle` / `aim_2h_ranged_blunderbuss_aim_shoot` | 406 / 407 / 408 | 010F6F / 010F536F / 010F6F78 |
| Blunderbuss | layer1 ready/aim/lower `firearm_{readyweapon,aim,lowerweapon}_upperbody_2h_ranged_blunderbuss` | 4224 / 4247 / 4240 | 0F6F |
| Blunderbuss | shoot ADS `firearm_shoot_primary_upperbody_2h_ranged_blunderbuss_aim`; hipfire `firearm_shoot_hipfire_2h_ranged_blunderbuss` | 1635 / 4179 | 010F6F / 0F6F |
| Blunderbuss | reload start/loop/finish `firearm_reload_{start,loop,finish}_upperbody_2h_ranged_blunderbuss` | 4200 / 2677 / 1779 | 0F6F |
| Fire staff | layer2 aim `aim_magicstaff_aim_fire` / `aim_magicstaff_aim_fire_idle` | 447 / 1176 | 01285B / 0128535B |
| Fire staff | ready/lower `magic_readyweapon_magicstaff_fire` / `magic_staff_readyweapon_magicstaff_fire` / `magic_lowerweapon_magicstaff_fire` | 2206 / 2396 / 2001 | 285B |
| Fire staff | primary cast `magic_cast_primary_magicstaff_fire` / `_c1` / `_c2`; heavy `magic_staff_cast_heavy_magicstaff_fire` / `_charged` | 1924 / 1986 / 1995; 1983 / 1977 | 285B |

- **States seen in the existing owner logs (number measured, role inferred from the
  actionlist and the named sequence that shares the layer):**

| State | Layer | Role (inferred) | Live examples (weapon: sequence) |
| ---: | --- | --- | --- |
| 30 | 0 | Idle | bow 4008 `idle_bow` -> 4007 `idle_bow_aim`; musket 604 `idle_2h_ranged` -> 4028; blunderbuss 2349 `idle_2h_ranged_blunderbuss` -> 4026; fire staff 917 `idle_magicstaff_fire`; block 3980 `idle_magicstaff_blocking` |
| 32 | 1 | ranged shoot / hipfire | bow 4719; musket 73; blunderbuss 96; fire staff 131, 3949, 3575 (all four are **unnamed** in the ADB-derived name table) |
| 35 | 1 | bow aim-charge / firearm aim-shoot substate | bow 2224 -> 3301 -> 2957; musket 3543 -> 4248 -> 3526; blunderbuss 4224 -> 4247 -> 4240 (all named above) |
| 38 | 1 | firearm reload substate after a shot | musket 887 then 1715 (two unnamed sequences, ~0.6 s + ~0.9 s); blunderbuss 95 (unnamed, ~0.6 s) |
| 45 | 2 | `AimPose` (`Aim` fragment) | bow 421 while RMB held, 4169 `aim_bow_hipaim` during shot; musket 405 while RMB held, 415 during shot; blunderbuss 407 while RMB held, 415 during shot |
| 36 | 1 | block (`Guard`) | fire staff 4994 -> 4600 while RMB held; melee block |

- Measured layer-0 aim idle for bow/musket/blunderbuss and the AimPose layer 2 are
  distinct from layer 1. The fire staff right button produced state 36 block, not state 35
  or 45; aim (ADS) as in the actionlists applies to bow/musket/blunderbuss, not to the
  fire staff primary cast.
- The owner shoot/reload sequences (bow 4719; musket 73/887/1715; blunderbuss 96/95;
  fire staff 131/3949/3575) have no canonical fragment name in the 5,059-entry table's
  ADB-derived name map (`sequence-names.tsv`), although their tag bits match the weapon
  stance exactly. 702 of the 5,059 table entries have no ADB-derived name; these are among them. Why the live
  table holds a record whose CRC matches no loaded `.adb` canonical name is unknown.

### (b) 0x635 input bits and what the server parses

- `defaultprofile.xml` maps the physical keys: `mouse1` = `attack_primary`,
  `attack_shoot`, `aim_shoot_depressed/hold/release`; `mouse2` = `block`,
  `block_depressed` **and** `aim_draw`, `aim_draw_press/release`; `r` = `reload`
  (press only). There is no separate aim key; the same physical mouse2 action bit is
  interpreted by the client as Block for melee and as Aim for ranged weapons.
- Measured one-key bits (`run-20261224-input-timeline`): `AttackPressed=168`,
  `AttackHeld=191` (mouse1), `Block=126` (mouse2). Thus fire uses 168/191 plus the shot
  claim in list 2 of the same frame; aim uses the same bit 126 as block; the reload key R's
  bit was not measured and is not named.
- Server parsing today (`server/crates/everfall-wire/src/input_frame.rs`,
  `input_action.rs`): reads up to 19 action words into `InputActions`, exposes 18 named
  `InputAction` values (`Forward 542`, `Back 250`, `Left 288`, `Right 540`,
  `AttackPressed 168`, `AttackHeld 191`, `Block 126`, `Crouch 56`, `Prone 182`,
  `Walk 313`, `Jump 184`, `Dodge 322`, `Inventory 371`, `Sheathe 428`,
  `FirstWeapon 456`, `SecondWeapon 205`, `ZoomIn 237`, `ZoomOut 219`). Unknown bits are
  kept in the bit array but have no accessor. `block` is applied unconditionally as
  Guard; `AttackPressed/Held` only starts a melee `WindUp` (ranged/magic weapons are
  explicitly excluded in `animation.rs`); no reload action exists.
- `input_frame.rs` steps over all three hit lists with fixed sizes `[104, 192, 96]` and
  discards them (`for _ in 0..count { reader.take(...) }`). It does not construct a shot
  from list 2.

### (c) Shot body in list 2 / 0x63d

- Same 192-byte body and writer `0x142a29470`; `0x63d` writer is `0x14487dc90`, and the
  0x63d body is list 2's entry behind the shared message head. This client never builds
  0x63d; it sends the shot in list 2 of 0x635. (See findings 2026-12-25-shot-record-and-ammo,
  -shot-field-meanings, -shot-fields-radb, -shot-sliceoverride-and-input-bits.)
- Wire order (25 members, big-endian, 192 bytes):
  `f32x3 +0x10` origin; `f32x3 +0x20` unit direction; `f32x3 +0x30` aim-candidate
  offset (not a proven normal); `f32x3 +0x40` simple-ray impact; `raw16 +0x50` +
  `u32 +0x60` SliceOverride resolution (opaque); `raw16+u64 +0x80/+0x90` shooter
  identity; `raw16+u64+u64 +0xa8/+0xb8/+0xc0` ray-hit identity and local key;
  `raw16+u64 +0xd8/+0xe8` aim-candidate identity; `u64+u64 +0xf0/+0xf8`; `f32
  +0x100` (default -1, range [-1, FLT_MAX]); `f32 +0x104/+0x108` (>=0); `u32 +0x10c`
  attack/action id; `u32 +0x110` RangedAttackName/profile key; `u32 +0x114`
  DamageTableRow; four `u8 +0x118..+0x11b` (three bool 0/1, `+0x11a` default 0xff).
- All named fields have concept cards `field.shot.*`; `+0x30` is explicitly the
  aim-candidate offset, not a proven normal; `+0x50/+0x60` stay opaque.
- Other 0x635 lists are not shots: list 1 is 104 bytes, list 3 is 96 bytes. The 0x63d
  FireProjectile body is same-shaped but this build has no builder for it.

## Inferred

- Server needs a three-layer ranged pose, not the current two: layer 0 full body with
  aim-tagged idle/move cells, layer 1 ranged action state (32 shoot, 35 aim substate, 38
  reload substate), and layer 2 AimPose state 45 with its `Aim`/`AimPose` sequences. The
  wire ALC state has four layer slots; only `full_body`/`upper_body` are set and sent today.
- For bow/musket/blunderbuss, mouse2 bit 126 must mean Aim hold in a ranged stance and
  Block in melee; it must not trigger Guard for ranged. Fire staff right button stayed
  Block in the log, so do not route every `is_ranged_or_magic` weapon to Aim.
- Fire uses AttackPressed 168 with the list 2 shot entry for that new frame id; the server
  should ignore list 2 as permission and use its own ammo/reload/cooldown state and ray,
  deduping shots by frame id because 0x635 repeats old frames.
- The unnamed owner shoot/reload sequence ids are real live table indexes but cannot be
  derived from `.adb` names alone; the server's sequence table should keep them as live
  measurements until the record canonical names are dumped, while the named actionlist
  fragments above are available for the aim/ready/shoot/reload cells.
- Reload timing: datasheet gives Musket MaxLoadedAmmo 1, Blunderbuss 2 with
  AutoReloadAmmoSeconds 1.46, Bow 0 (arrow ammo); actionlist gives ReloadTime 1.0 s
  default and 0.66 s for 1H_Ranged. Whether 1.46 is the auto-reload interval and whether
  1.0 or 0.66 applies to 2H firearm reload is still unmeasured.

## Not tested

- No live client/probe was run on 2026-12-26 (EAC was not involved); no server code was
  changed. The R key reload bit, aim bit confirmation, list 2 bytes from a known
  place/angle, loaded-ammo register values/timing, and the canonical names of measured
  unnamed sequence ids remain unmeasured live.
- Whether the remote client needs layer 2 AimPose explicitly or shows aim from layer 1
  alone; whether +0x30 is ever a surface normal on a wall/floor shot; which radb variant a
  normal shot selects; whether AutoReloadAmmoSeconds 1.46 is the reload interval; and
  whether the client ever sends 0x63d/0xa9f/0xafe in a normal shot.

## Server consequence

Minimal model before any projectile/damage work:

1. Parse list 2 of every new 0x635 frame into a typed shot (origin, direction, ray impact,
   shooter identity, profile key, action id, damage row; keep +0x30/+0x50/+0x60 opaque) and
   expose it on `InputFrame`, deduped by frame id alongside the existing frame dedupe.
2. Keep per-player aimed/loaded-ammo/reload/cooldown state by weapon slot and server
   clock. Treat bit 126 on bow/musket/blunderbuss as Aim hold, not Block; use AttackPressed
   168 to accept a shot; add the R reload bit after measuring it; reject empty, in-reload,
   too-fast and wrong-weapon shots. Magical weapons have no loaded ammo/reload and spend
   mana.
3. Extend the replicated pose to three layers (0 full body with aim-tagged layers, 1 ranged
   action state 32/35/38 with named ready/aim/shoot/reload cells, 2 AimPose state 45 with
   Aim/AimPose sequences). Use the named ids above; keep unnamed live ids only as measured
   cells until their record names are known.
4. Test with two clients side by side, both directions, pictures at full size: hold aim,
   one shot, multiple shots, reload key and auto reload, weapon change during reload, and
   a shot with empty chamber. Only after the pose matches should the server own the
   projectile, hit and damage.
