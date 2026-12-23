---
id: finding-2026-10-29-channel-document-inventory
date: 2026-10-29
title: The channel document's must-own set is one cluster block with publicApis and omniTokenUrl
status: current
replaced_by:
evidence: [static-data, capture]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: []
cards: []
runs: []
source: research/atlas/meanings.md:131-158
---

### The channel document, inventoried (2026-10-29)

The pre-login JSON the client fetches from `GET /<STEAM_APP_ID>.1063730.json` on
`d2c74t4zimux3r.cloudfront.net`. The official capture (`channelName "Retail"`) is
byte-identical across `research/schemas/live/channel.json` (a second copy,
`research/notes/channel_config.json`, was removed on 2026-12-23) and four `live_20261022_r1460` session files.
Evidence: `.azoth/logs/run-20261029-channel-doc/channel-doc.md`.

| Key | Type | Class | Drives |
| --- | --- | --- | --- |
| `<cluster>` (e.g. `fra-prod`) | object | **owned** | a pickable cluster; its presence is what the client selects |
| `...publicApis[]` | array | **owned** | **the steering array - every pre-login host comes from here** |
| `...publicApis[].clientTag` | enum | **owned** | which service: `authStack` / `loginGateway` / `JavelinGatewayServiceV2` / `JavelinGatewayService-CF` |
| `...publicApis[].apiEndpoint` | host | **owned - must-own first** | the host the client dials per service; the redirect lever |
| `platformMetadata.OMNI.STEAM_APP_ID.1063730.omniTokenUrl` | URL | **owned** | pre-login token-exchange host |
| `channelName`, `...displayName`, `...localizedName`, `...poolId`, `awsRegion`/`version`/`stage` | string | owned/copied/unknown | label, dropdown, SigV4 region, API version; meanings partly unverified |
| `omni` block + `omni.privacy-settings.*` | object/string | **unknown - lab inventions, not in the official capture** | candidate, do not promote |

**Smallest must-own set to pass the title gate:** one cluster block whose key is
the cluster the client resolves, with `publicApis[].{clientTag,apiEndpoint}`
pointing `loginGateway` and `JavelinGatewayService-CF` at hosts we control (and
`authStack` reachable), plus `omniTokenUrl` at our token service. Nothing here is
an identity. **Missing/unverified:** the `channelName` consumer, `poolId` meaning,
`awsRegion`/`version`/`stage` requiredness, and cluster-count requiredness (the
capture has 5; one is believed sufficient). **Correction:** the "cache validators"
in "What the client walks" belong to the CMS (`/motd/...`, `/newsstories/...`),
not this JSON - 0 of 40 channel GETs carry `If-None-Match`.
