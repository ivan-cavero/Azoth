---
id: finding-2026-12-25-shot-sliceoverride-and-input-bits
date: 2026-12-25
title: The shot's +0x50/+0x60 come from resolving RangedAttackContext.SliceOverride, +0x114 is DamageTableRow, and the input bit map is still unresolved
status: current
replaced_by:
evidence: [decompile, static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x635, 0x63d]
functions: [0x14256d960, 0x14256ccc0, 0x14031eb80, 0x14368e6e0, 0x145c825e0, 0x145bdeda0, 0x1425762a0, 0x1412f49b0, 0x142a26320, 0x142a26340, 0x142a28f30]
cards: [msg.action-list-receive-input-from-client]
runs: []
source: static analysis on build 30fe6461, zword/Ghidra and the ObjectStream radb parser
---

## Measured (build 30fe6461..., static)

- **RangedAttackContext fields (0x14256ccc0)**: +0x08 RangedAttackName, +0x10 DamageTableRow, +0x18 FireJoint,
  +0x28 SliceOverride, +0x68 ChargeValue, +0x64 AccuracyBonus, +0x60 UseRotationOffsetRange.
- **+0x50/+0x60**: 0x14256d960 passes **r15+0x28 = RangedAttackContext.SliceOverride** as the key string to the
  name dispatcher 0x14031eb80 (context 0x14a32a8b0, functor 0x1405715fc). 0x14031eb80 walks the TLS listener list
  and returns 32 B copied to B+0x50..+0x6f; only raw16 at +0x50 and u32 at +0x60 travel on the wire. The concrete
  resolver/object type was not identified. **Type of +0x50/+0x60: unknown.**
- **+0x114**: RangedAttackContext.DamageTableRow (+0x10) copied to B+0x114; when it is empty, 0x14368e6e0(clip)
  returns the weapon item's damage table row (reads obj+0x68; logs "Unable to retrieve the damage table row for
  item" if 0). So +0x114 is the damage table row id, not a generic event id.
- **+0x110**: RangedAttackName resolved to a numeric key in r14+0x118 and copied to B+0x110; used as the
  RangedAttackData profile key via vtable+0x300 lookup (0x14256db7f..89).
- **+0x10c**: attack/action id written at 0x14256ecbd (from vtable+0x250/0x278 or vtable_148256198::vfunc_16 for
  weapon type 3); fallback g_14a3fcad8/g_14a3fcadc only if the name resolver returned empty and id==0.
- **+0x30**: only writer is 0x145c825e0 copying entry+0x40 of the 0x60-byte candidate entry from 0x145bdeda0,
  where entry+0x40 = candidate_point - property_vector (xmm9 - xmm6). With no candidate the constructor 0x1425762a0
  leaves 0. No writer stores a surface normal and no validator checks unit length. Measured as candidate offset;
  whether it is ever a normal is still unproven (needs live wall/floor shot).
- **radb variant selection**: RangedAttackName (B+0x110) selects the RangedAttackData entry; radb has direct entries
  (Bow, Fireball, Fireball_Lob) and named variant maps (Bow, Musket, Blunderbuss, magic). Candidate normal-shot
  variants by name/ADS/clip: Musket Basic vs Basic_Ranged; BlunderbussPrimaryFire or BlunderbussPrimaryFire_Spread
  (ADS variants); Bow direct or Basic. The exact action clip/clip property value was not read from the
  actionlist XML, so the variant used by a normal shot is **not closed**.
- **Input bits**: InputName strings are hashed with 0x1412f49b0 = CRC32 over lowercased ASCII (init 0xffffffff,
  xor 0xffffffff). research/derived/input-contract.json lists 596 actions and defaultprofile.xml has 160; their
  index does not match the measured 0x635 bits (block 126, attack pressed/held 168/191, move forward/back/left/right
  542/250/288/540). No static mapping from InputName to the 0x635 bit position was found.

## Inferred

- +0x50/+0x60 are an opaque resolver result for SliceOverride (raw16+u32); keep opaque until the resolver type is
  known. +0x114 should be validated against the equipped weapon's damage row; +0x110 against the attack name.
- The server must not read +0x30 as a normal. Input bits for reload, aim (candidate 126) and fire remain live-only.

## Not known / not tested

- Concrete resolver/object type behind 0x14031eb80 for SliceOverride.
- Whether +0x30 is ever a normal in a wall/floor shot (live).
- Exact radb variant a normal shot selects (clip property / live dump).
- Static bit indices for reload, aim_draw_active_virtual and attack_primary: only live key-press measurement.

## Server consequence

The client sends slice-override resolution raw16+u32 at +0x50/+0x60 (unused by server until typed), DamageTableRow
at +0x114 (use for damage row lookup; fallback is the weapon row's id), RangedAttackName/profile key at +0x110
(validate against the weapon profile and attack variant), and attack/action id at +0x10c. It must dedupe list 2
by frame id, keep its own ammo/reload/projectile/damage, ignore +0x30 as normal, and not rely on any static bit
mapping yet; reload/aim/fire bits are live measurements. Tests: wrong damage row, wrong profile, +0x50/+0x60
opaque, +0x30 not normal, repeated frame.

