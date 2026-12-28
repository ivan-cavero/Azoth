---
id: pending-server-side-shots
title: The server decides every shot, with or without ammunition
area: combat
priority: normal
state: open
blocked_by:
system:
sources: [user request 2026-12-25, finding-2026-12-25-loaded-ammo-fields, run-20261225-shield-and-bag]
---

The official notes of Season of Opportunity say "Ammo has been removed for ranged weapons"
(https://www.newworld.com/en-us/game/releases/season-of-opportunity).

This client does not use up arrows or bullets, but shots must still be the
server's. Today the server sees the keys and does nothing with a shot: no projectile and no damage.

What the client shows about the original, by code and names (how its server checked a shot was never seen):

- The normal attack goes to the server as input frames (0x635). The client has no code that builds 0x63d FireProjectile.
- The server sends projectiles back: `OnServerSpawnAuthoritativeProjectile`.
- The loaded shots come from the server, and the client puts its own count back (`LoadedAmmoData rolledback`).
- `RequestSpreadshot` (0xa9f) is built by the client and answered by `OnServerSpreadshotProcessed`.

Ours is done when the server, from the keys alone:

1. keeps the loaded shots of each weapon and the state of the reload, by its own clock;
2. refuses a shot with an empty weapon, during a reload or faster than the weapon allows;
3. makes the projectile itself, from where it has the player, and decides the hit and the damage;
4. keeps ammunition endless, as the original (owner, 2026-12-25);
5. has a test for each: too fast, empty, another weapon in the hand, wrong place.

First: capture what leaves the client on one shot of bow, musket and blunderbuss (0x635 only, or 0xa9f and 0xafe too),
and read `MaxLoadedAmmo`, `AutoReloadAmmoSeconds` and `RangedAttackProfile` of each weapon.

## Progress (2026-12-25)

- Done (static, build 30fe6461): the 192-byte shot in list 2 of 0x635 has the same body and writer as 0x63d, with its
  25 field offsets and types; see [finding](../findings/2026-12-25-shot-record-and-ammo.md). Weapon values from the
  datasheet: Musket 1 loaded shot, Blunderbuss 2 and auto-reload 1.46 s, Bow 0 (arrow ammo), magic none.
  Reload actionlists use 1.0 s default and 0.66 s for 1H_Ranged; magic spends mana. The client has no builder for
  0x63d in this build.
- Not checked: the names of the shot fields (which float triple is start/direction/impact/normal, what the ids are),
  the reload input bit, whether auto-reload 1.46 s is the interval, and the range data in rangedattackdatabase.radb.
- Next question: which float triple and which ids are origin, direction, impact, normal, actor and attack/weapon.
  Live: dump the 192 bytes at writer 0x142a29470 for one shot of each weapon from known place/angle; read loaded
  ammo in PaperdollComponent while shooting/reloading; compare 0x635 bits for aim/reload/fire; check 0x63d/0xa9f/0xafe.
- Round 2 (static, [field meanings](../findings/2026-12-25-shot-field-meanings.md)): +0x10 origin, +0x20 unit
  direction, +0x40 ray impact, +0x30 candidate offset (not proven normal), +0x70 shooter identity, +0x98 ray-hit
  identity, +0xc8 aim candidate, +0x110 ranged profile key, +0x10c attack id, +0x114 event id, +0x50/+0x60 named
  identity. Still unproven: whether +0x30 is ever a normal; exact split of the three ids; +0x50/+0x60 object.
- Round 3 (static, [shot fields and radb](../findings/2026-12-25-shot-fields-radb.md)): +0x114 is the weapon item's
  damage-table row id (0x14368e6e0 fallback), +0x110 is the RangedAttackData profile key (vtable+0x300 lookup),
  +0x10c is the attack/action id with a weapon-type fallback; +0x30 is only the aim-candidate offset (candidate
  point - property vector) and is NOT proven to be a normal; +0x50/+0x60 come from the name-keyed dispatcher
  0x14031eb80 and their object type is still unknown. rangedattackdatabase.radb is parsed (AZ ObjectStream v3):
  Bow maxRange 100, Musket Basic 125, BlunderbussPrimaryFire 20 (hitScan 20, maxFalloff 2), Fireball 100 radius
  0.2; falloff/penetration/radius values per variant are in the finding; base damage is the +0x114 row, reload is
  still datasheet/actionlist only.
- Round 4 (static, [slice override and input bits](../findings/2026-12-25-shot-sliceoverride-and-input-bits.md)):
  +0x50/+0x60 are the 32-byte result of the name dispatcher 0x14031eb80 for RangedAttackContext.SliceOverride
  (r15+0x28; context 0x14a32a8b0); the concrete resolver type is unknown. +0x114 is DamageTableRow from the context
  with fallback 0x14368e6e0(weapon). +0x110 is RangedAttackName via vtable+0x300; +0x10c is action/attack id.
  +0x30 has a single writer 0x145c825e0 = candidate offset (xmm9-xmm6), zero without candidate, never proven normal.
  radb variant is selected by RangedAttackName; candidate names Basic/Basic_Ranged for Musket, BlunderbussPrimaryFire
  for Blunderbuss, Bow direct/Basic, not closed. InputName is CRC32 (0x1412f49b0) but 596 input-contract actions /
  160 defaultprofile actions do not match measured bits (block 126, attack 168/191, move 542/250/288/540).
- Next question: live-measure 0x635 bits for reload, aim (candidate 126) and fire; shoot +0x30 at wall vs actor; and
  dump the RangedAttackContext RangedAttackName/SliceOverride values for one normal shot of Bow, Musket and
  Blunderbuss to close the radb variant. Exact script: .azoth/tmp/prioridad/disparos.md 2.7.


## Round 5 (2026-12-26, static)

- Done (static, stock 30fe6461 and private 97f17 table dump;
  [finding](../findings/2026-12-26-ranged-aim-shoot-reload-static.md)): aim, shoot and reload
  sequences for bow, musket, blunderbuss and fire staff now have named fragment -> live sequence
  ids (e.g. bow aim 3301/421/4007, shoot 4963/4966/4967, reload 2205/4974; musket aim 4248/405/4028,
  shoot 962/2757, reload 4201/4205/1049; blunderbuss aim 4247/407/4026, shoot 1635/4179, reload
  4200/2677/1779; fire staff aim 447/1176, cast 1924/1986/1995). The owner's shoot/reload sequences
  (bow 4719; musket 73/887/1715; blunderbuss 96/95; fire staff 131/3949/3575) are still unnamed in
  the ADB-derived table. The client uses three layers for ranged: layer 0 full body (aim idle 4007 /
  4028 / 4026), layer 1 action state 32 shoot / 35 aim substate / 38 firearm reload, layer 2 AimPose
  state 45 (421/4169 etc); the server sends only layers 0 and 1. Inputs: mouse2 is both block and
  aim -> measured bit 126 is shared; mouse1 is attack/aim_shoot -> bits 168/191; R reload bit not
  measured and not in InputAction. `input_frame.rs` skips list 2 (and lists 1/3) and does not build
  a shot.
- Not checked live: reload bit (R), aim bit confirmation on ranged, list 2 bytes for each weapon from
  known place/angle, canonical names of the unnamed owner sequence ids, loaded-ammo registers and
  whether 1.46 s is the blunderbuss auto-reload interval, radb variant.
- Next live measurement (single round, probe existing input-timeline plus raw 0x635/list 2):
  1. Equip musket, hold RMB, press/release R, fire LMB, let auto reload run; record raw action bits
     each step to find the R bit and confirm aim uses only 126.
  2. Read owner layers 0..3 state+sequence on bow, musket, blunderbuss, fire staff for idle, RMB
     held (aim), one shot, second shot (empty/reload), R pressed and auto-reload done; map the unnamed
     ids 4719/73/887/1715/96/95/131/3949/3575 to state/layer/duration and dump the sequence record
     `+0x10` name CRC or live name if available.
  3. Dump the 192-byte list 2 entry for one shot of each weapon from a known place and angle facing a
     wall (and once at an actor) to confirm origin +0x10, direction +0x20, impact +0x40, profile +0x110,
     action +0x10c, damage row +0x114, shooter +0x70, and whether +0x30 is ever a normal.
  4. Check whether 0x63d/0xa9f/0xafe are absent in a normal shot, and read Paperdoll loaded-ammo
     registers before/after shot and reload plus the actual reload duration (1.0 vs 1.46 s).
  5. Dump RangedAttackContext RangedAttackName and SliceOverride for one normal shot of each weapon.
- Concrete next step: record that live round, then implement list 2 shot parsing in
  `everfall-wire::input_frame` and the ranged state/cells in the server animation model, keeping the
  server's own ammo/reload/clock as the only authority.

- 2026-12-26 live (ranged animation, [run](../runs/run-20261226-ranged-live.md)): server sends the
  third AimPose layer; other client sees musket aim (35:4248/45:405), aimed shot (35:1534/45:405) and
  reload (38:887/1715). Server does not yet read list 2 shot fields and owns no ammo/ray; next: parse
  list 2 per new frame id and add server ammo/reload/cooldown rules.
- 2026-12-28: the animation now counts shots as the owner's client shows them: musket reloads after 1, blunderbuss after 2, bow
  never ([finding](../findings/2026-12-28-observer-cast-clock-restarted.md)). It is only for the picture: no shot is refused and
  nothing is hit yet.
- 2026-12-28: the animation now keeps the magazine through a change of weapon and a put-away, loads a gun that was away for 1.75 s, and ignores R
  with a partly used magazine ([rules](../findings/2026-12-28-owner-action-rules.md)). Still only for the picture. **Others see no arrow or bullet
  leave**: the server sends no projectile, and that belongs here, not to the animation.
