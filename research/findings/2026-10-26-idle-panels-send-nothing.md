---
id: finding-2026-10-26-idle-panels-send-nothing
date: 2026-10-26
title: Idle panels send nothing; a surface's requests appear only when the player acts inside it
status: current
replaced_by:
evidence: [capture, live]
builds: []
wires: []
functions: []
cards: []
runs: []
source: research/atlas/meanings.md:2137-2183
---

### What the client sent per key press, and what that does NOT mean

A 25-window plan and a 22-window plan, 2,172 + 2,893 records. Every window is the input
stream and the heartbeat, and almost nothing else:

| Surface | Key | Typed messages sent while the panel is open and idle |
| --- | --- | --- |
| inventory open / close | `tab` | none |
| skills panel open / close | `k` | none |
| sheathe / draw | `tilde` | none |
| abilities 1, 2, 3 | `q`, `r`, `f` | none |
| dodge | `lshift` | none |
| loadout 1, 2 | numpad `1`, `2` | none |
| consumable | `3` | none |
| interact | `e` | none |
| dialogue option 1 | `1` | none |
| map open / close | `m` | none |
| warboard, raid, equipment sets | `n`, `l`, `,` | none |

**"None while idle" is the whole claim.** Opening a panel asks nothing; *using* it asks.
The same log holds the counter-evidence for every one of these surfaces, from sessions on
this machine where the UI was actually driven:

| Sent | Wire | When | The surface |
| --- | --- | --- | --- |
| `GuildsComponentServerFacet_RequestBatchCreateGuildInvites` | `0x28` | 18:16 | company: inviting a player |
| `GuildsComponentServerFacet_RequestGetGuilds` | `0xe37` | 20:52 | company: the panel asking for the list |
| `GroupsComponentServerFacet_RequestRemoveRaidMember` | `0x1557` | 20:52 | party management |
| `CurrencyConversionComponentServerFacet_RequestExecuteTradingPostTransaction` | `0x1b7` | 19:42 | auction / trading post |
| `P2PTradeComponentServerFacet_UpdateOfferedCoin` | `0x7a` | 17:48 | player trade |
| `TerritoryDetectorComponentServerFacet_AttemptTerritoryUnlock` | `0x8f9` | 20:52 | the map |
| `TerritoryDetectorComponentServerFacet_AttemptTerritoryExit` | `0x1910` | 19:01 | the map |
| `ProgressionComponentServerFacet_Debug_ClearRestedExp` | `0x188` | 17:59 | character progression |
| `CategoricalProgressionComponentServerFacet_DebugSetProgressionRank` | `0x2b` | 18:16 | weapon mastery |
| `ContractsComponentServerFacet_LookupContractsByParticipant` | `0x9fc` | 20:52 | journal / contracts |
| `ObjectivesComponentServerFacet_SetObjectiveAutoPinning` | `0xa95` | 20:52 | journal |
| `ChatComponentServerFacet_AddSubscription` | `0x55` | 19:42 | chat |
| `MountComponentServerFacet_OnMountDashToggleChanged` | `0x187c` | 20:52 | mount |

The design consequence is the important part: **a panel's contract is what it sends when
the player acts inside it, and opening it is not acting.** A session that only opens panels
measures the idle path, which is the path with no requests. To measure a surface's request
bytes, the surface has to be *used* — and most of those paths need state the replay does not
have (a guild that exists, a mount the server enabled, an auction listing), which is why the
request map above is built from the registry and only *confirmed*, not discovered, by
traffic.
