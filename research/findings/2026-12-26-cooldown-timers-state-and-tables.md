---
id: finding-2026-12-26-cooldown-timers-state-and-tables
date: 2026-12-26
title: CooldownTimersComponentReplicatedState repeats three identical 98-ability arrays; cooldown, mana and stamina tables and actionlist gates are exact
status: current
replaced_by:
evidence: [decompile, capture, static-data, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: [0x8, 0x635, 0xcb4]
functions: [0x146807cb0, 0x146842bf0, 0x14677d970, 0x1468d84e0, 0x1468d8620, 0x146563690, 0x146563810, 0x146563500, 0x14666e380, 0x1466a1380, 0x1466f5290]
cards: []
runs: []
source: static analysis 2026-12-26 of stock build 30fe6461, spawn wire-bodies.json, Zword decompilation and everfall-pak datasheet extraction
---

## Measured

Build `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`.

### Spawn fragment

`CooldownTimersComponentReplicatedState` is spawn fragment key 45, type 2932 (GUID
`6D45EB20-95FE-4420-96C5-3F9367A3FC5C`), 5910 payload bytes in
`research/fixtures/wire/wire-bodies.json` wire 8.

- byte 0: group mask `01`
- byte 1: member mask `67` (members 0, 1, 2, 5, 6)
- offsets 2..5893: three byte-identical 1964-byte blocks at offsets 2, 1966 and 3930.
  Each block starts with `00 01 06 62` (`00 01 06` prefix, count `0x62` = 98), then 98
  records of 20 bytes:
  - u32 BE key = `CRC32(lowercase(AbilityID))`; all 98 keys match all 98 rows of
    `javelindata_cooldowns_player` exactly;
  - 16 bytes = two u64 BE values, both `1` in all 98 records in all three blocks.
- offsets 5894..5909: 16 bytes `18 ac 02 96 ef 2c 2a c0 18 ac 9f c0 11 cb f3 00`,
  not parsed.

The repeated blocks account for `2 + 3 * (4 + 98 * 20) + 16 = 5910` exactly.

Cooldown payloads in the client do not use `0x9d2`/`0x183a`/`0x18ae`: those wire names are
`BotTaskRadCapOnHitch`, `InitMsg` and `BotConditionalIfComparison` respectively (see
`finding-2026-12-26-ability-and-mastery-message-layouts`).

### Cooldown component code

- `CooldownTimersComponent::InitCooldowns()` decompiles at `0x146842bf0`. It reads rows
  from the cooldown data table (four fetched fields), special-cases ability ids
  `0xcad46e95`, `0x53dd3f2f`, `0x24da0fb9`, and writes three input-button indexes at
  component `+0x5d4`, `+0x5d8`, `+0x5dc` through `0x14677d970`; failure logs
  `"CooldownTimersComponent::InitCooldowns() failed to find inputButtonIndex %d %d %d!"`.
- `CooldownTimersComponentServerFacet::ReduceCooldownsAll` (`0x1468d84e0`) and
  `ReduceCooldownsById` (`0x1468d8620`) reject non-negative
  `percentOfBaseCooldown` with strings saying it must be a negative number.
- `0xcb4` `CooldownTimersComponentClientFacet_ClientSyncServerState` writer
  `0x146563690`, reader `0x146563810`, apply `0x146563500`. Writer = shared head then
  `0x14666e380`, which copies through `0x1466f5290` and serializes with generic helper
  `0x144426e40`; reader mirrors it. The body is a large component-state struct, not a flat
  scalar; its fields and clock are not decoded.

### Data tables

| Table | Rows | Measured content |
| --- | ---: | --- |
| `javelindata_cooldowns_player` | 98 | `AbilityID`, `Time` (seconds as integer), `MinTime`, `WeaponTag`; e.g. `Ability_Sword_ReverseStab` 20, `WhirlingBlade` 15, `Rush` 20, `Bash` 25, `FinalStand` 35, `LeapingStrike` 18; `Ability_Firestaff_FlameThrower` 8; `Ability_Rapier_Slash` 6 |
| `javelindata_manacosts_player` | 43 | `CostID`, `ManaCost`, `DevHelper_Legend`; e.g. `FireStaff_PillarOfFire` 15, `FireStaff_Storm` 25, `FireStaff_FlameThrower` 2.5, `LifeStaff_TouchOfLife` 25, `LifeStaff_Beacon` 35 |
| `javelindata_staminacosts_player` | 81 | `CostID`, `StaminaCost`, `Category`; `Dodge`, `Dodge_Roll`, `Dodge_Roll_Fast` 45, `Dodge_Roll_Slow` 50, `Dodge_Prone` 45; most attacks 0 |
| `javelindata_weaponmastery` | 20 | rank table rows 0..19, `MaximumInfluence` 10..8000, `AzothRespecCost` 0..50 |
| `javelindata_progressionpools` | 36 | weapon pools `PointCap` 20, `VersionNumber` 0..6 |

The three decoded actionlist families (`playeractions_ability_*.actionlist`,
`playeractions_attack/archery/firearms/global`, 40 files under `.azoth/tmp/al`) use these
gates and activities: 122 `SetCooldownTimer`, 245 `IfCooldownTimer`, 95 `IfManaCost`,
13 `IfManaValue`, 21 `IfStaminaValue`, and 134 `PerformActiveAbility` occurrences. Ability
actions call `SetCooldownTimer` with `AbilityID="Ability_..."` and
`SlotToCheckAlias="ACTIVE_MAIN_HAND_WEAPON"`, optionally
`CheckForFreeCooldown="true"` or `IndefiniteCooldown="true"`; activation conditions use
`<Not><IfCooldownTimer AbilityID="..."/></Not>` and
`<IfManaCost CostID="..." SlotToCheckAlias="ACTIVE_MAIN_HAND_WEAPON"/>`. Active ability
rows in `javelindata_ability_*` carry `CooldownId` and occasionally `UISpellForManaCheck`
(used by `IfManaCost`). Some active rows omit `CooldownId` (e.g. Musket `PowderBurn`,
`StickyBomb`, Firestaff `Fireball` in the extracted rows), so the cooldown table is the
authoritative 98 ability list, not the ability table's `CooldownId` alone.

## Inferred

- The replicated state contains three parallel 98-ability cooldown arrays; because
  all three capture copies are byte-identical with values `(1, 1)`, the capture cannot
  tell which array corresponds to active timers, persistent timers, or general cooldowns.
  The 16 trailing bytes are likely two 8-byte members (bits 5/6), but not parsed.
- The server must start cooldowns by `AbilityID` using the `Time` column (and honor
  `MinTime` if later confirmed) and apply mana/stamina costs from the three tables before
  changing replicated state; the three arrays may need separate semantics proven live.
- `0xcb4` is the server->client sync path for the component; the exact clock is still
  unknown (possible state-time microseconds/seconds like ALC or server tick ms; not
  proven).

## Not tested / unknown

- No live ability was used on 2026-12-26. The meaning of the 16 bytes after each ability
  key, of the 16 trailing bytes, and of the three identical arrays is unknown.
- The cooldown clock and whether a cooldown ends by server timestamp or client timer is
  not measured; `0xcb4` is not field-decoded.
- No live data for `MinTime`, cooldown reduction (`ReduceCooldowns*`), free cooldowns,
  `IndefiniteCooldown`, or how the client rolls back a refused cooldown.

## Server consequence

- Internal rules can be implemented now from game data: `Time` = cooldown seconds by
  AbilityID; mana/stamina cost tables with the actionlist comparison rules; reject an
  ability while its server-side timer has not elapsed, without mana, or with the wrong
  weapon. Do not emit CooldownTimers state bytes until its fields/clock are carded.
- A minimal timed-action module should own start/moments/end/cooldown/cost by the 20 ms
  tick; dodge stamina (45/45/50) and reload are the first users. Tests: too early,
  insufficient mana/stamina, wrong weapon, expired cooldown.
