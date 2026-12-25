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
