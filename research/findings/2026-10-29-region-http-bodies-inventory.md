---
id: finding-2026-10-29-region-http-bodies-inventory
date: 2026-10-29
title: The region HTTP bodies are inventoried; tokens, credentials, and login info are must-own
status: current
replaced_by:
evidence: [static-data, capture]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: []
cards: []
runs: []
source: research/atlas/meanings.md:102-130
---

### The region HTTP bodies, inventoried (2026-10-29)

Read-only inventory of the region routes the 1.460 client actually calls, from
`services/gateway/traffic.jsonl`, `mock_discovery/*.json`, `endpoints.json`,
`models.json` and the lab routes. Identities/tokens redacted; the classes are
candidate. Evidence: `.azoth/logs/run-20261029-region-bodies/region-bodies.md`.

| Step | Route | Captured | Owned fields that drive the client |
| --- | --- | --- | --- |
| login token exchange | `POST /games/new-world/tokens` | yes | `account.type` (`shadow` shows the Amazon link modal, `full` skips it), `account.personaId`, `accessToken` (2-dot JWT), `expiresIn`, `fallbackToken` |
| login SigV4 creds | `GET /prod/credentials/omni` | yes | `accessKeyId`, `secretAccessKey`, `sessionToken`, `expiration` (**number**, not ISO) |
| login info | `GET /prod/game/getlogininfo/jwt/omni` | yes | `LoginInfoList` (**an object**) `Worlds[]` gate (`WorldStatus="ACTIVE"`, `WorldType="OpenWorld"`, `PublicStatusCode=0`) + `Characters[]` (`CharacterId`, `Name`, `PersonaId`, `WorldId`); plus a lowercase `worlds[]` int-enum dropdown entry |
| world list (on region click) | `POST /prod/game/worlds/list/jwt/omni` | **no** | unknown; RE shapes only |
| queue ticket | `POST /prod/game/login/queue/v2/jwt/omni` | yes | `RepAddress` (**must point at our world**), `Signature` (**must be non-empty**), `TicketId`, `TokenVersion` |
| queue poll | `POST /prod/game/login/queue/v2/{ticket}/jwt/omni` | yes | `Position=0` moves the client to `StartREPConnection`; `Token` = the full ticket |
| entitlements | `.../entitlements[/sync]` | yes | `lineItems[].productId`/`transactionId`/`type`/`amount`; the sync request carries the five `syncTypes` |
| remote config | `.../configuration-sets/{scope}/{key}[/versionless]` | yes | security flags `game-security.*` and `javelin.*`; the dotted duplicate keys have unknown purpose |
| characters list/create, validator, link/unlink identity | region gateway | **no** | RE shapes only; envelope and verdict key unknown |

**Smallest must-own set to reach character select** (nothing optional): the tokens
body, the credentials body, and the getlogininfo `LoginInfoList` object with >=1
gate-passing world and >=1 character, plus the matching lowercase dropdown entry.
`ListWorlds` is not required for character select (it fires only when a region is
clicked); the queue tickets are needed only after character select. **Still
unknown:** the bodies of `worlds/list`, the characters list/validator and
link/unlink identity (no capture); `conflictingAccount`, `HostHash`/`Location*`,
`limitedUseToken`, `worldPopulationStatus`, and the remote-config dotted-duplicate
keys.
