---
id: pending-server-side-abilities
title: The server decides every ability, its cooldown and its cost
area: combat
priority: normal
state: open
blocked_by:
system: abilities-attributes
sources: [user request 2026-12-25, finding-2026-12-26-ability-component-state-and-mapped-abilities, finding-2026-12-26-ability-and-mastery-message-layouts, finding-2026-12-26-mastery-ranks-and-categorical-progression-state, finding-2026-12-26-cooldown-timers-state-and-tables, finding-2026-12-26-reload-and-loaded-ammo-contract]
---

The owner wants cooldowns, loaded shots, reloads and abilities all kept by the server. They are one problem: an action
that may start only if its conditions hold, and that then uses something up. Study it once and use it for all.

First study, before any code (the original, then ours):

1. How the client learns of a cooldown: which fragment or message carries it, in which clock, and what the client does
   when the server says no. The loaded shots already have such a way back (`LoadedAmmoData rolledback`).
2. Where the rules are in the game's files: cooldown, mana, stamina, conditions, and the moments of an action (when it
   hits, moves, can be left).
3. What the keys (0x635) tell of an ability, and whether `QueueAction` (0xafe) goes out for one.

Then one piece in the server for all timed actions: start, moments, end, cooldown and cost, by the server's tick. The
first users are the dodge with its stamina, which exists, and the reload ([server-side-shots](server-side-shots.md)).

Done when an ability asked for too early, without mana or with another weapon does nothing for anybody, with a test
for each, and the owner's screen shows the right cooldown.

## Progress (2026-12-26, static; no live probe, no server edit)

What the files now answer:

1. **Carrier**: cooldown state is `CooldownTimersComponentReplicatedState` (spawn fragment key 45, type 2932; 5910
   bytes). Its spawn payload is three byte-identical blocks, each a 98-entry array keyed by
   `CRC32(lowercase(AbilityID))` over the whole `javelindata_cooldowns_player` table, with two u64 BE fields (both 1 in
   the capture) and 16 trailing bytes. `0xcb4` `CooldownTimersComponentClientFacet_ClientSyncServerState` is the S2C
   sync message; its body is a serialized component state, not a flat pair, and its fields/clock are undecoded. See
   [finding](../findings/2026-12-26-cooldown-timers-state-and-tables.md).
2. **Rules in files**: `javelindata_cooldowns_player` has 98 rows (`AbilityID`, `Time` seconds, `MinTime`, `WeaponTag`);
   `javelindata_manacosts_player` 43 rows (`CostID`, `ManaCost`); `javelindata_staminacosts_player` 81 rows
   (`Dodge` 45, `Dodge_Roll_Fast` 45, `Dodge_Roll_Slow` 50). Actionlists carry 122 `SetCooldownTimer`, 245
   `IfCooldownTimer`, 95 `IfManaCost`, 21 `IfStaminaValue`, 134 `PerformActiveAbility`; ability rows carry
   `CooldownId` / `UISpellForManaCheck`. Active ability reload/cooldown gates are client actionlist rules, not server
   messages. See same finding and [reload finding](../findings/2026-12-26-reload-and-loaded-ammo-contract.md).
3. **Keys/actions**: ability bars are `m_abilityInputs` in `AbilityComponentReplicatedState`: 29 ability-table entries,
   each with three `AbilityInputMapping` pairs `(u32 BE CRC32(AbilityID), u32 BE inputButtonIndex)`. In the capture all
   are empty except VoidGauntlet, which maps VoidBlade -> 402, Scream -> 115, NullChamber -> 139. Those three numbers
   are candidate fixed button/bit indexes; the actual 0x635 bits for `ability1/2/3/rune_ability/reload` are still
   unmeasured. `0xafe` and `0xa9f` have client builders but no live evidence they fire for a normal ability; `0x63d` is
   never built. See [state finding](../findings/2026-12-26-ability-component-state-and-mapped-abilities.md) and
   [message finding](../findings/2026-12-26-ability-and-mastery-message-layouts.md).
4. **Mastery/unlock**: `CategoricalProgressionReplicatedState` parses exactly as 70 parallel arrays: u32 BE
   `CRC32(lowercase(CategoricalProgressionId))`, u16 BE rank (0..202), u64 BE progression value. All 16 weapon mastery
   tables are MaxLevel 19 in `javelindata_categoricalprogression`; 14 are in the capture (`Dagger`/`Flail` absent).
   `javelindata_weaponmastery` has ranks 0..19 and `MaximumInfluence` 10..8000; `javelindata_progressionpools` has
   PointCap 20 and VersionNumber 0..6 (which equals the 16-entry map in Ability state); `javelindata_progressionpointdata`
   holds the per-weapon ability trees (`IsAbility=1`, prerequisites, MaxLevel 10). Ability equipping checks unlock and
   refunds points (`0x1467e5660`). See [mastery finding](../findings/2026-12-26-mastery-ranks-and-categorical-progression-state.md).
5. **Exact static message bodies now known**: `0xb29` and `0x8d3` head-only 16 B; `0x458` 28 B (head + three u32 BE);
   `0xa8d` 26 B (head + u16 BE + two u32 BE); `0x47e` 18 B (head + u16 BE table index); `0xba` 19 B (head + u16 BE +
   bool); `0xb2a` 21 B (head + bool + u32 BE table index). No live records yet for any of them.

Still open:

- 0x635 bits for ability1/ability2/ability3/rune_ability/reload; whether `AbilityInputMapping.inputButtonIndex`
  402/115/139 are those bits or UI button indexes; whether an ability sends `0xafe` / `0xa9f` or only 0x635.
- Which of the three CooldownTimers arrays changes when an ability starts a cooldown, the meaning of the two u64
  values and the 16 trailing bytes, and the clock (state time vs tick ms vs seconds). `0xcb4` layout is not decoded.
- `AbilityComponentReplicatedState` member-4 13 bytes and the 3 unidentified table hashes; live delta after
  `0x47e`/`0xa8d`/`0xb29`/`0x8d3`/`0xba`/`0xb2a`; semantics of the `0xb2a` bool/index.
- Whether CategoricalProgression u64 is XP/points/current-rank progress; how ability-tree unlocks spend the 20-point
  pool; why Dagger/Flail are absent from the captured state.
- Reload timing live (1.0/0.66, 1.90/1.50, bow transition, AutoReloadAmmoSeconds 1.46) and `mainHandOption1/2LoadedAmmoData`
  count/u64 semantics; no reload C2S message exists.

## First implementable piece (no new wire names needed)

Add one `everfall-world` timed-action/reload state machine stepped by the 20 ms tick: start, active moments, end,
cooldown-until and cost checks (mana/stamina), with tests for too-early use, insufficient resource, wrong weapon and
expiry. Drive it from the already-named game values (`javelindata_cooldowns_player.Time`, mana/stamina tables, actionlist
reload durations, `MaxLoadedAmmo` 1/2/0) and existing named input bits/frames (`AttackPressed=168`, list 2 shot fields)
and keep loaded ammo counts in server memory. First user: reload (`1.0` s default, `0.66` s 1H_Ranged; prone `1.90`/`1.50`;
Musket ShootersStance `1.0`) and shot refusal while reloading/empty/too fast. Do not emit CooldownTimers or
AbilityComponent state bytes until their fields and clock are carded and live-checked.

Next live round (focused cards [ability-input-bits-and-mapping-live](ability-input-bits-and-mapping-live.md) and
[cooldown-and-mastery-state-live](cooldown-and-mastery-state-live.md)):
1. One client, press ability1/2/3, rune_ability, reload and aim keys, log raw 0x635 action bits each step and any
   0xafe/0xa9f; confirm or refute candidate bits 402/115/139 and the R reload bit.
2. Use one ability and diff CooldownTimersComponentReplicatedState / 0xcb4 before/after; find which array changes,
   what the u64 fields mean, and match the end time to TimeSynch 0x14f.
3. Confirm one ability-tree point assignment (`0x458`) and apply/refund (`0xb29`/`0x8d3`) live and read
   AbilityComponent/CategoricalProgression deltas; test `0x47e`, `0xa8d`, `0xba`, `0xb2a`.
