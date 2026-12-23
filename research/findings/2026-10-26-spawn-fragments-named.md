---
id: finding-2026-10-26-spawn-fragments-named
date: 2026-10-26
title: All 48 spawn fragments are named by type index, with boundaries measured live
status: current
replaced_by:
evidence: [live, capture, static-data, inference]
builds: []
wires: []
functions: []
cards: []
runs: [session-20261018T1135Z-minimal-position-bundle-negative]
source: research/atlas/meanings.md:588-686
---

## The 48 spawn fragments, named

The spawn record's fragment boundaries were closed as underdetermined from the
bytes, and that stands: a fragment has no length field, so a byte walk needs the
type schema it is trying to recover. The boundaries were measured live instead
(`frag-spawn.jsonl`, 25 copies of the record, all byte-identical), and once the
boundaries exist the fragment's second varint turns out to be a **type-table
index**, which the registration hook can name.

All 48 fragments are named, over 47 distinct type indices, because keys 61 and 76
both carry type 1755. Every one is a `*ReplicatedState`, which is what a state
bundle fragment has to be, and that is the cross-check: 47 unrelated indices all
landing on replicated-state descriptors cannot be coincidence.

| n | key | type | name | offset |
| --- | --- | --- | --- | --- |
| 1 | 71 | 4878 | `MusicalPerformancePlayerComponentReplicatedState` | 2 |
| 2 | 10 | 3829 | `ObjectiveInteractorComponentReplicatedState` | 25 |
| 3 | 27 | 129 | `AttributeComponentReplicatedState` | 171 |
| 4 | 31 | 1927 | `ReactionTrackingReplicatedState` | 280 |
| 5 | 45 | 2932 | `CooldownTimersComponentReplicatedState` | 320 |
| 6 | 56 | 3147 | `GuildsComponentReplicatedState` | 6,233 |
| 7 | 12 | 1195 | `PlayerAppearanceComponentReplicatedState` | 6,247 |
| 8 | 76 | 1755 | `ContainerComponentReplicatedState` | 6,275 |
| 9 | 67 | 3681 | `ProgressionPointReplicatedState` * | 6,285 |
| 10 | 51 | 1994 | `GroupsComponentReplicatedState` | 11,039 |
| 11 | 55 | 4176 | `SocialReplicatedState` | 11,086 |
| 12 | 43 | 1525 | `StatMultiplierTableComponentReplicatedState` | 11,101 |
| 13 | 50 | 4321 | `WaypointsComponentReplicatedState` | 11,633 |
| 14 | 60 | 3786 | `CurrencyComponentReplicatedState` | 11,650 |
| 15 | 19 | 3133 | `EntitlementComponentReplicatedState` | 11,663 |
| 16 | 41 | 15 | `VitalsComponentReplicatedState` | 11,678 |
| 17 | 9 | 3935 | `PlayerComponentReplicatedState` | 11,747 |
| 18 | 35 | 3765 | `ItemSkinningComponentReplicatedState` | 11,838 |
| 19 | 13 | 603 | `AudioProxyComponentReplicatedState` | 11,859 |
| 20 | 77 | 2938 | `GlobalStorageComponentReplicatedState` | 11,865 |
| 21 | 29 | 6234 | `InstancedSlayerScriptReplicatedState` | 12,518 |
| 22 | 61 | 1755 | `ContainerComponentReplicatedState` | 12,531 |
| 23 | 0 | 10 | `GdeMetadataReplicatedState` | 29,707 |
| 24 | 74 | 5691 | `TransmogComponentReplicatedState` | 29,747 |
| 25 | 42 | 4297 | `StaminaComponentReplicatedState` | 31,129 |
| 26 | 47 | 1652 | `ManaComponentReplicatedState` | 31,158 |
| 27 | 39 | 5620 | `MountComponentReplicatedState` | 31,179 |
| 28 | 33 | 982 | `LootTrackerComponentReplicatedState` | 31,238 |
| 29 | 49 | 3152 | `FactionComponentReplicatedState` | 31,294 |
| 30 | 62 | 3183 | `PaperdollComponentReplicatedState` | 31,307 |
| 31 | 5 | 3290 | `PlayerTimeComponentReplicatedState` | 33,357 |
| 32 | 57 | 1566 | `ChatReplicatedState` | 33,386 |
| 33 | 68 | 497 | `GameEventComponentReplicatedState` | 33,395 |
| 34 | 4 | 2406 | `PlayerArenaReplicatedState` | 33,404 |
| 35 | 20 | 3652 | `PlayerHomeComponentReplicatedState` * | 33,467 |
| 36 | 16 | 11 | `ALCReplicatedState` | 38,310 |
| 37 | 48 | 5257 | `ChargeComponentReplicatedState` | 38,397 |
| 38 | 32 | 2895 | `MagicComponentReplicatedState` | 38,403 |
| 39 | 46 | 185 | `AbilityComponentReplicatedState` | 38,416 |
| 40 | 14 | 1528 | `DamageReceiverComponentReplicatedState` | 39,405 |
| 41 | 22 | 3857 | `ObjectivesComponentReplicatedState` | 39,415 |
| 42 | 1 | 6951 | `PointsAccumulatorComponentReplicatedState` | 41,210 |
| 43 | 65 | 911 | `CategoricalProgressionReplicatedState` | 41,231 |
| 44 | 66 | 3210 | `AchievementComponentReplicatedState` | 42,228 |
| 45 | 2 | 5437 | `ItemManagementComponentReplicatedState` | 44,255 |
| 46 | 34 | 4913 | `RewardTrackComponentReplicatedState` | 45,760 |
| 47 | 70 | 899 | `ProgressionComponentReplicatedState` | 46,286 |
| 48 | 44 | 4236 | `StatusEffectsComponentReplicatedState` | 46,304 |

`*` The naming tool attributes every slot of a hook record to the GUID that record
references, so a record holding more than one hook yields more than one name for
the same GUID. Types 3652 and 3681 are the only two such rows here
(`PlayerHomeComponentReplicatedState`/`RespawnInfo` and
`ProgressionPointReplicatedState`/`ProgressionComponentServerFacet_Debug_ModifyExp`).
A fragment carries a replicated state by construction, so the `*ReplicatedState`
candidate is the one listed. The ambiguity is a limitation of the tool, not a GUID
shared by two types.

Two things this settles and one it opens.

Settled: the position is in fragment 36, which is `ALCReplicatedState`, not
`PositionInTheWorldReplicatedState`. That type exists in the same table at index
13, and **no fragment in this record carries type 13**. Verified against the
replay's own bytes: fragment 36 starts at 38,310 with the header `10 0b` (key 16,
type 11), and 38,332 holds `46 11 fe 91 45 2e 2b b9` = 9343.6416 / 2786.7327. So
the local player's authoritative position arrives inside the Actor Local Control
state, which is consistent with the 2026-10-18 negative: a record-1 bundle
carrying only that one fragment did not reposition the player, because the client
takes the record as a unit.

Settled: the fragment type index and the wire type index are the same namespace.
That is what makes the naming mechanical, and it is why `ef.py re message-names`
works on a fragment list without a new tool.

Open: the atlas used to record that only 1 of 48 fragments had a name
(`telemetry`). That was the adjacency heuristic failing on these descriptors, not
the descriptors being unnameable. Every name above comes from the registration
hook.

The same table is committed machine-readable as
`research/derived/spawn-fragments.json`, because the capture it comes from is
gitignored and would otherwise be the only record.
