---
id: finding-2026-10-26-session-inbound-set
date: 2026-10-26
title: Session inbound set: 34 channel-0 and 5 channel-1 types; named facets for surfaces go unspoken
status: current
replaced_by:
evidence: [capture]
builds: []
wires: []
functions: []
cards: []
runs: []
source: research/atlas/meanings.md:2959-2990
---

### The whole inbound set of that session, for the record

34 channel-0 types and 5 channel-1 types. The ones a server must answer for the surfaces
above, with names:

| Wire | Name |
| --- | --- |
| `0xf82` | `PlayerComponentServerFacet_RequestSetIsLookingThroughLoadout` |
| `0xa39` | `ObjectivesComponentServerFacet_NotifyOpenUiScreen` |
| `0xe37` | `GuildsComponentServerFacet_RequestGetGuilds` |
| `0x1574` | `GuildsComponentServerFacet_*` (sent once, on the guild panel) |
| `0x5b2` | *(unnamed — still, see the naming caveat below)* |
| `0x183` | `GlobalStorageComponentServerFacet_SetReplicateStorage` |
| `0x3e6` | `ActionListComponentServerFacet_SetInputsThrottled` |
| `0x9d3` | `PlayerSettingsComponentServerFacet_ReceiveSettingsFromClient` |

Note `0xf82`: it fires on panel **close**, not open. That is a measured negative for the
obvious guess ("opening the inventory tells the server") and a real one for the contract:
the message is `RequestSetIsLookingThroughLoadout`, and the client sends it when the panel
that looks through the loadout is dismissed.

The registry has a full facet for every surface in the request —
`InventoriesComponentServerFacet_QueryInventories`/`GetItems`,
`PaperdollComponentServerFacet_RequestAddLoadout`/`RequestSavePaperdollToLoadout`,
`AbilityComponentServerFacet_RequestApplyAbilityPoints`/`RequestChangeMappedAbility`,
`AttributeComponentServerFacet_RequestSpendAttributePoints`,
`CraftingComponentServerFacet_SetCraftingDetails`/`InitiateSalvage`,
`PTradeComponentServerFacet_*`, `ConversationComponentServerFacet_RequestConversationTopicFromClient`.
The client sent **none** of them in these sessions. A named facet is not a used facet, and
this is the evidence: the surface exists in the binary and the client never speaks it,
because the replay never gave it the state that would make the UI live.
