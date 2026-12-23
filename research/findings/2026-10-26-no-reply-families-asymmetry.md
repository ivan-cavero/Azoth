---
id: finding-2026-10-26-no-reply-families-asymmetry
date: 2026-10-26
title: Many families have zero server replies: the server handles the request and changes replicated state
status: current
replaced_by:
evidence: [static-data, inference]
builds: []
wires: []
functions: []
cards: []
runs: []
source: research/atlas/meanings.md:2245-2271
---

### The asymmetry that decides the server architecture

Counted per family from the registry. A `ServerFacet` message is one the client sends; a
`ClientFacet` message is the server's answer. Several families have **no answer at all**:

| Family | Client sends | Server replies | Consequence |
| --- | --- | --- | --- |
| `Conversation` | 7 | **0** | state only |
| `Attribute` | 5 | **0** | `RequestSpendAttributePoints` `0x5de`, `RequestRefundSpentPoints` `0x969` — confirmed by replicated state |
| `Progression` | 5 | **0** | state only |
| `ProgressionPoint` | 9 | **0** | `RequestAssignPoolPoints` `0x458` |
| `CategoricalProgression` | 13 | **0** | weapon mastery, territory standing, faction |
| `Ability` | 6 | 1 | `RequestApplyAbilityPoints` `0xb29`, `RequestChangeMappedAbility` `0xa8d` → only `MasteryTreeRespecResponse` `0xb2a` |
| `Inventories` | 11 | 2 | `QueryInventories` `0x169d`, `GetItems` |
| `Paperdoll` | 24 | 5 | loadout add/save/remove, `OnEquipItemFail` |
| `Crafting` | 11 | 2 | `SetCraftingDetails`, `InitiateSalvage` |
| `GlobalStorage` | 15 | 4 | the storage search family |
| `PTrade` | 6 | 9 | player trade is symmetric |
| `Contracts` | 14 | 16 | the only genuinely request/response family |

**This is the single most useful architectural fact in the section.** For attributes,
progression, skill points, conversation and the entire categorical progression tree, the
server implements the request handler and then **changes replicated state**; there is no
reply message to send, because the client never registers one. A server that waits to
"answer" those requests will wait forever, and a server that only replays state without
handling `0x5de`/`0xb29` will silently discard the player's spend.
