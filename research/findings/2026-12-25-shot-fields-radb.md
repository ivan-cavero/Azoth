---
id: finding-2026-12-25-shot-fields-radb
date: 2026-12-25
title: The shot's +0x30 is the aim-candidate offset, +0x114 is the weapon damage row, and rangedattackdatabase.radb gives the ranged profiles
status: current
replaced_by:
evidence: [decompile, static-data]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x635, 0x63d]
functions: [0x14256d960, 0x145c825e0, 0x145bdeda0, 0x14031eb80, 0x14368e6e0, 0x145cb3440, 0x145beff20, 0x1425762a0, 0x1425785b0, 0x14460d5e0, 0x142a29470, 0x14487dc90]
cards: [msg.action-list-receive-input-from-client]
runs: []
source: .azoth/tmp/prioridad/disparos.md round 3 and static parse of rangedattackdatabase.radb on build 30fe6461
---

## Measured (build 30fe6461..., static)

- **+0x30** is written only by 0x145c825e0: `[B+0x30] = [entry+0x40]` where entry is a 0x60-byte aim candidate from
  0x145bdeda0 and entry+0x40 = `candidate_point - property_vector` (`xmm9 - xmm6`); if no candidate is found the
  constructor 0x1425762a0 leaves it 0. Nothing writes a surface normal there and no validator checks unit length.
  "candidate offset" is measured; "normal" is still unproven.
- **B+0x10c**: `edi` written at 0x14256ecbd. It is the attack/action id from the clip's weapon path
  (vtable+0x250/0x278, or vtable_148256198::vfunc_16 for weapon type 3); only if the name resolver returned empty
  and `edi==0` does 0x14256ed72 store the weapon-type fallback `g_14a3fcad8` (type 2) or `g_14a3fcadc` (type 1).
- **B+0x110**: `[r14+0x118]` written at 0x14256ecdb, earlier loaded from `[r15+8]` at 0x14256db14..34; it is the
  key passed to vtable+0x300 to resolve the RangedAttackData profile (0x14256db7f..89).
- **B+0x114**: `[rsp+0x70]` written at 0x14256ecc7. It comes from `[r15+0x10]`; when that shared value is empty,
  0x14256dd12 calls 0x14368e6e0(clip, out), which reads `*(u32*)(obj+0x68)` and logs "Unable to retrieve the
  damage table row for item" if 0. It is the weapon item's damage table row id, not a generic event id.
- **+0x50/+0x60**: 0x14256ed4a calls 0x14031eb80 with key string `r15+0x28` (empty -> 0x147ef9938), context
  0x14a32a8b0 (12-byte records) and functor 0x1405715fc (vtable+0x68). The returned 32 bytes are copied to
  B+0x50..+0x6f (only raw16 at +0x50 and u32 at +0x60 travel on the wire). 0x14031eb80 iterates a TLS listener
  list and returns a listener's 32-byte result; it has 144 call sites and no concrete resolver type was named.
  **The object type of +0x50/+0x60 is unknown.**

## Measured (rangedattackdatabase.radb)

- Source: `SharedDataStrm-part7.pak|sharedassets/genericassets/rangedattackdatabase.radb`, crc e1e0358a,
  file sha256 F9C831DB94072CDCD56DCFAACFFADF3073C7D849338650168AB142BDD15FC6E0 (21191 B, method 15). 20-byte AZCS
  header + zlib -> 968438 B, sha256 068BD1151B2B8DF393393E42EB5A18BDDA4966BF4B250EA0C11A7AFC162304D4.
- Format: AZ ObjectStream v3 (5-byte header 00 00 00 00 03); UUID `ea2c3e90-afbe-44d4-a90d-faaf79baf93d` = f32
  big-endian, `a0ca880c-...` = bool, `8379eb7d-...` = vec3. RangedAttackData is the 49-child object described by
  0x145cb3440: field order is m_isHitScan, m_maxRange, m_projectileRadius, m_projectileHitScanRange,
  m_projectilePenetrationDepth, m_projectileAccelDelayDist, m_projectileDamageFalloffDist,
  m_distForProjectileDamageFalloffMax, pitch/yaw offsets, delays, m_hitRate, m_projectileDamageMaxFalloff, flags,
  m_characterOffset, m_collideWithFilterStr, m_tracerEffectsByEffect, m_distanceAccuracyCurve,
  m_arcTrajectorySettings, m_soundRadius, m_aimJoint, m_bounce..., m_spreadshotConfig, m_combatSettingsId.
  The database is keyed by name; some profiles are direct (Bow, Fireball, Fireball_Lob), while Bow, Musket,
  Blunderbuss and magic have named variants (map key -> RangedAttackData). Which variant a normal player shot
  uses is not yet measured.
- Values measured (f32, big-endian on disk):

| Profile / variant | maxRange | radius | hitScanRange | penetration | accelDelay | falloffDist | falloffMaxDist | maxFalloff | hitScan | notes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Bow (direct) | 100 | 0.1 | 100 | 0.2 | 0 | 100 | 100 | 1 | 0 | collideFilter Empty; predAccel (0,0,0) |
| Bow / Basic | 100 | 0.15 | 2 | 0.2 | 5 | 30 | 80 | 1 | 0 | Basic_Heavy radius 0.275; PenetratingShot maxRange 50, accelDelay 30..100, hitRate 1000 |
| Musket / Basic | 125 | 0.15 | 2 | 0 | 0 | 40 | 200 | 1 | 0 | hitRate 1000; collideFilter PhysicsParticles_StaticsAndDynamics |
| Musket / Basic_Ranged | 125 | 0.15 | 2 | 0 | 0 | 40 | 125 | 0.5 | 0 | hitRate 100 |
| Musket / ChargedShot | 125 | 0.25 | 2 | 0 | 0 | 40 | 125 | 1 | 0 | CleanPowder/PowerRange same main numbers |
| Blunderbuss / BlunderbussPrimaryFire | 20 | 0 | 20 | 0 | 0 | 20 | 20 | 2 | 1 | slotAlias 44 |
| Blunderbuss / BlunderbussPrimaryFire_Spread (and ADS/variants) | 14 | 0 | 14 | 0 | 0 | 14 | 14 | 2 | 1 | slotAlias 44 |
| Fireball (direct) | 100 | 0.2 | 100 | 0 | 0 | 100 | 100 | 0 | 0 | characterOffset (0,1,0.7); collideFilter PhysicsParticles_StaticsAndDynamics; predAccel (0,0,-9.8) |
| Fireball_Lob (direct) | 100 | 0.2 | 100 | 0 | 0 | 100 | 100 | 0 | 0 | applyRelativeHorzAccel = 1; slotAlias 46 |

- **Damage** is not a scalar in RangedAttackData: it stores falloff distances/multipliers and a combat settings id;
  base damage is the weapon item's damage table row (the row id is +0x114 above). **Reload** is not in this
  database either: from the weapon datasheet, Musket MaxLoadedAmmo 1, Blunderbuss 2 with AutoReloadAmmoSeconds
  1.46, Bow 0; reload actionlists 1.0 s default / 0.66 s for 1H_Ranged.
- Reproduce: `.azoth/tmp/radb_prof.rs` (Rust, no Python) parses ObjectStream and prints the 49 fields per variant;
  the raw decompressed file is `.azoth/tmp/radb.raw`.

## Inferred

- The server should use +0x110 as the profile key and +0x114 as the damage row id; +0x10c is the action/attack id.
  It should look up the ranged profile by (profile key + attack variant) and check reach/falloff/penetration/hitScan.
- +0x30 can be stored as a client hint, but not consumed as a surface normal; +0x50/+0x60 stay opaque until the
  resolver is named. Falloff formula (how m_projectileDamageFalloffDist and m_distForProjectileDamageFalloffMax are
  applied) is not yet read, so only the distances are claimed.

## Not known / live

- Reload input bit and aim input bit (candidate 126) in 0x635: not established statically; the actionlist names
  `reload` and `aim_draw_active_virtual` are mapped to input bits only in runtime input state.
- Whether +0x30 is ever a normal against wall/floor (static writer says candidate offset; needs live wall shot).
- Which named variant (e.g. Musket Basic vs Basic_Ranged, BlunderbussPrimaryFire) a normal shot selects, and exact
  meaning of +0x50/+0x60 resolved object.

## Server consequence

Client claim: list 2 of 0x635 (deduped by frame id) carries origin +0x10, unit dir +0x20, candidate offset +0x30,
ray impact +0x40, profile key +0x110, action id +0x10c, damage row +0x114, owner identity +0x70. The server owns
ammo/reload/damage/projectile and validates the origin/direction and profile key; it must never accept +0x30 as a
normal or expect 0x63d. It needs the radb profile values above (falloff distances, radius, hitScan, penetration,
range) and the weapon row id for damage, then tests: wrong profile for weapon, wrong damage row, range beyond
maxRange, empty loaded weapon, and repeated frame dedupe. Pending: bits reload/aim live, +0x30 wall shot,
resolver of +0x50/+0x60, variant selection.

