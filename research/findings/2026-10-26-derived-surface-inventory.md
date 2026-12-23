---
id: finding-2026-10-26-derived-surface-inventory
date: 2026-10-26
title: The derived surface inventory: 21 surfaces, twelve server-backed menus, 564 client→server messages
status: corrected
replaced_by:
evidence: [static-data, inference]
builds: []
wires: []
functions: []
cards: []
runs: []
source: research/atlas/meanings.md:2061-2136
---

### The derived surface inventory

`input-contract --surfaces` yields **21 UI surfaces** from the client's own action names,
joined to **179 component facet families** carrying **1,148 client→server messages**. The
ones that resolve, by name, with the message count a server has to implement:

| Surface | Key | Family | Client→server messages |
| --- | --- | --- | --- |
| Map | `m` | TerritoryInteractor, Aoi *(inferred)* | 46 |
| Social | `o` | Social | 45 |
| Journal | `j` | Objectives, Contracts *(inferred)* | 41 |
| Guild | `f4` | Guilds | 36 |
| Skills | `k` | Ability, Attribute, ProgressionPoint, CategoricalProgression *(inferred)* | 33 |
| Season rewards | `f9` | SeasonsRewards | 32 |
| Map objectives | `i` | Objectives | 27 |
| Equipment sets | `,` | Paperdoll *(inferred)* | 24 |
| Tokens | `f11` | Entitlement *(inferred)* | 18 |
| Chat panel | gamepad | Chat | 15 |
| Transmog | gamepad | Transmog | 12 |
| Inventory | `tab` | Inventories | 11 |
| Fishing bait | `e` | Fishing | 11 |
| Crafting tree | gamepad | Crafting | 11 |
| Raid | `l` | RaidSetup | 3 |
| Warboard | `n` | Warboard | 0 |

`family_source` in the JSON distinguishes a name match (`derived`) from a judgement call
(`inferred`). Four surfaces resolve to **no** family at all — `FilterPopup`, `Menu`,
`MicrophoneOnControllerUI`, `MicrophoneOffControllerUI` — and those four really are local
UI with no server contract.

**A correction, because the first version of this section got the reading backwards.** It
concluded that a surface emitting no traffic was a *local* surface. That is a non sequitur:
a silent window means the panel had **no state to ask for**, not that the panel has no
server contract. The proof is in this same log — `RequestBatchCreateGuildInvites` was sent
when the player actually invited somebody, not when the guild panel was merely opened, and
`RequestExecuteTradingPostTransaction` was sent when the trading post was actually used.
Every menu the request named is server-backed, and the table below is the contract, not the
traffic:

| Menu | Server-side messages | Families |
| --- | --- | --- |
| Map (incl. party marks) | **105** | TerritoryInteractor, TerritoryDetector, Aoi, **Groups** |
| Character (gear, attributes, weapon skills, mastery) | **83** | Paperdoll, Attribute, Ability, Progression, ProgressionPoint, CategoricalProgression, Vitals |
| Season & activities | **72** | SeasonsRewards, RewardTrack, GameModeParticipant |
| Social / chat / voice | **68** | Social, Chat, VoiceChat |
| Party & party marks | **54** | Groups |
| Journal | **51** | Objectives, Contracts, ObjectiveInteractor |
| Company (create, manage, invite) | **36** | Guilds |
| Inventory & storage | **36** | Inventories, GlobalStorage, Container |
| Store / tokens | **20** | Entitlement, PlayerAppearance |
| Auction (trading post) | **16** | CurrencyConversion, P2PTrade, PlayerTrade |
| Mount | **12** | Mount |
| Craft / salvage | **11** | Crafting |

564 client→server messages behind twelve menus. Concrete ones, with wire types:
`GuildsComponentServerFacet_RequestBatchCreateGuildInvites` `0x28`,
`RequestRespondToGuildInvite` `0x76`, `RequestGetGuilds` `0xe37`;
`GroupsComponentServerFacet_RequestPing` `0x967`, `RequestTargetPing` `0xda2`,
`CancelTargetPing` `0xda3`, `RequestAllActivityJoinableLobbyCounts` `0x1555`;
`MountComponentServerFacet_SummonMount` `0x1676`, `DismissMount` `0x1677`,
`OnEnableMounts` `0xacc` — having a mount at all is the server enabling it;
`SeasonsRewardsComponentServerFacet_RequestRedeemSeasonsReward` `0x15eb`,
`ActivitiesRequestNewCard` `0x160f`, `ActivitiesRequestReroll` `0x1610`;
`EntitlementComponentServerFacet_InitializeTransaction` `0xc36`,
`RequestServerGetEntitlements` `0xc2e`;
`CurrencyConversionComponentServerFacet_RequestExecuteTradingPostTransaction` `0x1b7`;
`PaperdollComponentServerFacet_ServerEquipItem` `0xf37`, `ServerUnequipItem` `0x658`,
`ServerEquipAllItems` `0x158b`, `UnequipAllItems` `0x1743`, `RequestSwitchToLoadout` `0x160`,
`ToggleSheath` `0xf3b`;
`AttributeComponentServerFacet_RequestSpendAttributePoints` `0x5de`;
`AbilityComponentServerFacet_RequestApplyAbilityPoints` `0xb29`,
`RequestChangeMappedAbility` `0xa8d`;
`ProgressionPointComponentServerFacet_RequestAssignPoolPoints` `0x458`;
`CraftingComponentServerFacet_SetCraftingDetails` `0xbb5`, `InitiateSalvage` `0x6c5`,
`SalvageItemsInInventory` `0x182c`.

## Correction

The first version of this section read a surface emitting no traffic as a local surface; the section now says that is a non sequitur - a silent window means the panel had no state to ask for, and every menu named is server-backed.
