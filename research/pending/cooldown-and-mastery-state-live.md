---
id: pending-cooldown-and-mastery-state-live
title: Confirm the cooldown clock, the three timer arrays and mastery state changes live
area: combat
priority: normal
state: open
blocked_by:
system: abilities-attributes
sources: [finding-2026-12-26-cooldown-timers-state-and-tables, finding-2026-12-26-mastery-ranks-and-categorical-progression-state, finding-2026-12-26-ability-and-mastery-message-layouts]
---

Static parsing shows three byte-identical 98-ability arrays in the spawn CooldownTimers state (keys are CRC32 of
`javelindata_cooldowns_player.AbilityID`, values are two u64 BE = 1), a complex `0xcb4` sync body, and a 70-entry
CategoricalProgression state with rank and progression values. None has a live delta or clock yet.

Finished when a live session records, one at a time:

1. Using one ability with a known cooldown (e.g. Sword ReverseStab `Time=20`): dump
   CooldownTimersComponentReplicatedState before/after and any `0xcb4` message; identify which of the three arrays
   changes, what the two u64 fields carry (end time? duration? start time?), and whether the clock equals the TimeSynch
   0x14f clock, server state time, or seconds.
2. Reducing/expiring the cooldown and using another weapon / not enough mana: confirm the client rolls back or refuses
   and which state bytes move.
3. Assigning an ability point (`0x458`), applying/refunding (`0xb29`/`0x8d3`), respec (`0xba` -> `0xb2a`) and changing
   mapped ability (`0xa8d`): live records and the AbilityComponent/CategoricalProgression deltas; confirm the `0xb2a`
   bool/u32 meanings and whether the u64 in CategoricalProgression is XP or points.
4. Kill/use an ability that raises weapon mastery or skill XP: confirm the u16 rank and u64 value update rule, and why
   Dagger/Flail are missing from the captured CategoricalProgression state.

## Not tested

- No live run was started on 2026-12-26; no server code was edited.
- `0xcb4` body layout, CooldownTimers field names, `AbilityComponentReplicatedState` member 4 and the 3 unmatched table
  hashes remain static unknowns.
