# Meanings

This is the inventory of what a New World server has to mean, taken from the
Rust workspace the day it was deleted (2026-10-25). The code remains in git
history under `server/`. A new server may send a message only after its row
here says the fields are understood.

The Python gateway and world under `services/` are the measuring lab. They may
still emit a captured blob. That blob is not a model of the game.

Client build this inventory was taken against: **1.460.6033.6024067**,
SHA-256 `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`.

Evidence words: **measured** (seen on a live client or capture), **partial**
(we know the role, not the fields), **unknown** (bytes we cannot name).

## The type-id prefix

A typed record on a data channel is `[vlq32 length][00 01][type][body]`. The two
bytes after `00 01` are not a little-endian integer. They are a prefix varint:
the number of leading 1-bits in the first byte is how many continuation bytes
follow, and those continuation bytes are a little-endian integer placed above
the first byte's low bits.

    n = leading 1-bits in b0        shift = 7 - n
    value = (LE(continuation) << shift) | (b0 & ((1 << shift) - 1))

| Type | Bytes | Check |
| --- | --- | --- |
| `0x5d1` | `91 17` | n=1, low=0x11, cont=0x17: 23<<6 \| 17 = 1489 |
| `0x65c` | `9c 19` | n=1, low=0x1c, cont=0x19: 25<<6 \| 28 = 1628 |
| `0x663` | `a3 19` | n=1, low=0x23, cont=0x19: 25<<6 \| 35 = 1635 |
| `0x1b88` | `88 6e` | n=1, low=0x08, cont=0x6e: 110<<6 \| 8 = 7048 |
| `0x13` | `13` | n=0: 19 |

Measured: the bytes in the second column are the ones in the headers of the
official 1.365 replay (`services/world/replay/messages-redacted.txt`, files
`T0x65c`, `T0x663`, `T0x1b88`, `T0x13`). The implementation is
`services/world/src/azoth_world/javelin/varint.py`, whose docstring derives it
from the reader `FUN_14087b5c0` on the previous build and round-trips 137 of 138
captured message types. The old note that read `91 17` as the little-endian
integer `0x1791` was reading the varint backwards; the two bytes are the type
`0x5d1`, not a number.

The rule is now confirmed on the installed build, not just derived from the
previous one. `FUN_14087b760` (0x14087b760-0x14087b906) is the 1.460 reader, found
by instruction signature, and its decompiled ladder is the rule above term for
expressed differently: below 0x80 the byte is the value, below 0xc0 one more byte
with shift 6 and mask 0x3f, below 0xe0 two more with shift 5 and mask 0x1f, below
0xf0 three more with shift 4, otherwise four more, with the cursor at `state+0x10`
bounds-checked against `state+0x8` before each read. It is called from 853 sites
across 765 functions, so it is a marshalling primitive rather than a
message-specific reader. The landmark is recorded in
`research/atlas/client-functions.json` as `prefix_varint_reader_1460`.

## Names

| Word | What it is |
| --- | --- |
| Everfall | This project: a private New World server |
| New World | The game. The stock client is the contract |
| Azoth | A resource inside the game. Also the previous name of this project. Not the server |
| `.azoth/` | Local tools, logs, and the pinned Python. The path stays so existing checkouts keep working |
| `azoth_gateway`, `azoth_world` | Import names of the Python lab. Not crate names |
| `ef.py` / `lab/` | The command that starts and stops processes |
| `services/` | The measuring lab: HTTP gateway, DTLS replay, private-client launcher |
| `server/` | Absent. A Rust crate appears only after a row below names its fields |

## Unnamed, with ids

Every byte we cannot name has an id. The set does not grow without a new id.
Naming a field removes it from this list. None of these ids is a gameplay noun.

| Id | What is still unnamed | Evidence |
| --- | --- | --- |
| `flow.channel.document` | The channel HTTP document the client fetches before login (`GET /<STEAM_APP_ID>.1063730.json`). **Inventoried 2026-10-29**: a cluster block per cluster, and `publicApis[]` is the steering array - every pre-login host comes from `publicApis[].{clientTag,apiEndpoint}` (`authStack`, `loginGateway`, `JavelinGatewayServiceV2`, `JavelinGatewayService-CF`), plus `platformMetadata.OMNI.STEAM_APP_ID.1063730.omniTokenUrl`. No identity. The `omni`/`privacy-settings.*` keys are lab inventions absent from the official capture, and the "cache validators" clause belongs to the CMS, not this JSON (0 of 40 channel GETs carry `If-None-Match`). See "The channel document, inventoried". | inventoried; values still lab-owned |
| `flow.region.captured-body` | The region JSON the client needs before the world: tokens, credentials, getlogininfo, queue ticket/poll, entitlements, remote config. **Inventoried 2026-10-29** per route with owned / copied-from-official / unknown fields. Values are still the lab's constants, not server-owned; `worlds/list`, the characters list/validator and link/unlink identity have **no captured body**. See "The region HTTP bodies, inventoried". | inventoried; bodies still copied |
| `flow.world-entry.rung.registration.body` | Registration response, wire type `0x3` = `RegistrationResponseMsg` (index 3), 88 bytes, **server -> client**. **Layout measured to the byte** (writer and reader agree; the 1.365 capture consumes it exactly): f1 `u32` BE at `0x03`; f2 `u64` BE at `0x07..0x0e`; f3 prefix-varint length + 32 raw bytes at `0x0f/0x10`; f4 prefix-varint length + 35-byte string at `0x30/0x31`; f5 four bool bytes at `0x54`. **f4 = `server_version` is named**; f1/f2/f3/f5 are codec-identified but unnamed (no consumer found). **f3 candidate `session_token` (2026-12-03):** the client's own session uuid from `flow.world-entry.registration-request.identity`, as 32 ASCII hex chars without dashes. The Python reference sends that and the client ingests the ladder; the old Rust stub `AZOTH-stub-session-token-32bytes` was ingested but nothing after it was (`odd/tasks/carrier-inbound.md` L11). Rust now echoes the uuid and refuses to answer a request without one. **Measured live 2026-12-03:** the client ingests the `0x3` carrying its own uuid and still ingests nothing after it, so the token was NOT the ladder blocker (`odd/tasks/carrier-inbound.md` L12). The name stays a candidate: one signal (the reference), no consumer found. Corrections: the old "`0x0b` at `0x07`" and "8 bytes at `0x08`" are ONE `u64` BE, and the leading `#` was the length byte `0x23`. | layout measured; one field named |
| `flow.world-entry.registration-request.identity` | Registration request, wire `0x13` = `RegistrationRequestV3Msg`, **client -> server**, about 2.7 KB in chunks; only the identity prefix of the FIRST record payload is laid out. Measured on the 1.400 corpus retry body and the live 1.460 request (client SHA-256 `30fe6461…`, `.azoth/logs/world-python-arm.log` 2026-11-09), same shape: 32-byte prelude (typed marker `00 01 13` at payload offset 24; the rest is unknown, id `flow.world-entry.registration-request.prelude`), six build tags `[tag:u32 BE][len:u8][text]` with tags exactly `{0..5}` (`[RETAIL]`, `Javelin`, `1`, `460`, `6033`, `6024067` on 1.460), one separator byte, then four `[len:u8][text]` strings: **`client_signature`** = `sig:<session uuid>`, **`client_endpoint`**, **`world_id`**, **`character_id`**. The session uuid is `client_signature` without `sig:` (the reference records it there in all 883 captured 1.400 retry bodies). Everything after `character_id` and the later chunks are not modelled. Codec: `everfall-wire::RegistrationRequest`. | identity prefix measured |
| `transport.carrier.outbound-envelope` | The server's Carrier envelope sequence (the 4-byte envelope's `u16` BE `sequence`). **Rule, measured 2026-12-03 on `30fe6461…`/`97f17df3…`:** an `SM_CT_ACKS` reply carries the client's envelope number, and every other server datagram must be numbered above the client's latest envelope (`next = max(next, inbound + 1)` on each inbound datagram, the reference's `next_out_seq`). A data datagram that reused an envelope an ACK had already carried never reached its handler, and with no resend the reliable channel stalled there (`odd/tasks/carrier-inbound.md` L16). With the rule the Rust server takes the client to `InGame`. That the client drops a duplicate envelope is inferred from the behaviour, not hooked. | rule measured; drop mechanism inferred |
| `flow.world-entry.rung.greetings.body` | GridMate greeting. Not a game event. | partial |
| `flow.world-entry.rung.self-identification.body` | The 21 bytes the lab carries, against a real record that is **12,706 bytes**, now laid out to the byte (2026-10-26): **135-byte prefix + a 56 x 56 grid of big-endian `u32` (12,544 bytes) + 27-byte tail**, which sums to the record exactly. Proven three ways that agree cell for cell: a live Frida probe read the decoded `std::vector<u32>` span as 12,544 with `struct+0x00 = 56`; the record's `0xFFFFFFFF` runs sit on a **224-byte row lattice** (56 runs, one per row, at phase `0x87`); and **56 of 56 rows** begin with an empty cell. Cells are a small enum -- only eight distinct values, `0xFFFFFFFF` (1,716, empty) plus big-endian `0`..`6` -- and the wire is **big-endian** while the struct is host little-endian, measured by matching the probe's cells `0..23` against the record bytes. The earlier "off by exactly one byte" is **withdrawn**: it was the modulo-4 remainder of a wrong model, and there is no orphan byte. The grid's *per-value* meaning is what remains unnamed. **Consumer found, 2026-10-29:** the grid is a **consumed spawn-distribution layout**, not write-only - the handler delegates `FUN_146455ec0` ->(0x1464568d2) `FUN_14167cc70` ->(0x14167d07c) `FUN_1417abe30` ->(0x1417abfde) `FUN_141680460` ->(0x1416806be) `FUN_14173edd0` (reads the vector, side = round(sqrt(count)) = 56) and ->(0x141680728) `FUN_141680f70` **CalculateEvenDistributionPosition** (reads the side, the vector begin/end, and each cell value as a `std::map` group key at `0x141681246`; maps a cell index to world by `14336.0/56 = 256` units) -> `FUN_141681aa0` (final x,y,z). A cell value (`0`..`6`, `0xFFFFFFFF` empty) is a **categorical spawn-group key**; the per-value meaning of `0`..`6` is still unnamed. **Direction corrected:** `0x65c` is **server -> client** (the 1.365 replay marks it `R`; `replay_store.py` counts it among the server->client messages), so a server **encodes** this body - which is why the grid had to be understood. | body and grid role measured; per-value grid ids still unnamed |
| `flow.world-entry.rung.level-info.unexplained` | **Measured live on 1.460, 2026-10-26** by reading the decoded struct out of `FUN_146447ac0`. Named and closed: the two strings are `NewWorld_VitaeEterna` (size 20) and `coatlicue/NewWorld_VitaeEterna` (size 30); the four `u32` at `0x38/0x3c/0x40/0x44` are **floats to the client** (the struct holds `0x45000000` etc. while the record holds the bytes reversed, so the byte swap happens in the deserializer, not the handler) and equal 2048.0, 16.0, 12272.0, 10250.0; the dedup key at struct `+0xa8` is `0xC17F9BE48F` = `record[0x66:0x6e]` big-endian, confirming the wire→struct link for the one field the lab already rewrites; and struct `+0xa0..+0xa3` = `[1,1,1,0]`, which occurs at exactly one offset in the record (`0x62`), so the old 10-byte "tag block" at `0x5c` is really 6 unnamed bytes plus those four flags. **Still unnamed:** what the four floats describe. The geometric reading (`2048/16 = 128`, `12272/16 = 767`) suggested world coordinates and that is now **refuted**: across 7,216 position samples the player sits at x 9023..9362, y 2743..3027, z 58..88, and 12272/10250 are outside every range. The `u64` at `0x48`, the 6 bytes at `0x5c` and the `0x50` flags remain unnamed. The handler `FUN_146447ac0` itself reads only `+0xa1`, `+0xa2` and `+0xa8`, but a **second reader** widens the client's read set (2026-10-29): `FUN_146449f90` = `LoadContextAndLevel` (`0x146449f90-0x14644a44a`) reads the decoded `+0x28` (level path -> `G` vtable `+0x168` at `0x14644a205`), the four floats (decoded `+0x50` -> `Javelin::SectorDataManager` vtable `+0x18` at `0x14644a10e`), the decoded `+0x60` u64 and `+0x68` sub-object (-> `clientContext` Initialize `FUN_14171c670` at `0x14644a1a8`), and the whole struct (-> `G` vtable `+0x1b8` at `0x14644a21b` plus a heap copy at `G+0x1c0`). The floats now have a **consumer** but still **no name** (`Javelin::SectorDataManager` has no vftable RTTI, so its `+0x18` body is not statically reachable); candidate only: a sector/level extent rectangle x 2048..12272, y 16..10250, which fits all 7,216 position samples. The `u64`/6 bytes/`0x50` flags have **no consumer found** (write-only carry). | floats have a consumer but no name; consumer map widened 2026-10-29 |
| `flow.world-entry.rung.spawn.body` | Spawn record id 1. The record and its payload layout are verified against the official replay, and **all 48 fragments are now named** (2026-10-26): a fragment's second varint is a type-table index and the registration hook names it, giving 47 distinct types, every one a `*ReplicatedState`. The boundaries, previously closed as underdetermined from the bytes, were measured live and committed in `research/derived/spawn-fragments.json`; each fragment's `header_size`/`payload_length` is derived from `off_in_payload` and the two prefix varints against the wire-bodies 0x8 body (`corpus:0x2a_T0x8_R.bin`; `0x25_T0x8_R.bin` is NOT used because its preamble leaves the typed marker broken). 48 fragment bytes = 141 header + 46,250 payload = 46,391, plus the 2-byte `[01 30]` record head = 46,393. `local_player_uuid` (fragment 17 key 9 type 3935, fragment payload offset 33 / record payload 11,783 / wire-body 11,794, `guid16`, zeros followed by `0a "Mixed Nuts"`) and `actor_id` (fragment 23 key 0 type 10, fragment payload offset 22 / record payload 29,731, `guid16`, anchor `00 00 00 02`) are the two 16-byte write spans. The runner's `0xa4`, `0x14f`, `0x18a6` bodies are re-encoded from their named cards, never pasted raw bytes. See "The 48 spawn fragments, named". | layout verified; 48 fragments named and extents derived; local_player_uuid measured |
| `flow.world-entry.rung.state-stream.body` | The resend of that spawn, about once a second. The quiet cable is measured. The body is the spawn. **Authored in Rust 2026-12-03** (`PostV3Ladder::state_stream_chunks`): after the plan drains, the session re-emits the SAME typed bundle (record id 1, the nine authored fragments) every `STATE_STREAM_PERIOD_MS` = 250 ms, chunked at the measured 1100-byte cut with a 4 ms gap, and the ONLY byte that changes is the replication counter, re-encoded as a prefix varint (never overwritten in place). The counter starts at `STATE_STREAM_SEQ_FLOOR` = 0x80, one past every captured counter, because the client's unreliable-replication gate drops a bundle whose counter is not strictly greater than its high-water. The plan's own state rung keeps the capture's counter, because that is what the reference sends first. **Measured live 2026-12-03** (`.azoth/logs/runs/run-20261203-stream3/`): 2101 sends after `InGame`, 1571 of them 1114-byte state chunks, zero framing errors, zero resends. **The client accepted none of it**: its log shows ONE `ReceiveStateBundle` line for the whole session, a `clientContext == nullptr` skip, and it never emits the `0x635` input stream that Python gets it to send. `Slice:` = 0 and zero `0x1098`, so the time reply is still unexercised. The stream's bytes are correct and flowing; what is missing is the client accepting them. | bytes flow; client accepts none |
| `flow.world-entry.presence.fields` | Candidate remote actor introduction. Build `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`. **Wire corrected 2026-10-29: `AddActorMessage` is wire 121** (type id `96C829CE-DFBC-4763-959C-32A6B22D81EF`), not 449 - `re message-names 449` resolves to `ActorStatusNotificationMessage`. The registry now uses 121; the separate wire GUID remains unset. The payload is a **shared actor-presence payload**: three sibling facet unmarshals (`FUN_146a339a0`, `FUN_146a5f520`, `FUN_146a5f970`) all reach the same reader `FUN_146a6b3e0`, and only `FUN_146a339a0` is pinned to a name (facet table `0x148575298`). The 16-byte head is **not a proven ActorGuid**: the reader copies it raw (`FUN_1408787b0`, 16 bytes) with no byte swap while every numeric field beside it is swapped, the ctor default-inits it from `FUN_1407f7f20()`, and no consumer was reached (the apply side is a per-component vtable `+0x90/+0xa0/+0xb0`). Fifteen fields are tabulated (tail grouped through `FUN_146a6e090` at `+0x38/+0x40/+0x48/+0x50/+0x78/+0xa0/+0xc8/+0xcc/+0xd0/+0xf4`); the body is variable (prefix vectors at `0x50/0x78/0xa0`, two sub-records at `0xd0/0xf4`) with an **inferred** floor of ~56-59 bytes, not measured. | partial; `head16` opaque, `count_payload` and tail semantics unknown; no Rust emission |

## What the client walks

The client does three different jobs against three different programs. Mixing
them into one process is how a private server becomes a pile of routes.

| Program | Job | What we actually know | Lab today |
| --- | --- | --- | --- |
| Channel | HTTP document that gets the client to the login screen: channel list, news, images, cache validators | The client will not continue without it. Identity does not belong here. | Python gateway |
| Region | Who you are: token, credentials, entitlements, login info, world list, queue ticket | The route list is real. Many JSON bodies are still the shape the official servers returned, not values this project owns. | Python gateway |
| World | Gameplay over DTLS. One UDP socket, a 50 Hz tick, then the entry ladder below. | The tick rate and the datagram ceiling are measured. The bodies of the ladder are mostly captured. | Python world |

A captured HTTP body is allowed in the lab so the client can be opened and
observed. It is labeled unknown until someone writes the fields down here.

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

### The channel document, inventoried (2026-10-29)

The pre-login JSON the client fetches from `GET /<STEAM_APP_ID>.1063730.json` on
`d2c74t4zimux3r.cloudfront.net`. The official capture (`channelName "Retail"`) is
byte-identical across `research/notes/channel_config.json`,
`research/schemas/live/channel.json` and four `live_20261022_r1460` session files.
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

### How a rung handler receives its message

Every rung handler in this family is a virtual method of the player manager and
receives an already-decoded struct, never bytes. The self-identification
handlers sit in one vtable: `0x1484fdb78` holds the adjustor thunk
`0x146455eac` for `FUN_146455ec0` (self identification) and `0x1484fdb88` holds
`0x146447aa8` for `FUN_146447ac0` (level info).

The struct keeps the wire order, and the two container members expand:

| On the wire | In the struct |
| --- | --- |
| a length byte then the characters | a 32-byte `std::string` |
| a count then the elements | a 24-byte `std::vector` |

That is why level info is 110 wire bytes and a struct past `0xb0`. The
correspondence is a model read off two handlers, not a proof for a third, and
self-identification is where it breaks: the model predicts a 21-byte body for a
`0x38`-byte struct with an empty vector, but the real record is 12,702 body
bytes, which no integer element count reconciles with that model (it lands on
`c = 3170.25`). The model is not wrong about strings and vectors; it is
unverified for this message, and the size says the message carries far more than
the struct's shape suggests.

## World entry ladder

Order is part of the meaning. Sending two rungs in one burst crashed the
client. Sending them out of order leaves the client stuck with no error.
Each rung is valid only in the state the previous rung produced.

### The ladder is a numbered state machine

`GameConnectionWrapper` keeps its state in an int at `this + 0x1530`, and
`FUN_14644b330` dispatches it with `switch (state - 4)`. Every transition logs
`Update state %s to new state %s`, resolving both names through one table at
`0x1484fb420`, indexed by the state number itself:

| State | Name | What moves the client out of it |
| --- | --- | --- |
| 4 | `Disconnected` | — |
| 5 | `QueryGameUpdateCheck` | HTTP |
| 6 | `WaitingForGameUpdateCheck` | |
| 7 | `QueueGameLogin` | HTTP |
| 8 | `WaitingForQueuedLogin` | |
| 9 | `QueryForRemoteConfigClass` | HTTP |
| 10 | `WaitingForRemoteConfigClass` | |
| 11 | `ObtainREPRequirements` | HTTP |
| 12 | `WaitingForREPRequirements` | |
| 13 | `StartREPConnection` | DTLS begins here |
| 14 | `WaitingForREPConnection` | the registration response, 88 captured bytes |
| 15 | `WaitingForActorGameConnection` | self identification |
| 16 | `WaitingForSpawnPoint` | level info |
| 17 | `WaitingForPlayerSpawn` | the spawn record |
| 18 | `InGame` | — |

The transition helper `FUN_146467910(this, n)` sets the state to `n + 4`. Read
as a whole this is the whole ladder, numbered, from the client's own strings:
no rung number is guessed.

### The first typed exchange, measured

The official 1.365 replay holds 177 records. In sequence order its opening is,
with the names the fixed scanner now resolves:

| seq | dir | type | bytes | name |
| --- | --- | --- | --- | --- |
| 0x00 | W | `0x13` | 2,750 | `RegistrationRequestV3Msg` |
| 0x01 | R | `0x3` | 88 | `RegistrationResponseMsg` |
| 0x02 | R | `0x15d` | 12 | `PingMsg` |
| 0x03 | W | `0x15d` | 36 | `PingMsg` |
| 0x04 | R | `0x40a` | 76 | `CalendarConnectedMsg` |
| 0x05 | R | `0x1be` | 76 | `CoatlicueTimingConfigurationConnectedMsg` |
| 0x06 | R | `0x65c` | 12,706 | `PlayerManagerSelfIdentificationMsg` (measured 2026-10-25; the earlier `LastSpawnedBotCharacterId` was an adjacency error, see "Next meaning to earn") |
| 0x07 | R | `0x651` | 4 | `ReceivePlayerSpawnPointMsg` (named 2026-10-26; body is the typed header alone) |
| 0x08 | R | `0xa4` | 20 | `ClientAddEntryMsg` |
| 0x09 | R | `0xca4` | 102 | `EventNotificationComponentClientFacet_SyncNotifications` |
| 0x0a | R | `0x14f` | 12 | `TimeSynchMsg` |
| 0x0b | R | `0x18a6` | 40 | `GridTrackingComponentClientFacet_UpdatePhasing` (named 2026-10-26) |
| 0x0c | R | `0x1b88` | 42 | `GlobalStorageComponentClientFacet_ReceiveStorageSearchItems` |

Two things follow. The client speaks first, with a 2,750-byte V3 registration
request, so a private server's first job is to **answer** that, not to open the
conversation. And no greeting record exists in the capture: `Cmd_Greetings` is a
Carrier command inside the transport framing, which is why it has no type-table
slot and no client string.

### The complete map

Every rung, its transport, its wire type and how far it is proven. "Verified"
means the wire form was read from a capture and a second signal agrees; "named"
means the client's own string names the step but no body was read; "candidate"
means the evidence points at it without closing it.

| State | Name | Transport | What moves the client | Wire | Message | Bytes | Status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 4 | `Disconnected` | — | — | — | — | — | named |
| 5 | `QueryGameUpdateCheck` | HTTP | client asks | — | — | — | named |
| 6 | `WaitingForGameUpdateCheck` | HTTP | response | — | — | — | named |
| 7 | `QueueGameLogin` | HTTP | client asks | — | — | — | named |
| 8 | `WaitingForQueuedLogin` | HTTP | response | — | — | — | named |
| 9 | `QueryForRemoteConfigClass` | HTTP | client asks | — | — | — | named |
| 10 | `WaitingForRemoteConfigClass` | HTTP | response | — | — | — | named |
| 11 | `ObtainREPRequirements` | HTTP | client asks | — | — | — | named |
| 12 | `WaitingForREPRequirements` | HTTP | response | — | — | — | named |
| 13 | `StartREPConnection` | DTLS | client opens the socket | — | — | — | named |
| 14 | `WaitingForREPConnection` | REP | **client sends first** | `0x13` | `RegistrationRequestV3Msg` | 2,750 | verified |
| 14→15 | | REP | server answers | `0x3` | `RegistrationResponseMsg` | 88 | verified |
| 15 | `WaitingForActorGameConnection` | Carrier | **the actor game connection reaches state 2** | — | — | — | verified, and measured live on 1.460 |
| 16 | `WaitingForSpawnPoint` | Carrier | `[carrier+0xBC8]` becomes set | `0x663` | `LevelInfoChangedMsg` | 110 | handler and body verified; measured live on 1.460 |
| 17 | `WaitingForPlayerSpawn` | Carrier | `[carrier+0x252]` becomes set | `0x8` | `ReplicatedStateBundle` | 46,407 | **the wall on 1.460**: the bundle arrives and the client still times out |
| 18 | `InGame` | REP | the 1 Hz state stream | `0x8` ongoing | `ReplicatedStateBundle` | 7,167 | measured effect on 1.400; NOT reached on 1.460 |
| after | presence | REP | server registers an actor with the client | `0xa4` | `ClientAddEntryMsg` | 16 | measured twice for the local actor before level info; remote enter emits it before record 90 and reconnect re-registers; body `actor_id` guid16 |
| after | presence | REP | server adds actors | `0x79` | `AddActorMessage` | - | head 16 B verified |
| after | presence | REP | server removes a disconnected actor | `0xa8` | `ClientRemoveEntryMsg` | 16 | named; unmarshal `0x1407c8d90` reads 16 raw bytes (`FUN_1408787b0(...,0x10)`) on the same `ClientActorRoutingAuthorizationTrait` as `ClientAddEntryMsg`; body is `actor_id` guid16 (measured statically; live OpenSSL peer received the 16-byte body on close) |

**`0x8` is `ReplicatedStateBundle`, not `ReceiveStateBundle`.** Corrected 2026-10-26
by the registration hook: GUID for `typeIndex[8]` resolves to
`ReplicatedStateBundle` on trait `Amazon::Hub`, and `ReceiveStateBundle` appears
nowhere in the 1.460 trait registry (`aoi-trait-registry.json`). The old name is
still in older prose, in `client-functions.json` and in the lab's own log strings;
those are not evidence and should not be treated as a competing claim. The
authoritative name is this row. Reproduce with `python ef.py re message-names 0x8`.

**Measured on 1.460, 2026-10-26** (`builds.json`, session
`.azoth/logs/runs/run-20261026-1460-ladder`): rungs 14, 15, 16 and 17 are all
reached by the client itself, with no forced gate. Rung 15 closed the way the
row says it should, `WaitingForREPConnection` -> `WaitingForActorGameConnection`
followed by `actor game connection succeeds`. Rung 17 is where it stops: the
world sent the 46,407-byte bundle six times (seq 86, 89, 90, 91, 102, 108) and
the client never logged `player spawn succeeds`; at 10:02:13 it gave up on its
own schedule, `State(WaitingForPlayerSpawn) is timeout : frames 10,
currentTimeoutIntervalCount 2`. So the captured spawn that satisfied 1.400 does
not satisfy 1.460, and the open question is the interior of the bundle, not the
transport.

### `0x663` laid out to the byte

The two `LevelInfoChangedMsg` records in the official 1.365 replay (seq `0x10` and
seq `0x4d`) are **byte-identical**, 110 bytes including the 4-byte typed header.
The body is 106 bytes:

**These are RECORD offsets, and that base matters.** A note here briefly re-based this
table to body offsets and declared the old one "shifted +4"; that was wrong and is
withdrawn. The record base is what the rest of the system uses —
`replay_store.REPLAY_FRESH_LEVELINFO_TARGET` is `(0x4D, 0x0663, 0x66, 8)` and
`REPLAY_CAPTURED_LEVELINFO_KEY` is exactly `record[0x66:0x6e]` — and the table sums to
**110**, the full record, not 106. Both are right; they are different bases. Never
quote these numbers without saying which base.

| Record offset | Size | Bytes, identical in both records | Field |
| --- | --- | --- | --- |
| `0x00` | 4 | `00 01 a3 19` | typed header, prefix varint 1635 |
| `0x04` | 21 | `14` + `NewWorld_VitaeEterna` | `azstr` 20, the level name |
| `0x19` | 31 | `1e` + `coatlicue/NewWorld_VitaeEterna` | `azstr` 30, the level path |
| `0x38` | 4 | `45 00 00 00` | `be_f32` **2048.0** |
| `0x3c` | 4 | `41 80 00 00` | `be_f32` **16.0** |
| `0x40` | 4 | `46 3f c0 00` | `be_f32` **12272.0** |
| `0x44` | 4 | `46 20 28 00` | `be_f32` **10250.0** |
| `0x48` | 8 | zero | unnamed `u64` |
| `0x50` | 4 | `01 01 00 00` | unnamed. **Not** a `be_f32` (it would read `1.7e-38`), and **not** the struct's four `u8`: those are the four bytes at `0x62` (below). Which struct slot this field reaches is unmeasured |
| `0x54` | 8 | `9c fa 58 61 78 14 69 f2` | the session nonce |
| `0x5c` | 6 | `65 03 00 00 00 00` | unnamed |
| `0x62` | 4 | `01 01 01 00` | **the four `u8` the struct calls `+0xa0..+0xa3`** — measured, exact, unique in the record |
| `0x66` | 8 | `00 00 00 c1 7f 9b e4 8f` | the client context key |

**Measured live on 1.460, 2026-10-26** — `reverse/probes/client/frida-levelinfo-struct.py`
read the decoded struct out of `FUN_146447ac0` (`args[1]`, the second argument) while the
client entered the world. Everything below is read from that struct, not inferred.

*The four values are floats to the client, and the swap is proven.* The struct holds
`0x45000000`, `0x41800000`, `0x463FC000`, `0x46202800` — i.e. **2048.0, 16.0, 12272.0,
10250.0** — while the record holds those same bytes in the opposite order. The handler
copies verbatim (`*(u32*)(dst+0x50) = *(u32*)(src+0x50)`), so the **byte swap happens in
the deserializer**, before the handler. That closes the question the bytes alone could
not: the big-endian reading is what the client believes.

*The strings are measured, not inferred.* `+0x00` is `NewWorld_VitaeEterna` (size 20) and
`+0x28` is `coatlicue/NewWorld_VitaeEterna` (size 30) — exactly the `azstr` payloads at
record `0x04` and `0x19`.

*The dedup key is measured end to end.* `+0xa8` = `831069611151` = `0xC17F9BE48F` =
`record[0x66:0x6e]` read big-endian. This is the field the handler compares against the
cached value, and it is the same constant the lab already uses
(`REPLAY_CAPTURED_LEVELINFO_KEY`), so the wire→struct link for that field is now
confirmed rather than assumed.

*The flags are measured, and they moved a row.* `+0xa0..+0xa3` = `[1, 1, 1, 0]`, and that
exact 4-byte sequence occurs at **one** offset in the whole record: `0x62`. So the bytes
the table used to call a single 10-byte "tag block" at `0x5c` are really **6 unnamed
bytes followed by the four flags**. `+0xa0` and `+0xa1` and `+0xa2` are all `1`, which is
why the `+0xa2` state-transition branch fires on this record; `+0xa3` is `0`.

*What the four floats are is still unnamed, and one reading is now refuted.* The pair is
geometric (`2048 / 16 = 128` exactly, `12272 / 16 = 767` exactly), which suggested
12272 and 10250 were world coordinates. **They are not the player's position.** Across
7,216 position samples already on disk the local player sits at x 9023..9362, y
2743..3027, z 58..88; 12272 and 10250 fall outside every one of those ranges. Whatever
they describe, it is not where the player is. Naming them would still be a guess, so
they stay unnamed — but the coordinate hypothesis is retired, not merely unproven.

*A control that failed, recorded so nobody repeats it.* The probe also tried to call the
client's own position accessor (`FUN_140fddfa0`) inside the handler. It raised
`access violation accessing 0x900000001`: the handler runs while the world is still
loading, so the holder is not valid yet. That call must be made from a settled tick, not
from inside a message handler. It does not affect the struct reading, which succeeded.

**What the handler actually consumes, decompiled 2026-10-26.** `FUN_146447ac0`
(`0x146447ac0-0x146447f4f`) reads exactly three struct offsets and nothing else:
`+0xa1` (one byte, logged), `+0xa2` (one byte, gates a state transition), and
`+0xa8` (eight bytes, compared against the cached value — the dedup key). It then hands
the whole message to `FUN_146403a70`, which copies it field by field into the component
struct and in doing so **proves the field order**: `0x20` string, `0x28` string,
`0x50..0x5c` four `u32`, `0x60` `u64`, `0x68` `std::function`, `0xa0..0xa3` four
`u8`, `0xa8` `u64`.

So the level name, the level path and the context key are the only three values the
client acts on. Everything else is carried and ignored — which is why Rust may encode
them as the captured constants once this row says so, and why leaving them unnamed
does not block anything.

Two corrections this settles:

- **`0x54` is not a per-record nonce.** The two records are byte-identical, so
  whatever sits there is constant inside a session. Calling it a nonce invited a
  rewrite that no observation supports. The only field the lab deliberately
  rewrites is the 8 bytes at `0x66`.
- **The tail was never unexplained.** `replay_store.REPLAY_FRESH_LEVELINFO_TARGET`
  names exactly `(seq 0x4d, type 0x663, offset 0x66, length 8)`, and
  `REPLAY_CAPTURED_LEVELINFO_KEY` is the very byte string in this table, so
  `remap_fresh_levelinfo_key` is remapping the client context key. That is the
  measured meaning of the last 8 bytes and it was already in the code.

The four groups at `0x38` read as big-endian floats as `2048.0`, `16.0`,
`12272.0`, `10250.0`. That is a reading, not a meaning: one session and two
identical records give no second signal, so those four, the zero `u64`, and the
bytes at `0x50` and `0x54` stay unnamed. They are the whole remaining debt on
this rung, and Rust may encode them as the captured constants once the row says
so — the handler reads none of them.

### The last three rungs are Carrier state, not messages

This is the single most important correction in this inventory, and it was in the
client's own log the whole time. The 1.460 official session's `Game.log` shows:

```
08:27:55.006  GameConnectionWrapper: start actor game connection
08:27:55.006  Update state WaitingForREPConnection to new state WaitingForActorGameConnection
08:27:55.105  GameConnectionWrapper: actor game connection succeeds
08:27:55.105  Update state WaitingForActorGameConnection to new state WaitingForSpawnPoint
08:27:55.209  [GameMessagePort] LevelInfoChanged
08:27:55.381  GameConnectionWrapper: spawn point found
08:27:55.381  Update state WaitingForSpawnPoint to new state WaitingForPlayerSpawn
```

So the transition out of state 15 is the **actor game connection succeeding**, and
the transition out of 16 is the **spawn point flag**. Three tiny leaf functions
read those Carrier flags, and their addresses on 1.460 are verified:

| Carrier flag | Address on 1.460 | Body |
| --- | --- | --- |
| `[carrier+0xA0] == 2` | `0x145A934A0` | `cmp dword [rcx+0xA0],2 ; sete al ; ret` |
| `[carrier+0xBC8]` | `0x145A916F0` | `movzx eax, byte [rcx+0xBC8] ; ret` |
| `[carrier+0x252]` | `0x145A934F0` | `movzx eax, byte [rcx+0x252] ; ret` |

None of the three has a `.pdata` entry (no stack, no frame), which is normal for a
leaf and is why walking the function table cannot find them.

**What this means for the rung that was blocked.** _(Superseded 2026-11-05: the
paragraph below is falsified by measurement — see `odd/tasks/carrier-inbound.md`
L34/L36/L7. Rung 15 IS moved by the `0x65c` self-ident handler, which writes
`[carrier+0xA0]=2`; the client does not parse that record against the Rust server
because the post-registration ladder never reaches its stream parser.)_
Rung 15 is *not* a message. It
is not `ClientAddEntryMsg` (`0xa4`), and it is not the 21-byte body the lab carries.
A private server moves the client out of 15 by completing the Carrier actor game
connection, which is a transport job. `PlayerManagerSelfIdentificationMsg` still
exists and its handler still spawns the player, so it belongs to the rung-17 path,
not to rung 15. The `0xa4` actor-id message is what tells the client WHICH actor it
is, which is a precondition for that spawn, not the transition itself.

**`0xa4` is byte-order-confirmed against a second record (2026-11-09).** The card
used to carry its one field as `opaque(actor_id)`, which the codegen gate refuses,
so `everfall-wire` had no `0xa4` codec at all. The field is a plain 16-byte GUID and
the vocabulary has `guid16`, so the card now emits `MsgClientAddEntry`. What earned
that promotion is a cross-check rather than a re-read of the same bytes: the id
`1a 95 4a bc 4b 31 85 bf be 37 c3 d8 59 26 18 e0` read big-endian is
`0x1a954abc4b3185bf`, and the client's own `0x1098` `SyncToClient` carries exactly
that value as its second head u64 `local_actor_id_word0` (`bf85314bbc4a951a` read
little-endian) - two different records, two different directions, one identity. The
test `client_add_entry_names_the_same_actor_the_time_sync_does` asserts both
spellings, so the byte order cannot silently flip.

Three rungs stalled the ladder, each for a different reason, and the reason
matters more than the status:

- **15** — **corrected 2026-11-05: NOT a transport question.** It is moved by the `0x65c` handler (see L36/L7). The rung is left when the Carrier
  actor game connection reaches state 2 (`[carrier+0xA0] == 2`, getter at
  `0x145A934A0`), not when a message arrives. `ClientAddEntryMsg` carries the
  player's 16-byte actor id and arrives immediately before level info, but it is a
  precondition for the spawn rather than the transition.
- **17** — the record and its payload layout are verified, including the actor id
  at 29,731 and the position at 38,332/38,336. The 48 fragment boundaries are now
  measured live and all 48 fragments are named; see the spawn row.
- **presence** — `AddActorMessage` is wire `0x79`, not decimal `449`, and its head is a
  proven 16-byte fixed read that is *not* proven to be an actor id.

The one rung with no wire type at all is greetings, because it is a Carrier
command rather than a message. That is the complete map: 15 states, four rungs
with verified wire forms, one rung answered by a Carrier flag, and two open with a
named reason each.

| Rung | Client state it moves | What it is | Evidence |
| --- | --- | --- | --- |
| Registration response | `WaitingForREPConnection` (14) → `WaitingForActorGameConnection` (15) | Wire type `0x3`, 88 bytes, **decoded on `30fe6461…` and matched to the 1.365 replay** (`0x1_T0x3_R.bin`): header `00 01 03`, then f1 `u32` BE `0` at `0x03`; f2 `u64` BE `0x0B888D68706C415B` at `0x07..0x0e`; f3 a prefix-varint-length (`0x20` = 32) opaque block at `0x0f/0x10`; f4 a prefix-varint-length (`0x23` = 35) string `[RETAIL].Javelin.1.365.6031.6006993` at `0x30/0x31`; f5 four bool bytes `01 00 00 01` at `0x54` (4+8+1+32+1+35+4 = 85 body + 3 header = 88). The MARSHAL is `0x1407cd050` and the UNMARSHAL `0x1407cd1e0` (facet vtable `0x147f47950`); they agree field for field. **Corrections:** the old read treated `0x0b` and the following 8 bytes as separate fields - they are one `u64` BE; and the leading `#` of the version string is its length byte `0x23`, not content. The handler `FUN_1464768a0` on `30fe6461…` (vtable slot `0x148503e28`) logs `received registration response from REP`, passes the message to the virtual setter at **`+0x2d0`** with the label **`Server version`** (`.rdata` `0x1484ffe38`), then reads the client's own version through slot **`+0x50`** of the client object and writes it through slot **`+0x110`**. It does not compare the two; whether anything behind those slots does is unmeasured. **Measured live 2026-10-26:** the lab still declares `[RETAIL].Javelin.1.400.6031.6004151` (`v3.py:23`) to a 1.460 client and the client logs exactly that, so the recommendation below is not yet in the code. Two independent signals therefore agree: the handler names the field, and the captured body contains it. The server reports its own build, and in that capture server and client agreed at 1.365, so a 1.460 client should be sent `server_version` = `[RETAIL].Javelin.1.460.6033.6024067` (35 bytes, length byte `0x23`), with f5 `00 00 00 00` (the 1.365 capture carried `01 00 00 01`, which a 1.400+ client reads as AC-required - candidate). This rung is a version handshake, not a gameplay body. | version string verified |
| Greetings | GridMate peer handshake | A **Carrier command**, not an application message: `Cmd_Greetings` = command byte 1 inside a Carrier record. It has no type-table slot, the 1.460 image contains no `Greeting` string at all, and the 1.365 replay has no record for it among its 177. The ladder's first typed exchange is the client's `RegistrationRequestV3Msg`, not a greeting. | transport-level, no typed record |
| Self identification | `WaitingForREPConnection`/`WaitingForActorGameConnection` (15) -> `WaitingForSpawnPoint` (16) | `PlayerManagerSelfIdentificationMsg`. The client handler is `FUN_146455ec0` on SHA-256 `30fe6461...`: it logs `PlayerManagerSelfIdentification`, returns early when the game or client-SDK pointer is null, copies the message into the player-manager component, sets an identified flag at component `-0x7f0`, and either spawns from the debug cvars or delegates to `FUN_14167cc70`. Its decoded struct is `0x38` bytes: `0x00` u32, `0x08` `std::vector<u32>` (24 bytes), `0x28` u8, `0x2c` u64, `0x34` u32. Only `0x28` is named: non-zero switches placement to the debug cvars and skips the real spawn. **The body is now measured** (2026-10-26): a 135-byte prefix, a **56 x 56 grid of big-endian `u32`** (12,544 bytes) whose cells are an 8-value enum with `0xFFFFFFFF` = empty, and a 27-byte tail; `struct+0x00` is 56, the grid side, and the vector holds 3,136 elements. Two 16-byte GUIDs are redacted (prefix `0x05`, tail `0x3192`) and only the prefix one has a lever. The grid's meaning is **now known (2026-10-29)**: it is a **consumed spawn-distribution layout** - the handler delegates into `FUN_14167cc70` -> `FUN_1417abe30` -> `FUN_141680460` -> `FUN_14173edd0` (side = round(sqrt(count)) = 56) and `FUN_141680f70` `CalculateEvenDistributionPosition`, which reads the vector and each cell as a spawn-group key and maps a cell index to world by `14336.0/56 = 256` units. **Direction corrected: `0x65c` is server -> client** (replay `R`), so the server encodes it. Only the per-value meaning of the `0`..`6` ids is unnamed. The message is registered in `Javelin::ClientMessagesTrait`, the same trait as `LevelInfoChangedMsg`. (Superseded text removed 2026-10-26: this paragraph used to say `0x65c` was `LastSpawnedBotCharacterId`, and later that the wire order was open by one byte -- the first was the adjacency defect corrected in `b7d106e`, the second was a wrong model now replaced by measurement.) | handler, struct and body measured; grid semantics unnamed |
| Level info | `WaitingForSpawnPoint` (16) → `WaitingForPlayerSpawn` (17) | `LevelInfoChangedMsg`, wire type `0x663`. The handler is `FUN_146447ac0` on `30fe6461…`, the next virtual slot in the same vtable as the self-identification handler, and it reads only three struct offsets: `+0xa1`, which it logs as `levelInfo.m_clientContextInstanceId`, `+0xa2`, and `+0xa8`, which it compares against the slot it cached last time and **returns early when they match**. The body is parsed end to end on the 1.365 replay record `0x10_T0x663_R.bin`, 110 bytes: `00 01 a3 19`, `14`+`NewWorld_VitaeEterna`, `1e`+`coatlicue/NewWorld_VitaeEterna`, four big-endian floats `2048.0 / 16.0 / 12272.0 / 10250.0` at `0x38`, `u64` zero at `0x48`, `01 01 00 00` at `0x50`, an 8-byte per-record nonce at `0x54`, `65 03 00 00 00 00 01 01 01 00` at `0x5c`, and the 8-byte `level_context_key` `00 00 00 c1 7f 9b e4 8f` at `0x66`. The key is named: it is the dedup key, proven by the early return above and independently by the lab's own capture note that a repeated `0x663` with the same key is ignored. | partial, measured |
| Spawn | `WaitingForPlayerSpawn` (17) → `InGame` (18) | Record type `0x8`, record id 1, 48 fragments, 46,393 payload bytes. **Measured on the 1.365 replay** (`0x6c_T0x8_R.bin`, 46,407 bytes total): `00 01 08` then a run of `01`/`00` flags to `0x0b`, then the varint `d9 a9 05` = 46,393, and exactly that many bytes follow. The payload is `[record_id = 1][fragment_count = 0x30 = 48][48 fragments]`, where a fragment is `[varint key][varint type_index][payload]` with **no length field**. Verified offsets inside the payload: `actor_id` 16 bytes at 29,731 (preceded at 29,727 by `00 00 00 02`), `position_x` BE f32 at 38,332 = 9343.6416, `position_y` BE f32 at 38,336 = 2786.7327. The actor id bytes match the constant the deleted crate pinned, byte for byte, and the 1,802 redacted bytes match its declared redaction count. The capture carries this same record **24 times** and all 24 payloads are byte-identical, so it is fully static. The 48 fragment boundaries are **not** derivable from the bytes -- a byte walk on the small variant (record id 1, 9 fragments, 7,152 bytes) is exhaustive and admits only a degenerate path, so the constraints are insufficient, not merely expensive. They were **measured live** instead (2026-10-18, 25 identical copies), and every fragment is now named by its type index; see "The 48 spawn fragments, named". The position sits in fragment 36, `ALCReplicatedState`. | layout verified, all 48 fragments named; payloads are baseline/delta, not fixed layout |
| State stream | keeps the connection indicator quiet | The **ongoing** variant: record id 1 at 7,167 bytes with a fragment count byte of 9, carried at seq 0x73, 0x98, 0x9a, 0x9c and 0x9e. Its head is `00 01 08 01 <seq> 01 01 01 01 00 00 <len varint> 01 09`. It carries no position at all, which is why the spawn record is the server's only lever on where a player starts. The spawn itself is re-sent 24 times byte-identically, so the stream is a verbatim repeat rather than an update. | measured effect, unknown body |

Chunking is a transport fact, not a game fact. A record bigger than about 256
bytes was acknowledged and never delivered when sent as one datagram
(measured 2026-09-24). The working cut is 1100 byte chunks, one chunk per
50 Hz tick. The datagram ceiling is 1200 bytes. Above the path MTU a lost
fragment loses the whole datagram.

## Rung 17 is passed, and the wall was never the bundle

Measured 2026-10-26, build `30fe6461`, and it corrects the previous section.

**The client reaches `InGame`.** The exact sequence from `Game.log`, with the
world-phase patches applied:

```
16:38:29.674  StartREPConnection            -> WaitingForREPConnection
16:38:29.736  WaitingForREPConnection       -> WaitingForActorGameConnection
16:38:29.869  WaitingForActorGameConnection -> WaitingForSpawnPoint
16:38:29.903  WaitingForSpawnPoint          -> WaitingForPlayerSpawn
16:38:30.304  [ClientContext] Initialize()
16:38:30.337  Loading level NewWorld_VitaeEterna
16:38:30.787  player spawn succeeds, in game
16:38:30.787  WaitingForPlayerSpawn         -> InGame
```

Counted over the whole run: `Initialize()` **3**, `Cleanup()` **0**, `player spawn
succeeds` **1**, `new state InGame` **1**, and **0** `Failed to unmarshal`, **0**
`ValidationError`, **0** `transportError`, **0** `OnConnectionFail`. The
`connection_player_timeout` that the previous section called the wall is absent.

**Why the earlier run failed, and why the diagnosis was already written down.**
`levers.md` recorded this on 2026-09-27: `LoadContextAndLevel` reads a virtual
predicate and hands its result to `ClientContext::Initialize` as the 7th argument,
and `Initialize` **self-cleans when that value is 0** -- the `Initialize()` log and
the `Cleanup()` log are separated only by that one flag. The predicate returns 0, so
the context died in the same millisecond and every state bundle was dropped with
`clientContext == nullptr`. The fix is
`services/launcher/runtime-tools/patch-predicate-flag.py`, which forces the flag to
1 and NOPs the failure branch.

So the mechanism was known, documented and shipped. What was missing is that the
1.460 ladder runs **never applied it**. Proven rather than assumed: every launcher
log under `.azoth/logs/` from those runs contains **zero** `predicate flag` lines,
because `Start-NwPrivate.ps1` only runs the patch set under `-Watch`, and the runs
were launched without it.

**Rung 17 was therefore never a protocol problem.** The captured spawn record is
fine, all 48 fragments are fine, and the delta format question is unrelated to
whether the client ever applies them. The client was discarding the bundle for a
reason that had nothing to do with its contents.

**A defect found and fixed on the way.** `scripts/session/private-run.py` -- the
script that performs exactly this sequence -- died on
`ModuleNotFoundError: No module named 'winwindow'`. Its `winwindow` import resolves
against `scripts/gui/`, but the script lives in `scripts/session/`, and the file
moved without the path following it. Nothing had run it since, so nobody noticed.
Fixed by adding `scripts/gui` to `sys.path`. Without that one-line fix the whole
sequence below cannot be reproduced.

**The distinction that has to survive, and it did.** `InGame` is a state machine, not
a picture. The first patched run reported `InGame` while the world **never rendered**:
the tool's own verdict was "0 `[WARNING] Slice:` lines after 90s; the client is most
likely hung on a loading screen. Do NOT treat this as a rendered world", and a
screenshot showed a black screen with only the debug HUD. The acceptance criterion is
therefore the `Slice:` count, not the state name.

**Both gates are now open, measured in one run.** After restarting the world with
`AZOTH_REPLAY_LOCAL_PLAYER_UUID=character`:

| Check | Result |
| --- | --- |
| `player spawn succeeds` | 1 |
| `new state InGame` | 1 |
| `[WARNING] Slice:` lines | **26** |
| `Cleanup()` | **0** |
| `Failed to unmarshal` / `ValidationError` / `transportError` / `OnConnectionFail` | **0** |

The tool's verdict for that run was "InGame reached, world streaming (26 slice lines),
player possessed", and a screenshot shows the town of Windsward with the local player
in third person and the debug HUD reporting `RTT 0.000 ms`, `Input Latency 0.000 ms`,
`228 UPD` in and `56 UPD` out. So this is a rendered, possessed world, not a state
machine reporting success over a black screen.

**The second lever, which is what opened the render gate.** `levers.md` records
`AZOTH_REPLAY_LOCAL_PLAYER_UUID=character` as the possession fix and as gate 6: the
client's local-player gate compares the UUID in a `PlayerComponentClientFacet` against
the character UUID in its local option store, and only a match lets the manager context
be set. That lever defaults to **`off`** in `rep.py` and is read **at import**, so
turning it on requires restarting the world, not just setting it in a shell. Setting it
in the shell before `python ef.py dev`, and confirming it in the world's own `config`
event (`replay_local_player_uuid: character`), is what turned the first patched run's
black screen into the rendered world above.

**The third thing, and it is a timing fact rather than a lever.**
`scripts/session/private-run.py` waits a fixed **20 s** after the window appears before
sending the splash Space, then a `--settle` window before patching. On 1.460 those 20 s
land on the **title screen**, which ignores the scan code, so the Space is wasted and
every later click lands on a client that never left the title; the symptom is
`Unable to call JavelinGame::RequestHandleLoginSteps - Auth manager does not exist`,
which reads like an auth failure and is not one. With `--settle 55` the client reached
character select and the click path worked. The failure is silent -- the script cannot
tell a title screen from character select -- so a screenshot is the only honest check.

**What this means for the project.** The ladder is not the wall any more, and the
remaining work is naming field layouts and then writing Rust, not unblocking the
transport. Two things must stay true for that to hold: the world-phase patch set must
be applied (it is, via `private-run.py`), and the world must be started with the
identity lever (it is not a default). A run without either reproduces the old failure
and will look like a protocol bug.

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

### The spawn baseline extents and its two write spans

Measured again 2026-12-19 on build `30fe6461`, from the committed bytes:
`research/fixtures/wire/wire-bodies.json` carries wire `0x8` from
`corpus:0x2a_T0x8_R.bin`: 46,407 B total = 3-byte typed header `00 01 08` +
an 11-byte bundle prologue + the 46,393-byte record payload (2-byte `[01 30]`
head + 48 fragments). `0x25_T0x8_R.bin` is **not** the baseline source: its
16-byte datagram preamble leaves `0x0d` at bundle offset 15 where the typed
marker's `0x00` belongs, so no offset gives a body `bundle::decode` accepts;
`0x2a` is the same bundle with an intact marker at offset 0. The byte-only walk
for boundaries remains negative, but the live-measured `off_in_payload` table
pins them.

`scripts/export/export-spawn-fragments.py` derives and checks each fragment's
`header_size` and `payload_length` in `research/derived/spawn-fragments.json`.
Every header is `[prefix-varint key][prefix-varint type_index]` and decodes to
the stored key and type index: 45 headers are 3 B and 3 are 2 B (141 B total);
payload lengths come from the next boundary and sum to 46,250 B, so
141 + 46,250 = 46,391 B of fragments plus the 2-byte record head = 46,393 B.

- **`local_player_uuid`**: fragment 17 (key 9, type 3935
  `PlayerComponentReplicatedState`), **fragment payload offset 33**,
  length 16, type `guid16`: record payload **11,783..11,798** (wire-bodies
  body offsets **11,794..11,809** inclusive). The capture redacted it to zeros;
  it is immediately followed by the prefixed display name
  `0a "Mixed Nuts"` at payload 11,799. The client gate at `0x14683c8d0`
  (`client-functions.json` `local_player_facet_uuid_field`) compares that
  UUID with the character UUID in its local option store, and
  `AZOTH_REPLAY_LOCAL_PLAYER_UUID=character` (`levers.md`,
  `test_local_player_uuid.py`) fills exactly this span and turns the black
  screen into the rendered, possessed world.
- **`actor_id`**: fragment 23 (key 0, type 10 `GdeMetadataReplicatedState`),
  **fragment payload offset 22**, length 16, type `guid16`: record payload
  29,731 (wire-bodies body 29,742), bytes `1a 95 4a bc ... 26 18 e0`,
  preceded by the `00 00 00 02` anchor at record payload 29,727.

**Remote actor, partial (`envelope.state-bundle.remote-actor`, 2026-12-20).**
The redacted replay's `0x8a_T0x8_R.bin` contains record 90, 665 payload bytes.
Its 16 header candidates match distinct key/type pairs in `spawn-fragments.json`
(registry build `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`;
the replay's executable hash is unknown). Key 0/type 10 at payload 432 has
the same 22-byte prefix as the local spawn, followed by `actor_id` at 456..472.
This identifies the actor for the recipient. Key 16/type 11 at 322 has a
108-byte body with a candidate absolute X/Y at payload 374..382. Its group-0
mask differs from the local stream. The other bodies, including the rest of
type 11, remain `envelope.state-bundle.fragment.payload`. The first 665 bytes
of `0xac_T0x8_R.bin` differ only at offsets 333..335 and 373 inside type 11;
297 more bytes follow. The final audio fragment width agrees with the spawn.
Across 22 first-record remote samples (12 distinct actors), group-0 mask
`0x21ff3fafffffff` is constant. Candidate walk for this mask only: after
the mask skip 22 bytes (`remote_prefix`, unsplit), read four triples of
prefix varint, u16, prefix varint, then skip two bytes (`remote_before_xy`).
The result matches the lab position search at +50 (14 samples) or +51 (8).
For record 88, `0x84` to `0xa8`, the second triple's final varint grows by
one byte while the same XY pair moves from +50 to +51. The scan is a
cross-check against a heuristic, not client-side evidence. The generated
local stream codec does not cover this mask. Keep this walk in tests.
**Field `worldPosAbs` at group-0 mask bit 27 (independent second signal):**
the local spawn ALC body (record 1, key 16/type 11 at payload 38310) has group
mask `0x03` and group-0 mask `0x20ff3fae001c03` (bits 0,1,10,11,12,25,26,27,29,31..);
the already-measured spawn X/Y `46 11 fe 91 45 2e 2b b9` sits at its field start
(payload 38332, see `flow.world-entry.rung.spawn.body`) after the bits 0..12
fields. The remote record-90 body has the same bit 27 selected and the candidate
X/Y at body offset 50..57 (`payload 374..382`). Therefore the field is named
`worldPosAbs`, encoded as two big-endian f32 (`x`, `y`) with no z/delta/scale on
the wire; the field is 8 bytes in both fixtures. The 41 bytes before it (including
variable-width bit 11/12 fields, the four slayer triples and the two bytes at
bits 25/26) are opaque under id
`envelope.state-bundle.remote-actor.before-position`; the 50 bytes after it are
opaque under `envelope.state-bundle.remote-actor.after-position`. The other
fourteen record-90 fragments stay `envelope.state-bundle.fragment.payload`. The
remote mask has more selected bits than the local card; a separate remote
codec/fixture template is partial, not a general ALC card. Client-side reader
trace and visible remote rendering remain unverified; this row permits only a
partial, fixture-specific emission with the measured mask and opaque runs, not
a general encoder. Live 1.460 two-client test (2026-12-20,
`.azoth/logs/runs/run-20261220-124242-multiplayer/`): the Rust worldd sends
`ClientAddEntryMsg` (wire 0xa4, 16-byte `actor_id`) when a remote actor first
becomes present to an observer, then record 90 one 4 ms chunk gap later, and
re-registers after a removal; moves send record 90 only. On leaving
AOI/disconnect it sends `ClientRemoveEntryMsg` (wire 0xa8, 16-byte `actor_id`).
With 0xa4 + record 90 the 1.460 client instantiates the remote slice and logs
exactly 26 `Slice: Couldn't get Transform component on the slice!` warnings for
`slices/remoteplayer.dynamicslice` at the remote-enter instant (0 warnings
before the peer arrives) and draws no remote body; A's screen stayed unchanged
when B moved 16.5 units. Before 0xa4 emission was added (attempt 1) record 90
alone drew no remote body; its post-join Game.log was not preserved, so its
warning count is not claimed. Verified OpenSSL peers received 0xa4 + record 90 on
enter, 0xa8 on close, and 0xa4 + record 90 on reconnect
(`verified-conn-and-move.json`, `verified-remove-reconnect.json`). Remote
client rendering therefore remains unverified/blocked on this client build;
no claim of visibility is made. Static evidence for 0xa8: descriptor record function `FUN_1407ec920`
installs vtable `0x147f45d88` whose slot 5 `FUN_1407c8d90` reads 16 raw bytes
with `FUN_1408787b0(..., 0x10)`, matching `ClientAddEntryMsg`'s 16-byte `actor_id`
shape on the same trait. See `everfall-wire/tests/remote_actor.rs` and
`envelope.state-bundle.remote-actor`.

**Remote render-side block, live log 2026-12-20 (`envelope.state-bundle.remote-actor`,
continuation).** On the private 1.460 client (installed build
`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`, private copy
`97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`, not stock)
the normal `remoteplayer.dynamicslice` swap for remote actors creates 12 remote
entities of 61 components with plausible X/Y/Z transforms (Z 82-88) alongside
the 126-component local player entities. The 26 `Slice: Couldn't get Transform
component ... remoteplayer.dynamicslice` warnings are empty prefab entities
with 0 components and are not the cause; the entity loop continues. Synthetic
Transforms attached to those empty entities only produce "more than one root"
errors. The 61-component set is a strict subset of the 126-component local
player (Character, PlayerAppearance, SkinnedMeshComponent,
AsyncRenderTransformComponent, Transform `484ae67d`, PlayerPositionTracking,
Interest and others are present; no remote-only component type). Render-side
payloads differ from the visible local player: the remote
`AsyncRenderTransformComponent` client facet (`component+0x80`) is largely
zero (`f+0x48,0x50,0x58,0x60,0x68` = 0; `f+0x30` = 0x64 vs 0 local;
`f+0x78` = 0x3e8 vs 0x3e7; body `+0x130/+0x1d0/+0x1d8` zero vs nonzero local),
`SkinnedMeshComponent` fields `+0x17c` (differs from local `0xc9`), `+0x1b8`
(`0xf`), `+0x1c8/+0x1d0/+0x1e0` zero vs nonzero local, while `+0x178` matches
(`0x3e8`/1000); `PlayerAppearanceComponent` does carry a distinct nonempty
payload per actor. These offsets are raw client-memory observations only; no
field is named or promoted, and they do not establish semantics. Discarded:
the slice Transform warnings; no-swap (removes warnings and loads
`player.dynamicslice` but creates no remote 61-component entities); GDE flags
`+0x15e`/`+0x15d`; injected `0xa4`; duplicating spawn record `0x2a` under slot
95 (crash at fault offset `0x165b917`); record-90 bytes/UUID/slice GUID/subasset;
forcing position in the record; `AsyncRenderTransform` as world position (it
does not contain it); and `SkinnedMeshComponentRenderNode` (not an entity
component on either side). Remote entities are created but not rendered; the
block is client render-side initialization/attachment or portrayal, not more
record-90 bytes. Next lever is a temporal local-vs-remote render-side probe, not
more record-90 bytes. Evidence (outside repo, read-only):
`D:\Dev\Azoth\.azoth\logs\runs\run-20261220-wrapup\summary.md`,
`D:\Dev\Azoth\.azoth\logs\runs\run-20261220-2110-components\` (`components.jsonl`,
`comps-dump.jsonl`, `components.jsonl.txt`),
`D:\Dev\Azoth\.azoth\logs\runs\run-20261220-1500-remote-gde-investigation\summary.md`,
and `D:\Dev\Azoth\.azoth\logs\runs\run-20261220-124242-multiplayer\summary.md`. See
also the correction in `research/docs/state-application.md`.

**Remote visible bodies, live 2026-12-22 (`envelope.state-bundle.remote-actor`,
continuation).** On the same private 1.460 copy (`97f17df3...`; installed stock
`30fe6461...` untouched, EAC Stopped), a two-field runtime shim draws the
already-created remote bodies: `*(u32*)(renderNode + 0x40) |= 0x10` lets the
render node enter the render-list gate `FUN_146ba39e0`, and
`*(u32*)(CCCharInstance + 0xcf0) &= ~0x2000` makes `FUN_146e5ac20` take the
part-drawing branch `FUN_146e33ce0` instead of `FUN_146e3d040`. Raw handles and
offsets for this build: renderNode = `SkinnedMeshComponent + 0x1c0` (ctor
`0x140b19050`), CCCharInstance = `*(renderNode + 0x5c0)` (ctor `0x146e0c3c0`,
vtable `0x1485c2850`). The two-bit differential (run-22) leaves `rn+0x1fb=1`,
`rn+0x277=1`, `helper+0x250=0` redundant; run-23 applies the shim to 11 of 12
remote entities (one E-only control stays out), the renderNode list rises
2005 -> 2016 and screenshots show 3 remote bodies in the street. These offsets,
VAs and bit numbers are raw client-memory observations only; no client field or
wire field is named or promoted.
The real initialization route is still missing: all 12 `remoteplayer` GDEs
return NULL for the `GDE+0x20` listener lookup, while the two `other-8` GDEs
carry a listener (vtable `0x149f78720`, thunk `0x14698e490 -> 0x146741930`)
installed once by `FUN_1468798b0` from metadata-owner/component records (0x70
bytes each) whose descriptor `+0x30` is non-null. `GdeMetadataReplicatedState`
(key 0/type 10, 38 B) for remoteplayer carries only the
`slices/remoteplayer.dynamicslice` slice instance and `actor_id`; the client
creates no metadata records for that slice and the server cannot put the
descriptor list in the 38-byte payload. Borrowing the other-8 context corrupts
the client (P0g) and a hand-forged listener was not tested.
Pose and nameplate remain open: with the shim the remote `helper+0x240` stays at
2 while local advances 353 -> 714, the 43 part matrices stay in bind/T-pose,
part `+0x10` is 0 vs `0x4000` local, helper vectors `+0x2f0/+0x920/+0xd18` stay
null and `rn+0x480` rotation stays identity (position is correct).
`PlayerNameTagComponentClientFacet` is never called (0 calls) and remote record
90 carries no type 100 `PlayerNameTagComponentReplicatedState` (GUID
`1774c5d5-...`); the remote roster is 61 components vs 126 local with 0
remote-only. Remote positions did not move in the static replay. Evidence
(gitignored): `.azoth/logs/runs/run-20261222-render-init-21..27/` summaries
`summary12.md`..`summary15.md`, trace JSONL and `view-after*.png` captures;
probe `reverse/probes/client/frida-remote-render-shim.py` (temporary shim, not
the real route).

**Remote draw matrix, all-12 sampling, run-32 forensic, h240/nameplate statics
(live 2026-12-22, after `4234bff6`; same private copy `97f17df3...`, stock
`30fe6461...` untouched, EAC Stopped).** Continuation of the raw-observation
chain; still no client or wire field named or promoted. The remote body draw
consumes `renderNode+0x480` (3x4 row-major matrix, indices 3/7/11 = X/Y/Z),
not the Transform component: writing index 3 (+X), 7 (+Y) or 11 (+Z) moved the
shim-drawn body on screen, +2.5 in X/Z put it on the roof, and restoring it
returned the body to the street (`view-p0y53b-*`, `view-p0y53-*` captures in
run-53). The Transform component offsets `+0x14c/+0x15c/+0x16c` are resynced by
the game in <50 ms and do not move the draw. A+E after world-visible draws the
body (T-pose, run-53). All-12 sampling in 4 fresh sessions (runs 49/51/52/53):
fe77 and 3c757 always in position A (`[9351.7939,2751.8801,87.4733]` /
`[9345.2646,2781.7849,87.5133]`) with base flags (`rn40=0x902004` /
`0x4090200c`, `cf0=0x2005`, `h240=2/1`, `inList=false`); never native B or
native A/E. Facet `+0x30/+0x78` garbage is intermittent also in A, so it is
not a run-32 signature. A repeated-hooks bug in probes 51/52 crashed
frida-agent; fixed in probe53. Run-32 forensic: fe77 was already drawn in
T-pose in run-32's own frames (view-before 15:39:11, view-after-late
15:39:32) before part1/direct and without A/E, at position B
`[9350.46,2752.1614]` and with camera 156.47 deg that moved it out from behind
the ramp; run-46 replicated probe32 and failed, and the native run-32
condition was not reproduced in 4 fresh sessions. User captures show T-pose +
nameplate, not remote animation; the new blob `7e70` is a T-pose close-up
without nameplate taken after the client closed (not run-32). `helper+0x240`:
static writer candidate `FUN_146c01800` (`*(param_1+0x240)=*(param_2+0x19)`),
no direct callers (virtual/indirect), no runtime VA captured (watchpoint
failed). Nameplate: factory `0x143e99f40` has 0 calls and only an indirect
vtable reference `0x1482d31f0`; `record_fn 0x143ee4d80` in lambda
`0x143eafd10` and thunk `0x143ef26a0`; type 100 absent in record 90/spawn;
layout undecoded; no safe cap=1. Evidence (gitignored):
`.azoth/logs/runs/run-20261222-render-init-53/summary24.md`,
`...-49/summary23.md`, `...-9/forensic-run32.md`.

**Fixture sources for the re-encoded rungs.** `export-wire-bodies.py` now
also extracts `0xa4` (`corpus:0x8_T0xa4_R.bin`), `0x14f`
(`corpus:0x27_T0x14f_R.bin`), `0x18a6` (`corpus:0x38_T0x18a6_R.bin`),
`0x8e6` (`corpus:0x43_T0x8e6_R.bin`), `0x1096`
(`corpus:0x75_T0x1096_R.bin`) and `0x1097` (`corpus:0x76_T0x1097_R.bin`).
All six decode and re-encode byte-for-byte with their existing cards. The
Python render run re-encodes `0xa4` (`MsgClientAddEntry`),
`0x14f` (`MsgTimeSynch0x14f`) and `0x18a6`
(`MsgGridTrackingUpdatePhasing`) from their cards; the fixture holds captured
bodies only as the byte-for-byte verification source, not as raw bytes to send.

### The fragment payload is not a fixed layout

Named fragments are not the same as a readable schema, and the difference is
architectural rather than a missing afternoon of work. The same fragment type does
not carry the same bytes in the same places, measured three ways:

1. **The update omits a field the baseline carries.** Type `11`
   (`ALCReplicatedState`) has an 87-byte body in the spawn record, payload
   `38310..38397`, and the authoritative x/y pair is at payload `+20` as big-endian
   f32 (9343.6416, 2786.7327). The *same* key and type in the 9-fragment record
   (payload offset `5335`) does **not** contain that pair anywhere: searched as f32
   big-endian and little-endian, and each component alone -- zero hits in its 7,153
   bytes, while the spawn's 46,393 bytes match at `38332`. A field that is simply
   absent cannot be a fixed offset that happens to hold a stale value.
2. **The client's own reads move.** The same fragment type yields its nested
   prefix-varint reads at offsets `29, 32, 34, 37, 38, 41` in one instance and
   `33, 36, 38, 41, 43, 46` in another, with the same *values* (`31`, `1081`) at
   the shifted offsets. This is supporting evidence rather than independent proof:
   a variable-length field ahead of them would also shift them, so it rules out a
   flat fixed struct but does not on its own establish delta encoding.
3. **The mechanism exists in the build.** The client registers
   `statereplication-enable-hub-delta-compression` and `asc-enable-fragment-sharing`
   (see the 452 `javelin-server.*` cvars), so delta compression is a feature this
   build has, not an inference from the bytes.

Signal 1 carries the argument on its own -- a field that is absent cannot be a
stale fixed offset. Signals 2 and 3 say the mechanism is the plausible one; they
do not select it uniquely.

What that means: the spawn record is a **baseline** -- the first and only time the
client hears this entity's full state, which is why the position is there and
nowhere else -- and later records carry **deltas**.

**CORRECTION 2026-10-26: the delta format is no longer unmeasured.** This paragraph
used to say that "field mask, present-field list and the reference state are all
still unmeasured and none is guessable from three instances". That was true when it
was written and is now wrong: the format was recovered by decompiling the reader and
the writer, and it was never going to come from the bytes. See "The delta format,
measured" below. The rest of this section stands -- the payload is still not a fixed
layout, and there is still no offset to patch.

The consequence for the ladder is the useful part. Rung 17 fails although the
spawn bundle arrives at the right size, and a delta interpretation says why the
obvious line of attack cannot work: there is no fixed offset to patch, so "find
what the captured spawn does not supply" is the wrong question for a record whose
fields are conditional. The right question is whether the client rejects the
record or accepts it and then waits for something else, which is a handler
question and needs a hook, not more byte reading.

For the Rust port the same fact is a constraint worth having early: a server that
**echoes captured bytes** satisfies this format for free, because it never has to
encode a delta. A server that **authors** state -- spawning a second entity,
moving one, setting a component -- has to produce deltas against a reference
state the client is holding, and that encoder is the real work item. It is not
blocked by naming; it is blocked by the format, which is a different thing.

## Rung 17: the client accepts the record and waits

> **SUPERSEDED 2026-10-26 -- rung 17 is passed.** Everything in this section is
> still true about the run it was measured on, but that run launched the client and
> clicked Play **without the world-phase patch set**. With the patches applied at
> character select, the same build reaches `player spawn succeeds` and `new state
> InGame`. The wall was never the bundle's contents: it was
> `ClientContext::Initialize` self-cleaning because the predicate returned 0, which
> dropped every bundle with `clientContext == nullptr`. Read the section below for
> the diagnosis of the unpatched run, and "Rung 17 is passed, and the wall was never
> the bundle" for the correction.

The open question after the spawn fragments were named was whether the client
**rejects** the captured spawn or **accepts it and waits** for something. The
client's own log answers it, with no probe and no new address: it accepts.

Measured on the 1.460 run in `.azoth/logs/runs/run-20261026-1460-ladder/`:

| Signature | Count | Meaning |
| --- | --- | --- |
| `Failed to unmarshal` | **0** | nothing was rejected as malformed |
| `ValidationError` | **0** | nothing was rejected as invalid |
| `player spawn succeeds` | 0 | the spawn never completed |
| `Errors::connection_player_timeout` | 1 | the failure is a wait that expired |

So the 46,407-byte spawn record was decoded without a single complaint and the
state machine still expired. That is the "accept and wait" branch, and it retires
the line of investigation that looks for a wire field the capture omits: a record
the client parses cleanly is not missing a field it knows how to reject.

Two details from the same log that constrain what comes next.

**The baseline is skipped once and then retried.** At `10:00:13.831`, 20 ms after
`Calling clientContext->Initialize`, the client logs
`HandleUnexpectedMessage skipping ReceiveStateBundle for bundle message due to
clientContext == nullptr`, and at `10:00:14.306` it logs
`ProcessPendingReliableMsgQueue processing 2 messages from m_pendingUnexpectedMsgs`.
The bundle is not dropped; it is deferred past a window where the client has no
context to apply it to. The spawn sends that follow (`seq` 42, 43, 46, 48, 51, 52,
53 of type `0x8`, each 46,407 bytes in 43 chunks) all arrive after that window, so
the timing race alone does not explain the timeout. It is also why "the spawn
arrives 15-18 ms too early" was recorded as the cause earlier and is not
sufficient on its own.

**The stream that follows carries no position.** The world loops record 1 at
`player_period_s: 0.25` while the client waits. That is the 9-fragment, 7,153-byte
record, which was measured to contain no position pair at all (see "The fragment
payload is not a fixed layout"), so everything the client receives while it waits
is a delta against a baseline it is holding, not new position information.

**Decision 2026-10-26: the version mismatch stays a candidate on purpose.** It is
recorded and not fixed, because fixing it would be making the replay work, and the
replay working is not the goal. The goal is a complete, named inventory so the Rust
server can be written against named fields. A one-line change to `v3.py:23` would
move the experiment and say nothing about the protocol, so it waits until someone is
actually working on the ladder. What the inventory owes the Rust port is the fact
that the field exists, that it is called `Server version`, that the client records
both versions, and that nothing in this build was found comparing them -- all four
are now written down.

**A concrete defect found in the same run, unrelated to the decode.** At
`10:00:13.190` the client logs
`Server version: [RETAIL].Javelin.1.400.6031.6004151` -- the lab declares a 1.400
server to a 1.460 client. The value comes from
`services/world/src/azoth_world/javelin/v3.py:23` (`DEFAULT_SERVER_VERSION`), no
test pins it, and the registration-response row above had already recorded that a
1.460 client should be told `#[RETAIL].Javelin.1.460.6033.6024067`. Decompiling the
handler `FUN_1464768a0` on `30fe6461` shows why the mismatch is unproven rather
than proven-harmless: it writes the server's string through virtual slot `+0x2d0`
of the game-connection object (the label passed with it is `Server version`,
recovered from `.rdata` `0x1484ffe38`), then fetches the client's own version
through slot `+0x50` of the client object and writes it through slot `+0x110`. It
never compares them itself. Whether a comparison exists behind `+0x2d0` or
`+0x110` is **unmeasured**, so "the version mismatch causes the timeout" is a
candidate, not a finding.

### The delta format, measured

Recovered 2026-10-26 by decompiling the fragment reader and, independently, the
fragment **writer** on build `30fe6461`. Every claim below was re-checked by the
parent against the binary: the vtable slots, the 54-bit mask constant, the group
geometry, the decompressor, and the five field names all reproduce.

**A fragment has no length field because it never needs one.** The fragment reader
`0x146af38c0` reads the key varint, reads the type-index varint, resolves the type
object, and then hands the live stream to that object's **virtual slot `+0x90`**,
letting the type consume whatever it consumes. The consumed count is computed
*afterwards*, as `position_after - position_before`, and passed only to
`FUN_146a64be0` / `FUN_146a64170`, which are log helpers. So the boundaries are not
derivable from the bytes because the format does not put them there; the schema
implies the length. This is why the 2026-10-18 live measurement of the 48 offsets is
not a workaround for weak analysis but the only possible source.

**The payload opens with a presence mask.** For `ALCReplicatedState` (type id
`01B0664B-3AB6-44A6-87E3-8C69D40E0365`, type index 11, vtable `0x148100b10`), the
payload reader is vtable `+0x90` = `0x142a44650` and the shape is:

```
u8            top_mask              raw byte, not a varint; 8 usable bits, ALC uses 2
for each set bit g in top_mask:
    varint64  field_mask            54 usable bits (0x3fffffffffffff)
    for each set bit f of field_mask, ascending:
        field f's own codec          that field's vtable+0x30
```

Three independent numbers agree on 54: each group is `0x3b0` bytes = `54 x 0x10`
descriptor slots plus a `0x50` header, the mask is ANDed with `0x3fffffffffffff`
(`2^54 - 1`), and the loop bound computes `0x360 >> 4 = 54`.

**The writer confirms it in reverse, which is the check that matters.** Vtable
`+0x88` = `0x142a3f120` collects the presence bits, writes the body, then seeks back
to the payload start (`+0x48`), writes the single mask byte (`+0x40`), and seeks to
the end (`+0x38`). The mask is a back-patch because the bits are not known until
every field's presence predicate has run. A group whose mask is empty has its top
bit cleared. Reader and writer agreeing on the same constant from opposite
directions is what makes this measured rather than inferred.

**So field presence IS the delta.** `bit set <=> field on the wire`. A field that is
not set is not stale, it is absent, and the decoder never touches it. This is the
mechanism behind the missing position pair, now with a cause instead of an inference.

**The reference state is the absolute portion, inside the same field.** ALC carries
the quantity twice -- `worldPosRel` (bit 10) and `worldPosAbs` (bit 26), `idRel` (0)
and `idAbs` (24), `timeOffsetRel` (1) and `timeOffsetAbs` (25) -- as distinct members
with distinct presence bits. The value transform is vtable `+0x78` = `0x142a3dd60`,
which is a two-line trampoline into `0x142a28350`:

```c
value = *(float*)(member + 0x10) + dequantize(byte at member + 0x60, scale at +0x88)
// and +0x14/+0x61, +0x18/+0x62 for the other two axes
```

and the same function's failure branch carries the client's own statement of the
contract, from `.rdata` `0x1480ffab0`:

```
"Absolute portion in delta compression wasn't set! We can't calculate the value."
```

with the reflection key `DeltaCompression` at `0x1480ffb00`. That is why a delta with
no absolute base is fatal rather than stale: the client refuses to compute and says
so in a string.

**The field table, in bit order** (group 0, 53 of 54 slots used; group 1, 9 of 54).
The names below are read from the class's own `.rdata`, which clusters them at
`0x148100c94..0x148100fxx`:

| bit | field | bit | field |
| --- | --- | --- | --- |
| 0 | `idRel` | 26 | **`worldPosAbs`** |
| 1 | `timeOffsetRel` | 27 | `scopeTimeBlob0Data0` |
| 2 | `slayerSeqTimeRel` | 28 | `scopeTimeBlobEx` |
| 3 | `slayerSeqTimeAbs` | 29 | `scopeTimeBlob1Data0` |
| 4/6/8 | `slayerSeqTimeRel` | 30 | `teleportAndMigrationId` |
| 5/7/9 | `slayerSeqTimeAbs` | 31 | `scopeData` |
| **10** | **`worldPosRel`** | 32 | `scopeInfoBlob` |
| 11 | `rotation` | 33 | `globalFragTags` |
| 12/15/18/21 | `slayerStateId` | 34 | `aiAngleToDesiredFacing` |
| 13/16/19/22 | `slayerStateIdStarted` | 35 | `wpnaccrystance` |
| 14/17/20/23 | `slayerSequenceId` | 36 | `wpnaccrymvmnt` |
| 24 | `idAbs` | 37 | `scopeTimeBlob0Data1` |
| 25 | `timeOffsetAbs` | 38..42 | `scopeTimeBlob1Data1`, `timeAnchor`, `dataBits`, `moreDataBits`, `combinedExtraNetworkData` |
| 43..48 | `segmentedStamina`, `gritBrokenCounter`, `shapeCastFilter`, `slayerScriptLayers`, `slayerScriptFlags`, `scopeTimeBlob0Data2` | 49..52 | `scopeTimeBlob0Data3`, `scopeTimeBlob1Data2/3`, `quantization` |

Group 1: `distGround`, `waterDepth`, `scopelessInfoBlob`, `scopelessTimeBlob`,
`hitCharacterCounter`, `hitStructureCounter`, `hitWorldCounter`, `forbiddenBounds`,
`currentGridAccessibility`.

**The type index is a real registry, not a code offset.** `0x1461ae2a0` turns the
varint index into a 16-byte type id through a flat table at `registry + 0x40` with
stride `0x10`, bounds-checked against `registry + 0x48`; **index 0 is the escape
that carries the 16 id bytes inline**. `0x1461ae3f0` then calls `0x146166220`, a hash
map keyed by that id, whose node holds the key halves at `+0x10`/`+0x18` and the type
object at `+0x20`. A missing key returns 0 and the fragment fails.

**Independent corroboration across types, from the 300-fragment live capture.** Every
fragment in `fragment-grammar.jsonl` records the varints the client's own reader read
inside it. Measuring the first payload varint from the end of the type-index varint:
offsets are 2, 3, 4, 10, 19, 23, 27, 31 -- **0 and 1 never occur**, and 2 is the
floor, which is exactly one mask byte plus one field-mask varint. That holds across
many different types, not just ALC, so mask-first framing is the general shape and
not an ALC peculiarity. It is still not decompiled for the other 47 types, and is
recorded as strongly indicated rather than measured for them.

**The absolute quad is now measured, and it was the last field blocking the port.**
The decompressor was read live on a client already in the world (probe
`reverse/probes/client/frida-worldpos-decompress.py`, hooks `FUN_142a28350`, which ALC
vtable `+0x78` calls with `param_1 = ALC + 0x8c0`). The `worldPosAbs` member as the
client actually holds it:

| Member offset | Holds | Value at the measured instant |
| --- | --- | --- |
| `+0x10` | x, host `f32` | `9343.6416015625` |
| `+0x14` | y, host `f32` | `2786.732666015625` |
| `+0x18` | z, host `f32` (client-derived, not on the wire) | `87.5379638671875` |
| `+0x60/+0x61/+0x62` | three quantized delta bytes, one per axis | `0x7F`, `0x7F`, `0x7F` |
| `+0x88` | quantization scale | `0x40000000` = `2.0f` |

**The wire is `f32` big-endian and the client byte-swaps on read.** Proved by
reversing the bytes rather than by inspecting code: the wire at spawn payload `+20` is
`46 11 fe 91`, the memory u32 at `member+0x10` is `0x4611FE91`, and
`struct.pack("<I", 0x4611FE91)` = `91 fe 11 46`, which is that wire run **backwards**.
Same for y (`45 2e 2b b9` → `0xB92B2E45` → `b9 2b 2e 45`). Both interpretations give
the exact floats the atlas already had. So a Rust encoder writes x and y as `f32`
big-endian -- which is precisely what the `AZOTH_STATE_POSITION` lever has been doing
at the byte level all along.

**z is not on the wire and the client fills it.** The struct holds `87.538`, and the
2026-10-14 measurement independently recorded the accessor reporting
`87.5379638671875` while x/y sat exactly on the server's values. The wire carries a 2D
position; the height comes from the client.

**The delta formula, closed to the last bit.** `FUN_142a28350` adds a dequantized byte
to the absolute value, and the dequantizer at `0x1417171d0` is a leaf with no `.pdata`
entry, so it was read as instructions:

```
movzx eax, cl            ; the quantized byte
movaps xmm0, xmm1        ; xmm1 = the scale
mulss xmm0, [C]          ; C = f32 at .rdata 0x14804e270 = 0x3C008081
movd  xmm2, eax
cvtdq2ps xmm2, xmm2
mulss xmm0, xmm2
subss xmm0, xmm1
ret
```

which is `delta = scale * (C * byte - 1)` with `C = 0.007843137718737125`. That constant
is **exactly `f32(2/255)`**, bit for bit, so:

```
delta     = scale * (2 * byte - 255) / 255      byte in [0,255], zero at byte = 127.5
value     = absolute + delta                     computed in f32
```

`byte = 127.5` would be zero and is not representable, so the smallest step is
`+-scale/255`; `0x7F` sits just below zero and `0x80` just above. Verified numerically
rather than by eye: at the measured scale 2.0, byte `0x7F` predicts `-0.007843137`,
and an `f32` near 9343.64 has ULP `2^-10 = 0.0009765625`, so the prediction rounds to
`-8 ULP = -0.0078125` -- which is exactly the measured difference between the absolute
`9343.6416015625` and the produced `9343.6337890625`. Predicting the rounding, not just
the magnitude, is what makes this a closed measurement.

**Hypothesis, not measured:** the scale at `+0x88` most likely comes from the wire's
`quantization` field (group 0, bit 52), which is the only field in the schema whose name
matches that role. The value 2.0 was read from the member, not traced back to a wire
byte, so the link is plausible and unproven.

**What remains unknown, and it is much smaller now.** Which bit the update record
actually sets is still a **hypothesis** -- the schema offers `worldPosRel` and the names
fit, but no raw update payload exists locally to confirm it. The per-field codecs
(`+0x18` present?, `+0x28` write, `+0x30` read) are per-field-type and not enumerated.
Neither blocks a position encoder: the byte layout and the delta arithmetic are both
measured, and an encoder that writes `worldPosAbs` with three `0x7F` delta bytes needs
none of the codec detail.

### What a Rust encoder needs, now that the format is known

A server that **echoes captured bytes** needs none of this and is not blocked by it.
A server that **authors** state needs the following, in order:

- `record := varint record_id | u8 fragment_count | fragment*`
- `fragment := varint key | varint type_index | payload`, with no length anywhere
- resolve `type_index` (0 means the next 16 bytes are the id) and let the type's
  schema define the payload
- emit the top mask **last or back-patched**, because presence is not known until
  every predicate has run -- this is what the client's own writer does
- `worldPosAbs` must be present at least once per entity before any relative form,
  or the client refuses to compute a position and logs that it cannot
- never infer a payload length: emit the fields, count the bytes, trust the count

And the position, now that the quad is measured:

```
worldPosAbs (group 0, bit 26):
    x        f32 BIG-ENDIAN          # measured: memory u32 is these bytes reversed
    y        f32 BIG-ENDIAN
    z        NOT SENT                # the client derives the height from the ground
    deltas   3 bytes, one per axis   # 0x7F/0x7F/0x7F at the captured spawn
    scale    f32                     # 2.0 in the captured spawn

delta = scale * (2*byte - 255) / 255     # zero is byte 127.5, not representable,
value = absolute + delta                 # so the finest step is +-scale/255, in f32
```

The three `0x7F` bytes are what the capture carried, and they mean "just below zero"
rather than "no delta". An encoder that wants an exact position should expect a
residual of up to `scale/255` per axis -- at scale 2.0 that is 0.0078 units, which is
under a centimetre of world space and far below anything a client can see.

### Two negatives about the rung-17 log path, and one reasoning trap

Measured 2026-10-26, while trying to find the handler for the bundle on 1.460. Both
negatives below are real and each was re-checked by the parent against the binary.

**The rung-17 log strings have no reference anywhere in the image.** These three
strings, with their VAs:

| String | VA | rip-relative `lea` xrefs |
| --- | --- | --- |
| `skipping ReceiveStateBundle` | `0x148500708` | **0** |
| `clientContext == nullptr` | `0x14850073e` | **0** |
| `player spawn succeeds` | `0x1484ffeff` | **0** |

Zero is surprising for a string that demonstrably appears in the client's own log, and
it means the logging call site cannot be found by scanning for the string's address.
No imm64 reference and no pointer-table entry exists either. Whatever reads them, it
does not load their address the way a normal `lea` does.

**The two verified handlers did not fire on the processor's dispatch path.** A probe
hooked twelve slots of the processor vtable `0x148590ab8` and the two handlers
verified on this build, `0x146455ec0` (`0x65c`) and `0x146447ac0` (`0x663`). Result:
**1015 calls** landed on other slots of the same vtable -- `0x14029e840` took 1001 and
`0x1402a0100` took 14 -- while both verified handlers took **0**.

**The trap, recorded because it was a real error and not a subtlety.** That second
negative was first read as "the atlas's dispatch claim is wrong, the slot-`+0x20`
address is not the dispatch". It is not wrong: `vtable 0x148590ab8 + 0x20` **is**
`0x14029f9f0`, re-checked against the binary in this session, and that same pointer
fills 24 slots of the table. What the zero actually means is that **the run never
reached the code that dispatches a bundled message at all**: in that run's `Game.log`,
`WaitingForSpawnPoint` and `WaitingForPlayerSpawn` occur **zero** times and the log
ends during CMS file loading, i.e. the client never entered the world. A probe attached
to a client that stayed at the loading screen measures a live client doing nothing on
the path of interest, and 1015 calls to other slots proves the hooks were live without
proving anything about dispatch.

The rule this yields, which is worth more than either negative: **before reading any
live negative about a protocol path, confirm from the client's own log that the run
reached that path.** Hooks firing is evidence the probe works, never evidence that the
client entered the state under test. The parent caught this only by checking the log's
size (50 KB against 206 KB for the reference run) and grepping for the ladder states.

## Field names are in the binary, but names are not encodings

Measured 2026-10-26, chasing the question "we have the replay, can we get the layouts for all
185 types instead of 6?" The answer is partly yes, and the part that is no is the part that
matters.

**Yes: a replicated-state class's field names are in `.rdata`, and they are recoverable.**
`ALCReplicatedState`'s 62 fields appear as a contiguous block of NUL-terminated identifiers at
`0x148100c94..0x148101040` -- `idRel`, `timeOffsetRel`, `worldPosRel`, `rotation`, `idAbs`,
`timeOffsetAbs`, `worldPosAbs`, `quantization`, and 40 more. This is not a guess from naming
style: those strings are independently corroborated by the measurements that named the position
field and the flags, and the block is terminated by the next class's data.

The mechanism, verified end to end on that one class:

```
type vtable 0x148100b10  +0xb8  ->  allocator 0x142a3bff0
allocator                        lea's the class-name string 0x1480fffa0 ("ALCReplicatedState")
allocator                        calls 0x142a36d50 at site 0x142a3c0fb
0x142a36d50                      lea's each field-name string, one per member
```

Extracted from that constructor: 49 distinct identifiers, including every field name that was
measured independently. So the field table of a class is readable from its constructor, and the
constructor is reachable from the allocator, which is reachable from the vtable slot `+0xb8`.

**No: it does not generalise by running the same walk for every class.** The image holds **136**
distinct `*ReplicatedState` class-name strings. Applying that exact chain to all of them links
**one** -- `ALCReplicatedState`. Field-table construction is therefore not uniform across these
classes: most either build their members somewhere else, share a generic path, or do not carry a
named field block at all.

Two extraction attempts are recorded because both failed for instructive reasons, and the second
is a trap worth remembering:

1. A first pass searched for `<ClassName>Allocator` strings. Only `ALCReplicatedStateAllocator`
   exists, so this finds exactly one class and looks like success.
2. A second pass used a regex requiring four or more characters before `ReplicatedState`, which
   **silently excluded `ALCReplicatedState` itself** -- `ALC` is three characters. The scan then
   reported zero matches while the hand-verified chain worked, which reads like a broken method
   rather than a broken regex. `{4,60}` should have been `{0,60}`.

`research/derived/field-tables.json` carries the raw material: **1,154** functions that reference
at least 8 distinct identifier strings, with their identifier sets, **26,300** distinct strings
in total. That is a genuine asset -- a field name can now be grepped to the function that builds
its table -- but it is a candidate pool, not an answer.

**And the distinction that actually reframes the question.** A field NAME is not a field
ENCODING. Even for `ALCReplicatedState`, where all 62 names are known, the presence mask is
measured and the `worldPosAbs` delta formula is closed, the wire encoding of the other **61**
fields is unknown: each is read and written through its own per-field-type codec
(`+0x18` present?, `+0x28` write, `+0x30` read). So "6 of 185" is not primarily a naming gap. It
is a **per-field codec** gap, and its size is roughly 185 types times dozens of fields each.

That is why extracting every name would not move the number much. It would make each codec
*findable* -- a named field tells you which codec to hook -- but the codecs still have to be
measured one at a time, and a name alone composes no bytes.

**The differential measurer exists, and the replay cannot feed it.** Built 2026-10-26:
`python ef.py re field-differential --type 0x635 --corpus <log>`. It decodes both container
shapes (the `00 01` typed marker on channel 0, `alc.split_container` on channel 1), groups
bodies by type, and reports per-offset variability collapsed into constant/varying runs.
It deliberately does not pad short bodies, because a short body means the tail fields were
absent rather than zero and padding would invent a phantom field.

The finding that matters is about the corpus, not the tool. **Pointed at the captured
replay it is useless by construction**: the state records are byte-identical on every
repeat -- 24 copies of the spawn record, 5 of the player record -- so every offset reads as
constant and the tool correctly reports that there is nothing to differentiate. The
variation in a live session lives entirely in the **client's input stream**: type `0x635`
gave 220,252 distinct bodies out of 220,367 in one session.

Measured on that stream (`--min-samples 200`, whole `world.log`): 936 bodies of `0x635`,
926 distinct, every one exactly **65 bytes**, and only **9 of 65 offsets vary** -- at
`0x11`, `0x15`, `0x24..0x26`, `0x2a..0x2c`, `0x32`. That is a real variability map and it
is a starting point, not an answer: the tool finds where variability *starts and stops*,
and naming those runs needs a sample that changes one field while everything else holds.

**The differential method works, and the first thing it found was a defect in the reader.**
A live in-world movement session (W, A, D held; the player visibly moved) gave **3,830**
bodies of `0x635` across **57** distinct lengths. The first run of the tool saw **60** of
them and reported a corpus with no usable structure.

The cause was a one-line assumption. `CarrierEnvelope` has only `type_byte`, `proto` and
`sequence` -- there is **no** `compressed` attribute -- so `getattr(envelope, "compressed",
False)` was always False and LZ4-compressed datagrams went into `parse_datagram` untouched.
Compression is decided by the Carrier type byte `0x81`, and nothing else. Measured on this
session: **3,756** of the `0x81` datagrams needed decompression and did not get it.

What makes that failure worth recording is its shape. It did not crash and it did not
return nothing: it produced 3,802 records on channel 3 and 60 on channel 1 out of 3,810
datagrams, which reads like a corpus where the input stream is simply rare. **Garbage
compressed bytes parse into plausible-looking records**, so the tool was confidently wrong
rather than visibly broken. Three tests now pin the type-byte rule and the missing
attribute.

**The first real field map, on the 281-byte body** (2,106 samples, all distinct):
**257 offsets constant, 24 varying**, and the varying ones are not scattered:

| Region | Bytes | Note |
| --- | --- | --- |
| `0x11` | 1 | varies |
| `0x15` | 1 | varies |
| `0x19..0x1f` | 7 | varies |
| `0x25`, `0x27` | 1 each | vary, separated by one constant byte |
| `0x2b..0x2d` | 3 | varies |
| `0x32..0x33` | 2 | varies |
| `0x78..0x79`, `0xa1..0xa2`, `0xca..0xcb`, `0xf3..0xf4` | 2 each | **the structural finding** |
| everything else | 257 | constant |

Those last four pairs sit at **exactly 41 bytes apart** (`0x78`, `0xa1`, `0xca`, `0xf3` ->
41, 41, 41), and each is at offset **+27 within its own entry** (`0x78-0x34 = 68`, `68 mod
41 = 27`; same for the other three). From `0x34` five 41-byte entries fit before the tail.
So the body carries a **repeating array of 41-byte entries with a 2-byte varying field at
`+27`** -- a real structure recovered without decompiling anything.

The position is where `alc.py` says it is, and now with a sample size to prove it: the
marker `3d 4c cc cd` occurs at `0x59` in **3,676 of 3,830** bodies, with x/y at
`0x65..0x6c` as big-endian floats (one sample read `9342.0195, 2790.3813`). Across the
281-byte group that region is **constant**, which is correct rather than surprising: those
2,106 samples were taken while the player stood still.

**The segmented capture, and what one thing at a time buys.** A driver
(`scripts/session/capture-segments.py`) holds one action per labelled window and timestamps
it; `field-differential --segments` joins the log's own `ts` to those windows. Two clean
pairs came out of an 8-segment walk plan (idle / forward / idle / strafe left / strafe
right / idle / jump / idle), each compared at a length both segments share:

| Pair | Body | Offsets steady in both but different | Offsets constant idle, variable moving |
| --- | --- | --- | --- |
| `idle-mid` vs `strafe-right` | 323 B (65 vs 49 bodies) | **0** | **43** |
| `idle-end` vs `jump` | 283 B (120 vs 53 bodies) | **0** | **0** |

The zero in the first column is the useful part: no offset holds a *different but steady*
value across those two segments, which is what a flag that flips with an action would look
like. The 43 in the second column is the movement-correlated set -- offsets that are pinned
while the player stands and move only while strafing: `0x32, 0x3b, 0x41, 0x51, 0x55, 0x69,
0x6a, 0x6c, 0x6d, 0x70, 0x7a, 0x81, 0x91, 0x95, 0x9d...0xd0`. That set includes `0x6a`,
`0x6c` and `0x6d`, adjacent to the position pair at `0x65..0x6c` -- consistent with the
body carrying a heading or a velocity next to the position.

**A measurement artifact that has to be understood before reading any of this.** The body
length is not fixed per TYPE: each segment has a *dominant* length and they differ -- 321 in
`idle-before`, 371 walking forward, 281 after walking, 381 strafing left, 323 in both
`idle-mid` and `strafe-right`, 283 in both `jump` and `idle-end`. So the length is a
function of how many entries are active, not of the action alone, and two segments can only
be compared at a length they share. That is why the tool refuses to mix lengths and why the
table above has only two rows: four of the eight segments had no partner at their dominant
length.

The `283 B` pair showing nothing at all is recorded as a **negative, not a success**:
`jump` and `idle-end` share a length but show no difference, so either the 283-byte form
carries no movement state, or the jump did not register as a distinct action. Both are
plausible and this corpus cannot separate them.

Two honest limits. This is a map of *where bytes change*, not a schema: the 257 constant
offsets could be tags, reserved bytes or values that happened not to change in this session,
and naming them needs a session that varies one thing at a time. And the 41-byte stride is
strong evidence, not proof, until a second body size shows the same stride independently.

**The first real capture attempt produced a defect and no table.** A live in-world session
was driven end to end (movement held on W, A and D; the player visibly moved -- the HUD
showed `2991 uid` and an overweight notice), and 6.3 MB of new log came out of it. Three
things were learned and none of them is a field table.

1. **The container marker moves by two bytes, and that silently hid the whole stream.**
   `alc.split_container` requires the `00 01` marker at offset 24. On a channel-1 record
   that opens with an `ff ff` prefix the marker is at **26**, so the repo's own decoder
   rejected 7 of 60 records and the tool recorded them as "not this type". The catch is
   what makes it dangerous: the error is caught, counted, and reported as a corpus that
   contains almost no input stream. `field-differential.py` now tries both offsets, and
   three tests pin it.

2. **The log does not record every message.** 3,810 lines in that window carry
   `"channel": 1`, but re-parsing their datagrams yields only **60** channel-1 messages.
   The log's own `records` list is authoritative -- the server wrote it from the datagram
   it parsed -- and slicing a datagram with it reproduces the payload byte-exactly
   (checked: `equal=True` against `parse_datagram` on a 114-byte datagram), but the
   re-parse disagrees on 3,750 lines. **So the corpus must be sliced from the log's
   metadata, not re-decoded**, and until that is settled no count from this window can be
   trusted.

3. **The grown body exists but is rare in this window.** Bodies of 65 bytes dominate
   (53 of 57 recovered); the grown forms appear once each at 91, 110, 119, 137, 152, 242
   and 372 bytes. One sample per length is not a differential -- it is a single datum.
   The reason is mundane: the client was in the world for about three minutes and moving
   for seconds of that, and the body only carries a position past a size threshold the
   roadmap records as ~280 bytes.

**What this changes.** The measurer is not the bottleneck; **the capture is**. Getting a
usable field table needs a session that produces *many* bodies of *one* grown size, which
means either a long movement session or an instrument that records the bodies directly
rather than relying on the world's log. That instrument is the next thing to build, and it
is a small probe, not a research question.

One correct negative fell out for free: across all 57 recovered bodies, the position
marker `3d 4c cc cd` appears **zero** times. Whatever the grown `0x635` bodies carry, it is
not the position in the form `alc.py` looks for -- which is consistent with the atlas's own
note that the marker locator was validated on the *small* form.

Two limits worth stating before anyone builds on this. The 65-byte bodies are the **small**
form; the roadmap records the in-world body growing to 93 and past 154 bytes, so the rich
form was not in this corpus and its extraction path is still unexercised. And constant
runs are ambiguous by nature -- a constant field and a constant value inside a varying
field look identical, which is why the tool reports runs rather than claiming fields.

**What this implies for the plan, stated plainly.** Naming the types was the cheap half. What a
composing server needs is per-field encode/decode, and the only routes to that are (a) decompile
each field codec, or (b) measure it empirically -- and (b) is now possible in a way it was not
before, because the presence mask tells you which fields a given body carries, so two bodies of
the same type that differ in one field differ in exactly one field's bytes. That differential
method is the next thing worth building; it is a tool, not a session.

## The three types the replay used to have no name for

`scan-wire-names.py` names a wire type by pairing it with a printable run in
`.rdata`, and that heuristic is now **disproven**. It is not merely imprecise: it
gives the proven `LevelInfoChangedMsg` GUID (`typeIndex[1635]`) **no name at
all**, because that GUID has no adjacent string. So every name in
`research/derived/wire-type-names.json` is a candidate, not an owner.

The reliable method is the client's own registration hook, and it is mechanical.
Each handled message has a lambda RTTI descriptor whose mangled name spells both
the message and its trait:

```
.?AV<lambda_1>@?1???$InstallRegistrationHook@V<Message>@<Trait>@@@Hub@Amazon@@YA_NXZ@
```

From that descriptor the chain is fixed: `lea rax,[td]; ret` thunk →
`.rdata` record where `rec[5]` is the thunk and `rec[4]` is the lambda body →
the body calls a small per-message function → that function does
`lea r11,[<guid string>]` → the dashed GUID → `typeIndex` → wire type. One parser
copy per registration, each with its own hard-coded `lea`, which is why the GUID
is never a 16-byte constant and why searching for the GUID as bytes finds nothing.

Validated on the control: `LevelInfoChangedMsg` → `0x663`. Reproduced
independently on `ObjectivesComponentServerFacet_UpdateTrackedObjectives` →
`0x5b2` (TD `0x14a1d8d50`, thunk `0x1439ee500`, body `0x1439ee450` → `0x143a3da80`,
`lea` at `0x143a3db31` → `0x148255808` = `298436a9-…`).

### One GUID, one row: the ambiguity was the tool

The first full sweep named 3,390 of the 7,052 type-table entries but reported **796
of them with two or more names for one GUID** -- 23% of everything named. That
looked like the client reusing a GUID, or the table genuinely being many-to-one. It
was a defect in the reader.

The registration table is a run of **48-byte rows**. Each row begins with the
address of the registration lambda that owns it, and carries that row's
type-descriptor thunk at `+0x08`. The tool used to read eight consecutive qwords
from the **table base** and treat each as a descriptor of the type being named, so
a row's answer included its neighbours'. Almost every ambiguous type resolved to
exactly the pair *slot 1* and *slot 7* -- `+0x08` and `+0x08+48` -- which is one
row and the next one. That uniformity is what gave the defect away: a real
many-to-one mapping would not land on two fixed offsets.

The rule that fixes it: the row owning a lambda is the row whose first qword **is**
that lambda, and its own descriptor is that row's second qword. Measured on build
`30fe6461`:

| Check | Result |
| --- | --- |
| The 796 ambiguous types, re-resolved | **796/796** return exactly one name |
| The 2,594 previously-unambiguous types | **2,576 agree, 18 return nothing, 0 contradict** |
| The 7 replay types with independently known names | **7/7 correct** |

The full sweep was then regenerated (`research/derived/message-names.json`, 31m55s)
and the result is stable rather than merely larger. Across the whole 7,052-entry
table: 3,390 named, 97 with no hook record, 3,565 with no GUID string -- the same
counts as before, so nothing was invented and nothing was lost. Every named row now
holds exactly **one** name where 796 held more. `resolution` splits them 3,372
`entry-match` and 18 `slot-scan`, and against the previous artifact **no
previously-unambiguous row changed its name at all** (2,594 compared: 0 changed, 0
lost, 0 gained). A tie-breaker that quietly rewrote settled answers would have been
worse than the ambiguity it fixed; this one did not touch them.

The third row is the one that makes this a measurement instead of a tidy-up, and
`0x663` is inside it: the tie-breaker returns `LevelInfoChangedMsg` alone, where the
old slot scan also offered `State` -- and `LevelInfoChangedMsg` is proven
independently by decompiling that message's handler, not by this tool.

The 18 misses matter and are why the rule is a **tie-breaker, not a replacement**.
When the row layout does not apply it returns nothing (for instance `0x96`
`UnregisterProxyMsg`, whose owning row's descriptor thunk is not the
`lea rax,[rip]; ret` shape the resolver expects), and the caller falls back to the
slot scan. So the rule can only ever *narrow* a set of candidates, never remove a
name that the slot scan had alone. Uniqueness on its own would have been easy to
fake by picking a wrong-but-consistent row; that is exactly what the fallback and
the ground-truth set exist to prevent.

One caveat that falls out of the fix and should not be read past. The type table
holds **trait** registrations as well as message ones, and the mangled name spells
which: `InstallRegistrationHook<VPersistenceRestoreListenerTrait@…>` takes a trait as
its template argument, while `InstallRegistrationHook<VLevelInfoChangedMsg@…>` takes a
message. The tie-breaker can therefore return a name ending in `Trait` for a wire
number -- `0x19` comes out `PersistenceRestoreListenerTrait`, where the slot scan had
offered `AckMovementMsg`. Both are real entries in the table; which one owns that GUID
is **not established**, and the ground-truth set of seven contains no such case, so the
7/7 result says nothing about it. Until a case like that is settled independently, a
row whose answer ends in `Trait` should be read as "this GUID belongs to a trait
registration, or to the message the slot scan offered" and not as a decision. The
regenerated table has **85** such rows, 21 of them among the 796 that were previously
ambiguous -- the other 64 were already single answers, so they are not a new risk.

What this changes for the Rust port: the type table can be read as a map from wire
number to one name, with the candidate list retained beside it as provenance
(`resolution: entry-match` versus `slot-scan`). What it does **not** change: these
are names for types, not field layouts. A named type still has an unmeasured body.

### `CoatlicueClientMessages`, fully resolved

| Member | Wire | Index |
| --- | --- | --- |
| `CalendarConnectedMsg` | **`0x40a`** | 1034 |
| `CoatlicueTimingConfigurationConnectedMsg` | **`0x1be`** | 446 |
| `DistributionManagerConnectedMsg` | `0x2b9` | 697 |
| `MessageReceiptMsg` | `0x40b` | 1035 |
| `State` | `0x2bd` | 701 |
| `TerrainGlobalManagerConnectedMsg` | `0x2ae` | 686 |
| `TractGlobalManagerConnectedMsg` | `0x288` | 648 |
| `WorldQueryConnectedMsg` | `0x44` | 68 |

Two independent routes agree. The registration walk above gives this table, and
the seven non-`State` GUIDs sit contiguously in `.rdata` at `0x84fc998..0x84fca88`
in exactly this member order, immediately after the `CoatlicueClientMessages::State`
descriptor. Spot-checked by hand: the `CalendarConnectedMsg` wrapper `0x1469a5fa0`
calls `0x146437730`, whose `lea r11,[0x1484fd998]` at `0x1464377e1` is the
`979e13fb-…` string; the `CoatlicueTimingConfigurationConnectedMsg` wrapper
`0x1469a6050` calls `0x146437b30`, whose `lea r11,[0x1484fd9c0]` at `0x146437be1`
is the next string, `1e718638-…`.

So the two unnamed types the replay carries at seq `0x04` and `0x05` are
`CalendarConnectedMsg` and `CoatlicueTimingConfigurationConnectedMsg`. Both are
76 bytes and both are server→client, which fits two "connected" notices arriving
right after the registration response.

### `0x5b2` keeps its original name

`0x5b2` is `ObjectivesComponentServerFacet_UpdateTrackedObjectives` (GUID
`298436a9-06d0-4bda-8dd9-0708b36e7374`). The 2026-10-14 note that stripped this
name was itself the adjacency defect: the string
`ObjectivesComponentServerFacet_UpdateTrackedObjectives` at `.rdata` `0x82547a8`
is followed by two GUIDs, `55a7d1e9-…` (wire `0xa4d`) at `0x82547e0` and
`298436a9-…` at `0x8254808`, and adjacency cannot say which one owns the string.
The registration hook can, and it says `0x5b2`.

## Blocks that several messages share

Some byte runs repeat across different message types. A shared run means two
messages are talking about the same object, so it is stronger evidence than a
single record's layout: the same value cannot be coincidence when it appears in
types with different headers.

Three blocks are measured, and each is an unnamed field until someone names it.

### The 8-byte session nonce

`9c fa 58 61 78 14 69 f2` appears in two different messages, at the same relative
position after a 4-byte flag group:

| Message | Flags | Nonce | What follows |
| --- | --- | --- | --- |
| `0x663` level info, at `0x50` | `01 01 00 00` | the nonce | `65 03 00 00 00 00 01 01 01 00` then the 8-byte context key |
| `0x18a6`, at `0x14` | `01 01 00 00` | the same nonce | `65 03 00 00 00 00 02 <counter>` |

So the tail of both messages is `[4 flag bytes][8-byte nonce][65 03 00 00 00 00]
[discriminator]`, and the discriminator decides what follows. `65 03 00 00` is
`869` as a little-endian `u32`, which reads like a version or protocol tag; that
is a candidate, not a name.

### `0x18a6` is `GridTrackingComponentClientFacet_UpdatePhasing`

Four instances, 40 bytes each, at seq `0x0b`, `0x38`, `0x53` and `0x68`. The body
is identical except the **last byte**, which increments: `01`, `02`, `03`, `04`.
That is a sequence number, so this is a keepalive rather than an event. Its
16-byte id is `f8 cb ed 57 c6 8b 18 f4 bf 85 31 4b bc 4a 95 1a`, which is **not**
the player's actor id; as a GUID with the first three fields little-endian it is
`57EDCBF8-8BC6-F418-BF85-314BBC4A951A`.

**The wire type is now named.** GUID `D33230C8-9B7C-4B25-AFAA-254F8875A606`
(`typeIndex[6310]`), and the registration hook resolves it to
`GridTrackingComponentClientFacet_UpdatePhasing@ClientMessages@Javelin`:

| Step | Evidence |
| --- | --- |
| GUID string | `.rdata` `0x14802c838` = `{D33230C8-9B7C-4B25-AFAA-254F8875A606}`, uppercase and braced |
| `lea` site | `0x1416d53f1` inside `0x1416d5340-0x1416d5538`, the per-message type-record function |
| lambda body | one caller of that function, `0x14153aa00` |
| record | `0x148029878`, `rec[1]` = `0x14153aab0` |
| thunk | `0x14153aab0` = `lea rax,[0x14a157630]; ret` |
| TypeDescriptor | `0x14a157630` = `.?AV<lambda_1>@?1???$InstallRegistrationHook@VGridTrackingComponentClientFacet_UpdatePhasing@ClientMessages@Javelin@@@Hub@Amazon@@YA_NXZ@` |

Three independent signals agree. The name string is also in the image at
`.rdata` `0x14802c7e0`, `0x59` bytes before its own GUID, so this is one of the
rare cases where the adjacency heuristic happens to be right too. And the name
is one of the five live facet names the official 1.460 session logged
(`builds.json`, `rmi_names`), measured on a different run of the same build.
The trait is `Javelin::ClientMessages` per `aoi-trait-registry.json`, which is
the client-facing set.

What the fields mean is **not** settled by the name. The body still carries the
shared nonce block above, and the counter is a sequence number whose start value
is unknown. The name says what the client does with the record (phasing update
for the grid-tracking component); it does not name the 16-byte id at `0x04`.

### `0x651` is `ReceivePlayerSpawnPointMsg`, a message with no body

One instance, 4 bytes: `00 01 91 19`. That is the typed header and nothing else,
so its body is zero length. A message that carries no data is a signal, and at seq
`0x07` it sits between the registration rungs and the rest of the handshake.

**The wire type is now named.** GUID `21207525-B448-4193-AACA-83D4F847929F`
(`typeIndex[1617]`), and the registration hook resolves it to
`ReceivePlayerSpawnPointMsg@ClientViewListenerTrait@Javelin`:

| Step | Evidence |
| --- | --- |
| GUID string | `.rdata` `0x14802b000` = `21207525-b448-4193-aaca-83d4f847929f`, plain and lowercase |
| `lea` site | `0x1416f3ff1` inside `0x1416f3f40-0x1416f4138`, the per-message type-record function |
| lambda body | one caller of that function, `0x1414e9550` |
| record | `0x14800fe90`, `rec[1]` = `0x1414e9600` |
| thunk | `0x1414e9600` = `lea rax,[0x14a15aa90]; ret` |
| TypeDescriptor | `0x14a15aa90` = `.?AV<lambda_1>@?1???$InstallRegistrationHook@VReceivePlayerSpawnPointMsg@ClientViewListenerTrait@Javelin@@@Hub@Amazon@@YA_NXZ@` |

This one has **two** signals only, and that is the honest count: the TypeDescriptor
(the compiler wrote the name) and the trait registry, which independently reads the
same mangled hook name out of `.rdata`. The adjacency heuristic gives it **no** name
at all — the GUID is a lone lowercase run with no printable neighbour — so the one
method known to be broken is silent here rather than agreeing, and this name rests
on the hook alone.

It also fits the ladder without being used as evidence for itself: the rung it sits
under is `WaitingForSpawnPoint` (16), and its trait is `ClientViewListenerTrait`, the
listener side rather than the player-manager side. A zero-length "spawn point is
ready" signal arriving after registration and before level info is exactly the shape
rung 16 needs.

**What this does not prove.** `0x651` is *not* the message that moves the client out
of rung 15. The world-entry ladder above records that the actor game connection
reaching state 2 does that, and this record arrives after registration, at the same
rung, as a notification. Sending it does not substitute for the transport work. And
the body is empty, so there is no field to name: the whole record is the name.

**In the Rust ladder since 2026-11-09.** `everfall-world`'s plan now carries it as
`Rung::SpawnPoint`, framed from the wire id alone (`typed_record(0x651, &[])`) because
a card with no fields has no body to encode. What that establishes is the ORDER, not
the effect: the record encodes to `00 01 91 19`, which is byte-for-byte what
`0x7_T0x651_R.bin` holds, and the oracle now places it between the self-identification
and the level info, exactly where the capture has it (seq `0x07`). It does not
establish that the client accepts it, and it does not move the client out of rung 15 -
that is still `[carrier+0xA0] = 2`. Note also that the earlier ladder skipped it: the
plan went `0x65c` -> `0x663`, so the Rust server sent a sequence the capture never
does.

### Method note: the reversed walk

Both names above were produced by walking the chain in `commit b7d106e` **backwards**,
from the GUID string to the name. That direction is worth recording because it is the
one that generalises: given any wire type, read its `typeIndex` GUID, find the GUID
string in `.rdata`, take its `lea` sites, resolve the containing function, take that
function's callers, and read the thunk in the caller's record. It is the same chain,
so a name found this way is exactly as strong as one found forwards.

The two controls were re-run first and both reproduce: `0x663` →
`LevelInfoChangedMsg` and `0x65c` → `PlayerManagerSelfIdentificationMsg`. A GUID whose
`lea` site is in a function with **no** hook record returns nothing rather than a
guess, which is what happens for `0x18a6`'s second `lea` site at `0x14175a75b`.

**It is now a tool, not a procedure.** `python ef.py re message-names <wire…>` runs the
walk for any type id, and `--check` refuses to work if the two controls stop
resolving. Two details cost real time and are worth not rediscovering:

* The GUID text must be searched in **both cases and both forms**. `0x663`'s is plain
  uppercase, `0x65c`'s is plain lowercase, `0x18a6`'s and `0x1a59`'s are braced
  uppercase. Missing the plain-lowercase form silently dropped the `0x65c` control.
* `PE.xrefs_to_va` walks `.text` in Python and measured **5.07 s per wire type**,
  which is 595 minutes for the whole table. One `lea` map built once with
  `bytes.find` brings it to 210 ms per type. Same answers, 24× faster.

### `0x1a59` is the ACK of the phasing update

The client sends `0x1a59` during world entry and the replay cannot answer it
(`inbound-request-coverage` → `no_replay_response: ["0x1a59"]`). It is
`GridTrackingComponentServerFacet_ClientAckPhasingUpdate` on trait
`Javelin::ClientMessages` (GUID `B42B3E49-B674-405C-A6AD-0CC5A8E368BA`,
`typeIndex[6745]`; record fn `0x1416d5540`, lambda `0x14152d160`, thunk
`0x14152d1f0`, TD `0x14a158610`).

So it pairs with `0x18a6` `GridTrackingComponentClientFacet_UpdatePhasing`: the
server pushes a phasing update, the client acknowledges it. That is a third
independent check on the `0x18a6` name — two messages of the same component, one
`ClientFacet` and one `ServerFacet`, named `UpdatePhasing` and `ClientAckPhasingUpdate`.

**But the missing reply is not what blocks rung 17**, and the lab's own comment says
so: `inbound-request-coverage` is "a report, not a verdict", and many
`*ServerFacet_*` messages are setters answered by replicated state rather than by a
typed reply. Treating `no_replay_response` as a defect is the same class of error as
reading a capture as permission to send.

### `0x65c` body: measured — a 135-byte prefix, a 56x56 grid, a 27-byte tail

Measured 2026-10-26 on build `30fe6461…` by two independent methods that agree
**cell for cell**: static byte analysis of the official replay, and a live Frida probe
that read the decoded struct straight out of `FUN_146455ec0` on the running 1.460
client (`reverse/probes/client/frida-selfident-struct.py`, output
`.azoth/captures/probes/selfident-struct.json`).

The accounting is exact, and it is the whole record:

```text
135 (prefix) + 12,544 (grid) + 27 (tail) = 12,706
```

| Record offset | Size | Field |
| --- | --- | --- |
| `0x00` | 4 | typed header, prefix varint `9c 19` = 1628 = `0x65c` |
| `0x04` | 1 | `05` |
| `0x05` | 16 | **redacted** — GUID #1 (this is what `AZOTH_REPLAY_SELFIDENT_GUID` fills) |
| `0x15` | 4 | `58 61 78 14` = big-endian `0x14786158`, a VA into the image's `.rdata` |
| `0x19` | 107 | measured data, unnamed; ends in a run of zeros from `0x5d` |
| `0x84` | 1 | `38` = **56**, the grid side |
| `0x85` | 2 | `80 31`, unexplained |
| `0x87` | 12,544 | **the grid: 56 x 56 big-endian `u32` cells** |
| `0x3187` | 10 | zero |
| `0x3191` | 1 | `05` |
| `0x3192` | 16 | **redacted** — GUID #2 |

**The grid is proven three ways, and the three agree.**

1. *Live, from the client.* The decoded struct's `std::vector<u32>` at struct `+0x08`
   has a byte span of **12,544**, and `struct+0x00` is **56**. Only element width 4
   makes the span an exact square of that `u32` (`56 x 56 x 4 = 12,544`).
2. *Static, from the record.* The row stride is **224 bytes = 56 x 4**, and every
   `0xFFFFFFFF` run in the record sits on that lattice: **56 runs at phase 135**
   (`= 0x87`), i.e. exactly one per row.
3. *Row shape.* **56 of 56 rows begin with an empty cell.** A 56-wide lattice whose
   every row starts empty is not a coincidence of a large buffer.

**Cell values.** There are only **eight distinct values** in all 3,136 cells:

| Big-endian value | Count | Meaning |
| --- | --- | --- |
| `0xFFFFFFFF` | 1,716 | empty / unset |
| `0` | 208 | unnamed state |
| `1` | 192 | unnamed state |
| `2` | 200 | unnamed state |
| `3` | 200 | unnamed state |
| `4` | 196 | unnamed state |
| `5` | 192 | unnamed state |
| `6` | 232 | unnamed state |

So a cell is a **small enum with 7 states plus an empty sentinel**, not an id, a
pointer, or a float. The distribution is close to uniform across the seven states,
which is a property of *this* record and must not be generalised — real terrain would
not be that even.

**The wire is big-endian and the struct is host little-endian.** This is measured, not
assumed: the probe read cells `0..19` as `0xFFFFFFFF` and cells `20..23` as `2`, while
the record holds `0xFFFFFFFF x 20` followed by `00 00 00 02`. Reading those record
bytes as big-endian reproduces the probe's numbers exactly; reading them as
little-endian would give `33,554,432`. Any future encoder must write these cells
big-endian.

**Two corrections this measurement forces.**

*The "off by exactly one byte" is withdrawn, and so is the model behind it.* The body
is not `[u32][count][vector][u8][u64][u32]` filling 12,702 bytes; it is a 131-byte
prefix, the grid, and a 27-byte tail. The old arithmetic, `(12702 - 17 - 5) / 4 =
3170.0`, looked exact only because 12,681 happens to be 1 more than a multiple of 4.
**That remainder was arithmetic noise from a wrong model, not a real orphan byte** —
which is why no amount of further arithmetic on this record could place it. It is now
placed by measurement: there is no orphan byte, and the vector has **3,136** elements,
not 3,170.

*There are two redacted 16-byte GUIDs, not one.* `levers.md` and the comment on
`REPLAY_SELFIDENT_GUID_TARGET` both speak of "a separate binary GUID field" in the
singular. The record redacts **32** bytes in two blocks: `0x05..0x14` (prefix) and
`0x3192..0x31a1` (tail, the last 16 bytes of the record). The lever targets
`(0x06, 0x065C, 0x05, 16)`, which is the prefix block and is correct, but **the tail
GUID is filled by nothing**. Both blocks are preceded by the same byte `05`, so the
message plausibly carries two identity slots of the same shape; which one the client
actually consumes is not measured.

**What is still unnamed.** The grid's *semantics*. Three independent signals pin its
shape, offset, endianness and value set, and none of them says what a cell of state 3
means. Naming it would be a guess, so it stays unnamed; the row below records the
constraint instead. What the message *does* consume is unchanged and still narrow: the
handler reads only struct `+0xa1`, `+0xa2` and `+0xa8`, and only the `u8` at `+0x28`
gates the debug-cvar spawn path.

### The 36-byte identity block and the `58 61 78 14` tag

`0x40a` and `0x1be` are both 76 bytes and differ only in their first 40; bytes
40..76 are **byte-identical**, and the same 36 bytes appear inside `0x65c` at
offset 57. The layout is the same in all three:

```
[4-byte tag 58 61 78 14][32 bytes][36-byte shared block]
```

`0x40a`: tag at 4, block at 40. `0x1be`: tag at 4, block at 40. `0x65c`: tag at
21, block at 57. The 36-byte block is
`cb d4 a1 8a 40 42 c7 ee a4 62 98 c7 49 9b a8 26 ef 53 39 aa 29 70 e2 83 fc f3
4b 6f 8f 07 86 d6 8b f3 ae 45`, and the tag is the same 4 bytes in all three. A
private server that echoes a captured record keeps these consistent for free; one
that composes messages has to know what they are, and nobody does yet.

### `0x15d body: 2 constant bytes and a big-endian nanosecond tick`

The 12-byte `0x15d` record is a 4-byte typed header (`00 01 9d 05`, prefix varint
`9d 05` = 349) and an **8-byte body**. The body splits into `00 03`, constant in
every ping the corpus and the local sessions carry, and a **6-byte big-endian
nanosecond counter**:

```
00 03 | 6e f6 | af 91 2d 74
const | high16 | low32        = 0x6ef6af912d74
```

The tick is a counter, not a clock we have to match: the client answers with a
36-byte `0x15d` that echoes the same 8 bytes at offset `0x18` and never compares
them to its own. Nine distinct captured bodies differ only in that counter, one
second apart per `0x3b9aca00` (1000000000). The closed codec vocabulary has no
48-bit integer, so the card names the measured 6 bytes as their high 16 and low
32 bits (`tick_high` / `tick_low`) rather than inventing a merged 8-byte word
that would hide the constant. Both fields are `known`; `00 03` is `layout-only`.

### The three pre-self-ident rungs, carded and ordered

The capture's first records after the registration answer are `0x15d` (seq
`0x02`), `0x40a` (seq `0x04`), `0x1be` (seq `0x05`) and only then the `0x65c`
self-identification record (seq `0x06`). This server sent none of the three, which
is why they are the prime suspect for the client stalling at
`WaitingForActorGameConnection` (state 15). All three bodies parse end to end from
the committed corpus and round-trip through their generated codecs, so each card
is `confidence: layout` with `measured` fields and `candidate` status:

| Rung | Card | Body | Evidence per field |
| --- | --- | --- | --- |
| `0x15d` | `flow.world-entry.rung.ping` | 8 B: `00 03` + 48-bit tick | 3 of 3 measured; tick `known`, prefix `layout-only` |
| `0x40a` | `flow.world-entry.rung.calendar-connected` | 72 B: tag + 32 B + 36 B | 3 of 3 measured; tag `known`, runs `layout-only` |
| `0x1be` | `flow.world-entry.rung.coatlicue-timing` | 72 B: tag + 32 B + 36 B | 3 of 3 measured; tag `known`, runs `layout-only` |

The names are not guesses: `CalendarConnectedMsg` and
`CoatlicueTimingConfigurationConnectedMsg` are resolved twice (the registration
walk and the contiguous `.rdata` GUID order that the wrappers `0x1469a5fa0` and
`0x1469a6050` `lea`), and `PingMsg` comes from the same type table. What stays
unnamed is what the records *do*: no handler for `0x40a`/`0x1be` has been read, so
their 32-byte run and the shared 36-byte run are carried as fixed runs and the
cards do not claim a meaning for them. The ladder sends the three in the capture's
order, at the reference's pace: the heartbeat first and then about once a second,
the two connected notices once each, 30 ms apart, as `from_captured` requires.

## Presence

**The wire type was wrong, and that is now fixed at the source.** `AddActorMessage`
is wire type **121**, not 449. In `.rdata` at `0x1485800e0` the string
`AddActorMessage` is followed by the uppercase GUID `96C829CE-…` (slot 121) and
only then, after four NULs, by the lowercase `bc291efa-…` (slot 449).

Four defects in `scan-wire-names.py` combined to misname wire types:

1. `ROOT` resolved to `reverse/` instead of the repo root, so the tool had been
   **unrunnable** since `private-client/` moved and the committed table was stale.
2. `_pick_name` skipped any GUID-shaped run and kept looking. A *brace* belongs to
   the same descriptor and must be skipped, but a *plain dashed GUID* is another
   descriptor's id, so the name further back is not this type's. Conflating them
   is how 449 stole `AddActorMessage` from 121.
3. A printable run clipped by the 0x100 window, or split by the 110-character cap,
   was accepted as a name. That is where the fragment `cc8a` came from for slot
   `0x5d1`.
4. The GUID pattern accepted only lowercase, so a type registered with an
   UPPERCASE dashed GUID was never indexed and its name belonged to nobody: a GUID
   up to `0xd0` bytes further along then picked it up. This is the root cause
   behind most of the corrections.

Case turned out to be the discriminator, and it is measured, not assumed. A
**lowercase** braced GUID *is* a registration (`<name>\0<cvar>\0{695842bb-…}` is
slot 5037, `PlayerArenaComponentServerFacet_RequestRemoteEnterDungeon`). An
**uppercase** braced GUID is AZ's rendering of a GUID inside another descriptor
(`PingMsg\0{85C7E01E-…}\0<plain guid>`), and indexing it makes it claim `PingMsg`
and leaves wire 349 unnamed — the tool refused to write when that happened, which
is how the rule was found. The all-zero GUID is padding and is always skipped.

The decisive signal for the true binding is not adjacency: `FUN_146ac20a0` builds
the name from immediates (`0x726f746341646441` = `AddActor`, then `Mess`, `ag`,
`e`) **and** parses `&UNK_1485800f0`, the uppercase GUID of slot 121. One function
wrote both halves.

After the fix the table names **2559** types instead of 2239, and the accounting
is clean: **zero** names that were already correct changed slot, 391 real names
gained, and of the 71 removed, **39 moved** to the right GUID (the name survived,
the GUID was wrong) while 32 were fragments that belong to nobody. `AddActorMessage`
moved 449 → 121. The registration family gained names in the same pass: slots 2
and 19 are `RegistrationRequestV2Msg` and `RegistrationRequestV3Msg`, and slot 3
is `RegistrationResponseMsg`, independently confirming the registration rung.
Slot 449 was later resolved as `ActorStatusNotificationMessage` (see `flow.world-entry.presence.fields`).

What the unmarshal facet `FUN_146a6b3e0` does prove is the head of the layout: it
starts with `FUN_1408787b0(param_2, param_3, 0x10, &ok)`, and that helper is a
bounds-checked n-byte read, so the first 16 bytes are a fixed 16-byte field. It is
**not** proven to be an ActorGuid: the facet never interprets those bytes, and no
16-byte comparison exists in an actor context anywhere in the corpus.

The deleted server fanned out an add-actor message after the ladder, with a
candidate actor id and zeros in the fields nobody had decoded. That is not
"players see each other." Do not rebuild it until the head id is proven against a
live client and the other fields have names.

## What "official" means here

An official-feeling server decides, then tells the client what happened.

- The client asks to move. The server accepts a new transform or rejects it.
- The client asks to join a world. The server chooses the character, the
  territory, and the spawn because it knows those things.
- Another player enters your interest set. The server says so because the
  simulation moved them there.

A transformer is allowed when a field is still unknown. It lives apart from
the simulation, it names the capture and the client build, and the number of
unnamed fields in it is not allowed to grow. Replacing that transformer with
real values is the work. Changing the client later, so we can speak a clearer
protocol, is a second project and does not replace this one. The stock client
stays the test that preservation works.

## The interaction contract: what the client asks for, per surface

Measured 2026-10-26 on build `30fe6461…` (1.460.6033.6024067), live, in world, with
the player possessed. Evidence: `.azoth/tmp/segments-interact.json` and
`.azoth/tmp/segments-panels.json` (the labelled plans),
`research/derived/interact-segments.json` and `research/derived/panels-segments.json`
(per-window type counts), `research/derived/interact-field-map.json` (the byte map), and
`research/derived/input-contract.json` (the client's own bindings and message families).

This section exists because "what does the client expect" was being asked with two wrong
instruments. `field-differential --segments` asks *which byte offset changed*, and on a
live session motion dominates every answer. A hand-curated list of surfaces asks *what I
think the game contains*, and the first version of that list missed the map, the journal,
the social panel, guilds, season rewards, tokens, emotes, the warboard, raids, equipment
sets, fishing and housing. The client already knows its own surfaces; both instruments
below derive from the binary instead of guessing.

### The instrument

| Command | What it answers |
| --- | --- |
| `python ef.py re input-contract --surfaces` | every UI surface the client's own action names imply, with its keys and its message families |
| `python ef.py re input-contract --check` | the measured bindings, as a regression test |
| `python ef.py run capture-segments --plan interact` / `--plan panels` | drives one labelled window per surface, using those keys |
| `python ef.py re segment-types --corpus … --segments …` | per-window wire-type counts, named, with `--offset` to read only the new tail |

Keys are not guesses. `research/derived/input-contract.json` resolves them from
`libs/config/defaultprofile.xml` and its includes inside `SharedDataStrm-part4.pak`, and
joins them to `research/derived/wire-type-names.json`. Measured bindings this rests on:
inventory=`tab`, skills=`k`, map=`m`, journal=`j`, social=`o`, guilds=`f4`, season
rewards=`f9`, tokens=`f11`, emotes=`p`, warboard=`n`, raid=`l`, equipment sets=`,`
interact=`e`, abilities=`q`/`r`/`f`, rune=`g`, sheathe=`tilde`, loadouts=numpad 1-9,
mount=`x`, fishing=`f3`, camp=`y`, PvP flag=`u`, dodge=`lshift`, dialogue=`1`..`9`,`0`.

The action lists say what state a press needs before it means anything:
`playerinput_interact` gates on `IfHasValidInteraction` **and** `IfInput ui_interact`, so a
failed interact with nothing targeted is expected, not a defect. `playerinput_gather`
gates on `IfIsGathering`; `playerinput_craft` on `IfShouldCraft`.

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

### The map opens, draws, and — while idle — asks for nothing

This had to be checked before "none" could be reported, because a key that misses and a
panel with nothing to ask look identical in a log. Measured: pressing `m` renders the
complete town map with its legend, icons and filters, and the client emits **no message at
all** in that window.

That is not evidence the map is local. The map's *geometry* is local — it is drawn from
world state the replay already delivered — but the map's *contents* are not: the family
behind it carries **105** client→server messages, including
`TerritoryInteractorComponentServerFacet` (43), `TerritoryDetectorComponentServerFacet`,
and `GroupsComponentServerFacet_RequestPing` `0x967` / `RequestTargetPing` `0xda2` for the
party marks. And the log proves the client speaks them: `AttemptTerritoryUnlock` `0x8f9`
and `AttemptTerritoryExit` `0x1910` were both sent in earlier sessions on this machine.

The reading that survives both measurements: **the map draws from replicated state and
asks for updates on the events it cares about.** A server needs to deliver the world state
and to answer the territory and party-mark messages; it does not need a "get map" endpoint.

### `0xa39` is the screen-transition message, and it carries the screen id

`ObjectivesComponentServerFacet_NotifyOpenUiScreen` fired 20 times across the panel plan and
its distribution tracks the panel, not the key. Decoded to the byte — 48-byte payload,
container `[crc32][u32 0x28][16-byte player UUID]`, then `00 01` + `b9 28` (prefix varint
`0xa39`), then a 20-byte body:

```
body[0:8]   = 18 0f 8d 4e 57 36 97 c6    constant across every record
body[8:16]  = the first 8 bytes of the player UUID, REVERSED
body[16:20] = a screen id
```

The chronological sequence is the contract, and it is self-consistent:

| Time | Screen id | Window | Reading |
| --- | --- | --- | --- |
| 21:15:33 | `93adaabb` | idle-before | the screen the player was already on |
| 21:15:38 | `a1126b78` | map-close | **HUD** |
| 21:15:41 | `002f27e8` | journal-open | |
| 21:15:41 | `6cb0696c` ×2 | journal-open | journal is two screens (map + list) |
| 21:15:45 | `a1126b78` | journal-open | back to HUD |
| 21:15:49 | `1fe4393e` | social-open | |
| 21:15:53 | `a1126b78` | social-open | HUD |
| 21:15:57 | `75407dab` | guild-open | |
| 21:16:01 | `a1126b78` | guild-close | HUD |
| 21:16:04 | `6282c070` | guild-close | |
| 21:16:05 | `6282c070` | seasons-open | season rewards |
| 21:16:08 | `a1126b78` | seasons-open | HUD |
| 21:16:12 | `ea562b4e` | token-open | |
| 21:16:16 | `a1126b78` | token-open | HUD |
| 21:16:35 | `278d2a6b` | emote-open | |
| 21:16:39 | `a1126b78` | emote-open | HUD |

`a1126b78` is the HUD: it appears after **every** dismissal, 8 times. Each panel transition
is a pair — a panel id, then the HUD id. The ids are not CRC32 or FNV-1a of any panel name
tried (32 names × 3 hashes × 6 affixes): they are runtime screen-class identifiers, so
**measured** for the values and **unknown** for how the client derives them.

The map, warboard, raid and equipment-set windows produced **no** `0xa39` at all, which
matches the earlier result: those panels are local.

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

### The keys DO arrive, and the UI DOES work

This had to be ruled out before any negative above could be written, because "no traffic"
and "the harness pressed into the void" look identical in a log.

| Check | Result |
| --- | --- |
| `bmp-diff` before/after `tab` | **78.22% of pixels changed**, motion ratio 0.99x |
| the inventory panel | renders, item grid populated from the replay |
| a click on a gem | opens its tooltip with `Soltar`/`Dividir`/`Enlazar al chat` |
| a double-click on the weapons row | no visible change, no typed message |
| the character panel | renders **239 attribute points available**, with `+` buttons per attribute |
| a click on a `+` | no counter change, no typed message |
| `m` | renders the full town map, no typed message |

So: the window takes focus, `SendInput` scan codes reach it, panels open, and local UI works
with **no server round-trip at all**. Equipping and spending a point emitted nothing and
changed nothing — consistent with both being server-confirmed, but that is the
**hypothesis**, not the measurement. The measurement is "no typed request, and no visible
change from a click at that coordinate"; whether the click landed on the `+` is not proven,
so the attribute result is recorded as **partial**, not measured.

### The first field layout: `0x5de`, decoded statically

`AttributeComponentServerFacet_RequestSpendAttributePoints` (`0x5de`, type-table index
1502, envelope prefix bytes `9e 17`) is the plan's first target, and its body is now read
off both sides of the client's own codec. `re message-names 0x5de` resolves the
registration record `0x1480b6f90`; its accessor `FUN_142784f30` stores a codec facet at
`descriptor+0x48` whose vtable is `0x1480b7d28`. Facet slot `+0x20` (MARSHAL) is the thunk
`0x1414c0730`, which tail-calls the message object's vtable (`0x1480b7508`) slot `+0x60` =
`FUN_1427484d0`; facet slot `+0x28` (UNMARSHAL) constructs and reads through `FUN_1427486f0`
and `FUN_142750870`. Writer and reader agree field for field.

| # | Field | Codec | Object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64`, big-endian | `+0x08` |
| 2 | `local_actor_id_word0` | `u64`, big-endian | `+0x10` |
| 3 | attribute indices | prefix varint count, then count x `u32` BE, each <= 4 | `+0x40` |
| 4 | points per attribute | prefix varint count, then count x `u32` BE, each <= 700 | `+0x20` |

The bounds are the client's own asserts, read from the code: `FUN_141788630` refuses an
index above 4 and `FUN_14279bb40` refuses a points value above 700. Both vectors are
`AZStd` small vectors with room for 6 entries. The client builds the message in
`FUN_142760cf0`, whose only static caller is `FUN_1427789a0`: it walks an attribute list (a
count above 5 logs and returns) and hands over the two vectors plus two `u64` fields taken
from the character component (`FUN_1416c1c40`, and `*(player+0x88)` via `FUN_1416be9f0`).
The live `+` click does **not** reach that path — `FUN_1427789a0`, the builder and the
writer each recorded 0 hits across the two live sessions — so `FUN_1427789a0`'s own UI
trigger is still unidentified, and calling it "the character-panel path" was an inference
the live result does not support. Those two `u64` are most likely a 16-byte character
id; they are **named by position only and their semantic identity is not proven**.

**What the server must do:** handle `0x5de`, then change the attribute replicated state;
the `Attribute` family has zero reply messages, so nothing is sent back. **Evidence word:
measured** — order and codec come from the writer and the reader independently, and a live
record now matches them field for field (step 4 of `INTERACTION-DECOMP-PLAN.md` closed
2026-10-27, below). Client build `30fe6461...`.

**Live attempt, 2026-10-27 — negative, the click never reached the code.** One measured
session on the same build reached the world (`player spawn succeeds`, `InGame`, 26 slice
lines) and opened the `k` panel (`toggleSkillsComponent`, in-game title *Personaje*), whose
ATRIBUTOS tab rendered **239 PUNTOS DISPONIBLES** with a `+` per attribute. Two left-clicks
were sent at the FUERZA `+` centre (client-local `(531, 226)`, read off the shrink-image
pipeline and mapped back through the window scale), one plain and one under a Frida hook.
Neither produced a `0x5de`: `re segment-types` over the five click windows found only
`0x635` and `0x15d`, and `re field-differential --type 0x5de` found **0 bodies**. A read-only
Frida hook on the builder `FUN_142760cf0` and the writer `FUN_1427484d0` (both prologues
valid) recorded **0 hits each** for the whole window, so the client never even composed the
message. That resolves the 2026-10-26 ambiguity ("whether the click landed on the `+` is not
proven") in the negative direction — the spend path was never entered, and the attribute
stayed at 5 with 239 points still available. A click that does not reach the spend code
cannot confirm the layout, so field-for-field step 4 stays open and the evidence word stays
**partial**. Failed hypothesis: a plain `+` click on the replay-driven character panel
reaches `FUN_142760cf0`; it does not. Evidence:
`.azoth/logs/run-20261027-attr-spend-5de/`.

**The real trigger, 2026-10-27 — the `+` never sends; `ApplyAttributeChanges` does.** The only construction path for a `0x5de` object is the builder `FUN_142760cf0` (it is the only `lea` of the message vtable `0x1480b7508` outside the message constructor). Its only static caller is `FUN_1427789a0`, whose only static caller is `FUN_142778890`, and that function sits in a method-table slot at `0x1480bb5c8` next to the string `AttributeComponentClientFacet`. `FUN_1427789a0`'s else branch logs `AttributeComponentClientFacet` plus `"Attempting to ApplyAttributeChanges from remote entity."`, which names it: it is the `AttributeRequestBus` method **`ApplyAttributeChanges`** (method string `0x14841b508`). The same bus exposes `AddPendingPointsToAttribute` (`0x14841b4b0`), `RemovePendingPointsFromAttribute` (`0x14841b488`), `CancelPendingAttributePoints` (`0x14841b4d0`), `ResetAllAttributePoints` (`0x14841b4f0`) and `AddAttributePointsToPool` (`0x14841b468`), and the HUD reads `Hud.LocalPlayer.Attributes.PendingPoints` / `UnspentPoints` / `SpentPoints` / `BonusPoints`. So the `+` control **stages pending points** and `0x5de` is composed only when the client **applies** the pending allocation. That explains both 2026-10-27 live sessions exactly: they clicked the `+` dead-centre and the builder and writer recorded 0 hits, because the `+` was never the sender. The next live provocation must drive the apply/confirm, not the `+`. **Not yet measured:** which UI control invokes `ApplyAttributeChanges`.

**Live positive, 2026-10-27 — the APPLY step composes a real `0x5de`; evidence word now `measured`.** One measured session on build `30fe6461...` (world env: `AZOTH_REPLAY_LOCAL_PLAYER_UUID=character`, `AZOTH_REPLAY_STATE_STREAM=1`, `_SEQ=1`, `_MIN_SEQ=0x94`, `_ONLY_RECORD=1`, `_PERIOD_S=0.25`; world confirmed `state-stream-armed ... only_record 1, player_record 1, period_s 0.25`) drove the confirm. The character panel (`k`) rendered **239 PUNTOS DISPONIBLES**; a click on the FUERZA `+` staged one point (FUERZA 5→6, points 239→238) and activated the **`Asignar`** button, and a click on `Asignar` — the Confirm/Apply control that appears once pending points exist — fired, in the same instant, the read-only hooks: `FUN_1427789a0` (`ApplyAttributeChanges`) ×1, the builder `FUN_142760cf0` ×1 and the writer `FUN_1427484d0` ×1. The `+` alone fired none. On the wire the world logged `inbound-typed channel 0 type 0x5de type_dec 1502 size 54` at the exact apply time, and `re segment-types` over the session tail reported `0x5de` present only in the apply window (`AttributeComponentServerFacet_RequestSpendAttributePoints`, total 1). The record body (26 bytes, consumed exactly) is `0e 05 59 2a 1d 48 c4 17 | bf 85 31 4b bc 4a 95 1a | 01 00 00 00 02 | 01 00 00 00 01`: `field_a` u64 BE `0xe05592a1d48c417` and `local_actor_id_word0` u64 BE `0xbf85314bbc4a951a` (byte-identical to the builder's `*param_2`/`*param_3`), then a varint-counted u32 attribute-index vector `[2]` (≤4) and a varint-counted u32 points vector `[1]` (≤700) — the static layout **field for field**. `re field-differential --type 0x5de` used to return **0 bodies**: its channel-0 reader wanted the `00 01` marker at offset 0 while a client channel-0 record carries it at offset 24 (record header + 16-byte actor id == `1a 95 4a bc 4b 31 85 bf be 37 c3 d8 59 26 18 e0`). That was a tool gap, not a missing message, and it is **fixed (2026-10-27)**: `_channel0_body` now tries offset 0 then 24 (offset 0 first, so server records are unchanged — the 0x635 channel-1 path and its 20,000-body read are identical before and after), pinned by `reverse/tools/tests/test_field_differential.py::Channel0ClientRecordTest`, and `--type 0x5de` now returns the single 26-byte body. **Attribute index → attribute (settled 2026-10-27).** The wire index is the `CharacterAttributeType` enum. Its own name table — six `lea`s 15 bytes apart in one function (`0x144f48591`…), in the order `Constitution`, `Focus`, `Strength`, `Dexterity`, `Intelligence`, `NumAttributeTypes` — puts **Strength at 2**, which is exactly the index the live FUERZA click sent. So: **0 Constitution, 1 Focus, 2 Strength, 3 Dexterity, 4 Intelligence** (5 = `NumAttributeTypes`, the sentinel the `<=4` assert excludes). `Strength = 2` is measured (live); the other four follow from that name order and are consistent with it, not independently proven. Evidence: `.azoth/logs/run-20261027-attr-apply-5de/`.

### The gate under the whole interaction contract: "local only GDE"

The reason the `+` never sent anything is not `0x5de`-specific. The client refuses to send a wire type when the sending entity is a **local only** Game Data Entity, and that same guard sits in front of every client->server message. Measured on build `30fe6461...`:

- The refusal string `"Can't send messages with a local only GDE"` (`0x148049360`) is referenced by **664 distinct `.pdata` functions**, so it is the shared send guard, not a per-message check.
- The predicate is `func_0x000141721010` = `movzx eax, byte [entity+0x159]; ret`. A non-zero byte means local-only: the message is refused and only the log line is written.
- In the `0x5de` builder `FUN_142760cf0` the guard is at `0x142760d29`; its else branch logs that string and returns without composing the message.

So the blocker under `INTERACTION-DECOMP-PLAN.md` is one precondition, not 564 separate message contracts: **the local player's entity must be a server-backed GDE, not a local-only one, before any typed request can leave the client.** The atlas already names the state that establishes it: the record id **1** state bundle logs `Received new local player metadata, updating m_localPlayersServerGDERef` and writes `state+0x850/+0x870/+0x880` (see the local-player metadata entry in `client-functions.json`), and the recorded lever is the state stream restricted to that record (`AZOTH_REPLAY_STATE_STREAM=1`, `_SEQ=1`, `_MIN_SEQ=0x94`, `_ONLY_RECORD=1`, `_PERIOD_S=0.25`, on top of `AZOTH_REPLAY_LOCAL_PLAYER_UUID=character`). **Not yet measured:** whether delivering that record clears the `entity+0x159` byte. That is the next live check, and it is what would turn this negative into a positive.

**Live check, 2026-10-27 (second session) — PARTIAL: the flag is clear, yet `+` still composes nothing.** One measured session on the same build `30fe6461...` changed exactly one variable vs the negative above: the state stream was restricted to the local-player record (`AZOTH_REPLAY_STATE_STREAM=1`, `_SEQ=1`, `_MIN_SEQ=0x94`, `_ONLY_RECORD=1`, `_PERIOD_S=0.25`, on top of `AZOTH_REPLAY_LOCAL_PLAYER_UUID=character`). The world confirmed the lever at arm time (`state-stream-armed: only_record 1, seqs 0x98/0x9a/0x9c/0x9e, period_s 0.25`) and sent the 7,168-byte record-1 bundles 2,490 times. A read-only Frida hook on the gate predicate `FUN_0x141721010` recorded `[entity+0x159]` on **every** call (~22/s, matching the `0x635` input-stream send rate, so the dominant `0x20369836830` pointer is the local player's send entity): **the byte was `0` for every observation** (distinct values `{0}`); the client also kept emitting typed client->server messages (`0x635` stream, `0xe37 GuildsComponentServerFacet_RequestGetGuilds`), so the guard was not refusing this session. **But the attribute `+` still produced no `0x5de`.** The FUERZA `+` was clicked dead-centre (client-local `(531, 231)`, geometry re-derived after the `ef.py shot` PNG was found to include a 38 px titlebar; click delivery proved with a control tab-switch that changed the panel), and the builder `FUN_142760cf0`, writer `FUN_1427484d0` and panel path `FUN_1427789a0` all recorded **0 hits**; `re segment-types` over the click windows found only `0x635` and `0x15d`, and `re field-differential --type 0x5de` found **0 bodies**. So clearing the local-only flag is **not sufficient**: the spend path is still never entered even with `entity+0x159 == 0`. The causation of the clear is also not isolated (the hook attached after spawn, so no non-zero->zero transition was captured; the flag is merely observed `0` in a session that delivered record 1). Evidence word stays **partial**. Failed hypothesis: clearing `entity+0x159` via the record-1 metadata bundle lets the `+` compose `0x5de`. Evidence: `.azoth/logs/run-20261027-attr-spend-5de-metadata/`.

### The second field layout: `0xf37`, decoded statically

`PaperdollComponentServerFacet_ServerEquipItem` (`0xf37`, GUID `073f09e7-18ec-4818-aa72-17639cb0fdb2`, type-table index 3895) is the plan's second target. Same method as `0x5de`, and it lands on the same generic marshal thunk. `re message-names 0xf37` resolves record `0x14851dbe8`; its accessor `FUN_1468134b0` stores the codec facet at descriptor+`0x48` with vtable `0x1485181c8`, whose slot `+0x20` (MARSHAL) is the shared thunk `0x1414c0730` (`mov rax,[rdx]; jmp [rax+0x60]`) and whose slot `+0x28` (UNMARSHAL) is the ctor `0x1465662a0`. That ctor sets the message object's vtable to `0x14852cb00` (its `+0x08` is the name accessor -> `"PaperdollComponentServerFacet_ServerEquipItem"`), so the writer is object vtable `+0x60` = `FUN_1465ad7e0` and the reader is `+0x68` = `FUN_1465ae570` (reading through `FUN_1465e7fe0`). Writer and reader agree field for field.

| # | Field | Codec | Object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64`, big-endian | `+0x08` |
| 2 | `local_actor_id_word0` | `u64`, big-endian | `+0x10` |
| 3 | `field_c` | `u32` BE, an int in `[-1, 501]` (`FUN_142e6bae0`) | `+0x60` |
| 4 | `field_d` | `u32` BE, validated by `FUN_142d94d20` | `+0x58` |
| 5 | `field_e` | `u32` BE, validated by `FUN_142d94df0` | `+0x50` |
| 6 | `field_f` | 16 raw bytes, written and read verbatim with no byte swap | `+0x40` |
| 7 | `field_g` | `u8` bool (0/1) | `+0x30` |

The body is 45 bytes; the head (`FUN_1414dbca0`, two `u64` BE) is the shared envelope head `0x5de` also uses, and the u32 writer is `FUN_140876e70` / reader `FUN_14087a3c0`. **Evidence word: measured** (2026-10-29, live attempt #6 below) - the order and the codec come from the writer and the reader independently, and a live record now matches them field for field; the field meanings are still unnamed. Client build `30fe6461...`.

**Live attempt, 2026-10-27 — negative: the equip was never composed.** One measured session on build `30fe6461...` reached the world with the server-backed-entity env used for the `0x5de` positive, opened the inventory and the equipment panels, and tried to equip an item. A read-only Frida hook on the writer `FUN_1465ad7e0`, the reader `FUN_1465ae570` and the shared marshal thunk `0x1414c0730` recorded **0 hits each** for the whole session (the same hook kept counting `thunk-other`, so the instrumentation was live), and no `0xf37` record appeared on the wire. So the equip path was never entered. Whether the replay's inventory holds an *equippable* item, and whether equipping needs a control this attempt did not reach, are both unknown; this is a negative on the provocation, not on the layout. Evidence word stays **partial**. Evidence: `.azoth/logs/run-20261027-equip-0xf37/`.

**The real trigger, 2026-10-27 — a Paperdoll request-bus method behind a can-equip gate.** The only construction path for an `0xf37` object is the builder `FUN_146681060` (the second `lea` of the message vtable `0x14852cb00`; the first is the unmarshal ctor), and it carries the same `func_0x000141721010` local-only-GDE guard as `0x5de`. The builder names the fields it takes: `+0x08` and `+0x10` are the two `u64` entity head fields from `FUN_1416c1c40` and `FUN_1416be9f0` (identical to the `0x5de` head), `+0x40` is a **16-byte item id** from `FUN_145c495c0(itemDescriptor)`, `+0x30` is a bool passed on the stack, and `+0x60`/`+0x58`/`+0x50` are the caller's `(param_2, param_3, param_4)` — so the static layout's three trailing `u32` are the equip request's own parameters, not free fields. Its only caller is `FUN_1467a6f20`, which has **no direct callers**: it is a `PaperdollComponentServerFacet` vtable slot (`0x14853b838`, beside the `PaperdollComponentServerFacet` string) reached only through the request bus. Before composing, it runs a **can-equip gate** `FUN_14679da70` and refuses on several conditions (strings `"Unable to populate valid EquipItem request, make sure the player slice is setup"`, `"EquipItem while dead or in deaths door."`, `"ServerEquipItem did not succeed."`, `"PaperdollRequestBus"` `0x148554a08`). So `0xf37` is composed by the paperdoll/equip request path, not by a raw inventory click, and a refused equip never reaches the builder — consistent with the 2026-10-27 negative. **Not yet measured:** which UI control invokes that bus method.

**Live attempt #2, 2026-10-27 — the can-equip gate was never reached; no `0xf37` composed (negative on the GESTURE side, not a gate refusal).** One measured session on build `30fe6461...` (private copy own SHA-256 `97f17df3...`), world env `AZOTH_REPLAY_LOCAL_PLAYER_UUID=character` plus the restricted state stream (`_STATE_STREAM=1`, `_SEQ=1`, `_MIN_SEQ=0x94`, `_ONLY_RECORD=1`, `_PERIOD_S=0.25`; the world confirmed `state-stream-armed` at `21:24:42Z`, `only_record 1, player_record 1, period_s 0.25`), reached the world (`InGame reached, world streaming (26 slice lines), player possessed`). A read-only Frida hook on the **can-equip gate `FUN_14679da70`** (logging every hit and its return low byte, `0` = refuse), the **request-bus method `FUN_1467a6f20`**, the **builder `FUN_146681060`**, and the **writer `FUN_1465ad7e0`** recorded **0 hits on all four for the whole session** (`gate_refuse 0`, `gate_ok 0`), and **no `0xf37` record appeared on the wire** (`grep -c 0xf37 .azoth/logs/world.log` = 0). The gate therefore **did not refuse: it was never evaluated.** **Gestures probed:** the inventory (`tab`, 0.6 s hold) and the character sheet (`k`, 0.6 s hold) opened (frame diffs 77–83%); a **double-click** on an ARMAS weapon item *and* a **drag** of that item onto a paperdoll equipment slot (client `(1080,770) → (330,412)`) entered neither the request bus nor the gate. **Input is not the cause:** a control click on the FUERZA `+` (client `(423,182)`) on the same session incremented FUERZA 5→6 and PUNTOS DISPONIBLES 239→238, proving synthetic mouse reaches the UI and the coordinate map is exact. **Instrumentation is not the cause:** a second attach saw the shared marshal thunk `0x1414c0730` fire **239×/12 s** and read Frida hook stubs (`e9 …`) at both `FUN_14679da70` and `FUN_1467a6f20`, confirming those exact addresses were instrumented. So the failing side is the **trigger**: neither a `tab`-inventory double-click nor an inventory→paperdoll drag invokes the `PaperdollComponentServerFacet` equip request bus, so the can-equip gate is never consulted and its refusal strings never fire for these controls. Evidence word stays **partial** (still no live `0xf37` record; which UI control invokes the bus is unknown, and whether the replay inventory holds an *equippable* item is unproven). Failed hypothesis: an inventory item double-click, or a drag of an inventory item onto a paperdoll equipment slot, reaches the paperdoll equip request bus, which would let the gate separate a STATE refusal from a GESTURE miss. Evidence: `.azoth/logs/run-20261027-equip-gate-0xf37/`.

**Live attempt #3, 2026-10-28 - negative: the right-click context menu does not reach the equip path either.** With the env correct (`replay_local_player_uuid: character`, state stream on) the session reached the world and streamed it (26 `[WARNING] Slice:` lines, player possessed) - so the env/preflight fix worked and there was no black screen. But the untried control, right-click on an inventory item and its context-menu Equip entry, produced **0 hits** on the can-equip gate `FUN_14679da70`, the bus `FUN_1467a6f20`, the builder `FUN_146681060` and the writer `FUN_1465ad7e0`, and no `0xf37` on the wire. That makes **three** standard inventory gestures - double-click, drag onto a paperdoll slot, and right-click Equip - none of which enters the equip path. The message is composed by the paperdoll/equip request path and a refused equip never reaches the builder, so either the replay's inventory holds no equippable item or the invoking control is something else; both are unproven. Evidence word stays **partial**. Evidence: `.azoth/logs/run-20261028-equip-ctxmenu-0xf37/`.

**Static trigger trace, 2026-10-28 — the bus composes, a sibling does not, and the gate's preconditions are named.** On the same build, `FUN_1467a6f20` (`0x1467a6f20-0x1467a74c6`) is confirmed as the composing side: it runs the can-equip gate `FUN_14679da70`, resolves the item, and calls the builder `FUN_146681060`. `FUN_1467e6120` (`0x1467e6120-0x1467e678a`) also consults `FUN_14679da70` but never reaches the builder or the message vtable `0x14852cb00`, so it is a separate item action and not a second way to send `0xf37`. The gate's preconditions are now read from its own body: `param_1[0x48e]` must be non-zero (the player slice), the item resolver `(*(vtable+0x108))(param_2)` must return non-null (else it logs the make-sure-the-player-slice-is-setup string), and `func_0x000145c6bc00(item)` must be true. Because the gate recorded **0 hits** in all three live attempts, the miss is upstream of the gate: the UI never invoked the bus, so no gate refusal was ever evaluated. **Still unknown:** which UI control invokes `FUN_1467a6f20`. `re xref xrefs` indexes *code* targets only (280,623 entries) and cannot resolve a vtable-slot or data reference, so the EBus dispatcher behind the `PaperdollRequestBus` string (`0x148554a08`) was not reachable with the current tooling; a data-reference scan is the missing instrument. Evidence word stays **partial**. Client build `30fe6461...`.

**Live attempt #4, 2026-10-29 — inventory opens on a HELD Tab, and the equip path stayed silent.** One in-world session on build `30fe6461...` (client pid 9468, read-only hooks on `FUN_14679da70`, `FUN_1467a6f20`, `FUN_146681060`, `FUN_1465ad7e0`, attached after the frontend loaded) recorded **0 hits on all four for the whole 15-minute window**, and `frida-gate.jsonl` stayed empty: no equip request was composed. The same session fixed how the panel opens, from the client's own bindings: `libs/config/includes/uishared.xml` binds `toggleInventoryWindow` to `keyboard="tab"` in actionmap `ui`, and it opens only when TAB is **held** (~0.6 s); a 30 ms scan-code press from `send-input.py` is dropped, which is why the `TAB` and `i` presses showed no panel. `i` is bound to `MapObjectives`, not the inventory, which explains that miss. Input delivery itself is proven in the same session (a 1.3 s W hold moved the player, motion 0.89x). **Not run:** the drag from an inventory cell onto the doll's weapon slot - the client was killed when the read-only hook hit its 900 s timeout before that step - so the "correct doll slot" variable is still untested and the UI trigger behind `FUN_1467a6f20` remains unidentified. Evidence word stays **partial**. Evidence: `.azoth/logs/run-20261028b-equip-slot-0xf37/`.

**Live attempt #5, 2026-10-29 — a real drag onto the doll's weapon slot, still 0 hits.** One in-world session (client pid 2984, read-only hooks on the same four VAs) opened the inventory the measured way (hold TAB 0.6 s) and dragged an item from the ARMAS grid (window `(802,643)`) onto the doll's primary-weapon slot (window `(285,207)`) with the panel open. The drag was delivered - the client picked the item up and showed its tooltip (`Scutum de centinela`, Clase IV - a shield) and the source cell highlighted - but `gate`/`bus`/`builder`/`writer` recorded **0 hits**, no `0xf37` appeared, and the item was not equipped. The client was demonstrably sending other typed messages in the same window (`0x1b7`, `0x183`, `0x8f9`, `0xa39`, `0x34b` in `world.log`), so the send path is live and only the equip path is silent. With attempts #1-#4 this is **four distinct gestures** (double-click, drag onto a slot, right-click context menu, drag with the panel reliably open) that never reach `FUN_1467a6f20`. **Unknown:** whether this drop was a slot-type mismatch (a shield onto the weapon slot) rather than a missing wire path; a weapon-onto-weapon drag was not completed because the item tooltip latched over the panel and Escape did not clear it. Evidence word stays **partial**. Evidence: `.azoth/logs/run-20261029-equip-drag-0xf37/`.

**Data-ref instrument, 2026-10-29 — the panel controller is named, and the vtable base is the anchor.** A new dependency-free scanner (`reverse/tools/pe/xref-data.py`, exposed as `re xref-data`, test-first with a synthetic-PE test, 113 tests green) resolves the data and RIP-relative references that `re xref` cannot. On build `30fe6461...` it gives: `0x148554a08` (`"PaperdollRequestBus"`) -> code `0x1468eeadf` (`lea r8,[rip+...]`); `0x1467a6f20` -> only its vtable entry at `0x14853b838`; control `0x14841b508` (actually `"ApplyAttributeChanges"`, the `0x5de` control) -> code `0x145a50f23`. The slot address `0x14853b838` has **no** direct static reference, so the caller is reached by indexing the vtable base, not by a static pointer. The decompiled loader `FUN_1468edfc0` is the **PaperdollRequestBus provider / paperdoll-equipment panel controller** (it binds `PaperdollRequestBus` + `UILoadoutDefinition` and registers `GetActiveSlot`, `GetSlot`, `GetSlotRef`, `GetSlotIdByItemInstanceId`, `GetEquipLoadRatio`, `GetAmmoCount`, `IsSheathed`, ...); it is the read side and does **not** dispatch into `FUN_1467a6f20`. **Next anchor:** the vtable base that contains slot `0x14853b838`, then whatever `lea`s it. Still unknown: the UI control that invokes the equip request. Evidence word stays **partial**.

**Equip path anchored, 2026-10-29 - the client handler is `FUN_1469229c0`, and the vtable dispatch is server-side.** The data-ref scanner closed the anchor: the vtable base containing slot `0x14853b838` is **`0x14853b750`** (slot at offset `0xE8`, index 29), set by all three constructors `FUN_14670d5d0`, `FUN_14670dcf0`, `FUN_14670e360` (class object 0x518 B, reflection factory `FUN_1465e0620`); the adjacent `0x14853b740` is a 2-entry base-subobject vtable (candidate, unconfirmed). This build has **no** MSVC COL / game-class RTTI (`/GR-`; `reverse/tools/type/rtti.py selftest` -> 0 in-text COL slots), so an RTTI walk-back cannot find the base - it was proven structurally instead (the `"PaperdollComponentServerFacet"` name + GUID sit at `0x14853b6f8`, immediately before the vtable group). **There is no client-side call or jump to `0x1467a6f20`** and no paperdoll `call [vfptr+0xE8]`; the equip-request dispatch is server-side (message `ClientMessages::ServerEquipItem`, decorated name `0x14a24b86c`, method descriptor `0x14852cc70`). The **client side is the equip action handler `FUN_1469229c0`** (`0x1469229c0-0x146922d64`), which surfaces `"ServerEquipItem did not succeed."` at `0x146922c83` - that is the function a live probe must hook, not `FUN_1467a6f20`. Client build `30fe6461...`. Instrument: `reverse/tools/pe/xref-data.py` (`re xref-data`). **Still unknown:** the exact UI control that runs `FUN_1469229c0`, and whether it composes the message in a replay-driven session. Evidence word stays **partial**.

**Live attempt #6, 2026-10-29 - MEASURED: the double-click is the trigger, and the body matches the layout field for field.** One in-world session (client pid 11892) with read-only hooks on gate `FUN_14679da70`, bus `FUN_1467a6f20`, handler `FUN_1469229c0`, builder `FUN_146681060` and writer `FUN_1465ad7e0`: after opening the inventory (hold TAB 0.6 s) and **double-clicking a weapon cell** in the ARMAS grid (window `(897,642)`, `mouse.py dblclick`), the **gate, bus, builder and writer each fired exactly once** and the client sent `inbound-typed channel 0 type 0xf37 type_dec 3895 size 73`. The channel-0 record is `[24-byte header + 16-byte actor id][00 01][b7 3c = 3895][body]`, and the **45-byte body** is `307df08e15b85dab | bf85314bbc4a951a | 0000013f | 00000018 | 00000001 | d4a8f40d618a4a67ae390da64abc15bb | 00` - the static layout **field for field**: `field_a` u64 BE `0x307df08e15b85dab`; `local_actor_id_word0` u64 BE `0xbf85314bbc4a951a` (the local-player key the atlas already documents); `field_c` u32 BE `319` (inside the `[-1,501]` bound); `field_d` u32 BE `24`; `field_e` u32 BE `1`; `field_f` the 16-byte item id `d4a8f40d618a4a67ae390da64abc15bb`; `field_g` bool `0x00`. **Corrected:** the earlier "there is no client-side call to `FUN_1467a6f20`" reading was about *static* references only; the bus **does** run client-side in a real session, reached by vtable dispatch (which `xref-data` cannot see as a rel32 call), and the double-click drives it. The `FUN_1469229c0` handler did **not** fire on this path - it is the failure/notification side. **What the server must do:** read the two `u64` BE head fields, then `field_c`/`field_d`/`field_e` (u32 BE), the 16-byte item id and the bool, then change the paperdoll replicated state; `Paperdoll` has reply messages, unlike `Attribute`. Drag-onto-a-slot (attempt #5) and right-click (attempt #3) do **not** trigger it. **Evidence word: measured.** Evidence: `.azoth/logs/run-20261029c-equip-handler-0xf37/`.

### The third field layout: `0xda2`, decoded statically

`GroupsComponentServerFacet_RequestTargetPing` (`0xda2`, GUID `2559b6d7-06e9-4d69-8796-ee00b9d97df4`, type-table index 3490) is the plan's third target. Same method as `0x5de` and `0xf37`, and it lands on the same generic marshal thunk. `re message-names 0xda2` resolves record `0x1434471e0`; its accessor `FUN_1434471e0` stores the codec facet at descriptor+`0x48` with vtable `0x1481d1c48`, whose slot `+0x20` (MARSHAL) is the shared thunk `0x1414c0730` (`mov rax,[rdx]; jmp [rax+0x60]`) and whose slot `+0x28` (UNMARSHAL) is the ctor `0x1433fca50`. That ctor sets the message object's vtable to `0x1481d30e8` (the message name string `"GroupsComponentServerFacet_RequestTargetPing"` sits at `0x1481d3158`), so the writer is object vtable `+0x60` = `FUN_142e915a0` and the reader is `+0x68` = `FUN_1432dfd50` (reading the head through `FUN_14150e670`). Writer and reader agree field for field.

| # | Field | Codec | Object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x08` |
| 2 | `local_actor_id_word0` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x10` |
| 3 | `field_c` | `u64`, big-endian (`FUN_140877280`, htonl64 `FUN_1461668a0`) | `+0x20` |

The body is 24 bytes: the shared 16-byte head (`FUN_1414dbca0`, two `u64` BE) that `0x5de` and `0xf37` also use, then one more `u64` BE. The writer takes its third field from the message object's `+0x20` and the reader stores its third field at the same `+0x20`; the u64 reader is `FUN_14087af30`. **Evidence word: partial** - the order and the codec come from the writer and the reader independently, but no live record has been matched and the field meanings are unnamed. Client build `30fe6461...`. **What the server must do:** handle inbound `0xda2` as a 24-byte body - read the two `u64` BE head fields, then one `u64` BE - before sending anything back, since a wrong length desynchronizes the stream.

### The field layouts of the Groups entry points (`0x967`, `0xd9e`, `0xda3`, `0xdac`), decoded statically

Decoded 2026-10-29 with the same method as `0xda2`/`0x55` (registration accessor -> codec facet at descriptor+`0x48` -> MARSHAL `+0x20` (shared thunk `0x1414c0730`) / UNMARSHAL `+0x28` -> object-vtable writer `+0x60` / reader `+0x68`). Writer and reader agree field for field and slot for slot in every case; **no live record matched**, so each row stays `partial`. All four resolve `entry-match` in trait `ClientMessages`. Evidence: `.azoth/logs/run-20261029-groups-msg/groups-field-layouts.md`.

**`GroupsComponentServerFacet_RequestPing` `0x967`** (record `0x143444fe0`, facet `0x1481d1410`, writer `FUN_143417390` / reader `FUN_1433f9170`) - **body 30 B**

| # | field | codec | object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64` BE (shared head `FUN_1414dbca0`) | `+0x08` |
| 2 | `local_actor_id_word0` | `u64` BE (shared head) | `+0x10` |
| 3 | `field_c` | `u8` raw (`FUN_140876e10`/`FUN_14087a330`), asserted `<= 0x0e` | `+0x40` |
| 4 | `field_d` | `u32` BE (`FUN_140876ea0`/`FUN_14087a410`) | `+0x50` |
| 5 | `field_e` | `u32` BE | `+0x54` |
| 6 | `field_f` | `u32` BE | `+0x58` |
| 7 | `field_g` | `u8` bool `< 2` (`FUN_1408787b0`) | `+0x60` |

**`GroupsComponentServerFacet_CancelPing` `0xd9e`** (record `0x1434403e0`, facet `0x1481d1878`, writer `0x14259f170` / reader `FUN_14259f180`) and **`GroupsComponentServerFacet_CancelTargetPing` `0xda3`** (record `0x1434405e0`, facet `0x1481d20b0`, same writer/reader pair) - **both head-only, body 16 B**: `local_facet_id` `u64` BE `+0x08`, `local_actor_id_word0` `u64` BE `+0x10`.

**`GroupsComponentServerFacet_RequestRemoveRaidMember` `0xdac`** (record `0x143445be0`, facet `0x1481d5200`, writer `FUN_1433fc730` / reader `FUN_1432739d0`) - **body `16 + 1 + N`, N <= 40 -> 17..57 B**

| # | field | codec | object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64` BE (shared head) | `+0x08` |
| 2 | `local_actor_id_word0` | `u64` BE (shared head) | `+0x10` |
| 3 | `field_c_len` | prefix-varint length (`FUN_140877b10`/`FUN_14087b760`), bounded `< 0x29` | vector size (`+0x48`-`+0x20`) |
| 4 | `field_c_data` | `field_c_len` raw bytes (`FUN_140876e10`/`FUN_14087a330` loop) | inline buffer `+0x20..+0x48` |

**What the server must do:** `0x967` read the head + `u8` + three `u32` BE + `bool`, then change the Groups ping state; `0xd9e`/`0xda3` read the 16-byte head and nothing else, then cancel the (targeted) ping in replicated state; `0xdac` read the head + prefix-varint length (<= 40) + that many bytes (the raid-member id), then remove the member. A wrong length desynchronizes the stream in every case. Client build `30fe6461...`.

### The field layouts of the Entitlement/Store entry points (`0xc36`, `0x382`, `0xc2e`, `0xc30`, `0x1914`), decoded statically

Decoded 2026-10-29 with the same method (registration accessor -> codec facet `+0x48` -> MARSHAL/UNMARSHAL -> object-vtable writer `+0x60` / reader `+0x68`); all five land on the shared marshal thunk `0x1414c0730`. Writer and reader agree field for field; **no live record**, so every row stays `partial`. The `re decompile` calls fell back to the identical cached corpus (`status=ok`, same build) because a concurrent job held the Ghidra project lock - run one Ghidra job at a time for fresh pseudocode. Evidence: `.azoth/logs/run-20261029-entitlement-msg/REPORT.md`.

| wire | message | writer / reader | body |
| --- | --- | --- | --- |
| `0xc36` | `EntitlementComponentServerFacet_InitializeTransaction` | `FUN_1430186f0` / `FUN_143018790` | variable: head (2x `u64` BE) + inline `transaction` container at `+0x40` (15 sub-fields: byte strings, `u32` `+0x78`, 16 raw bytes `+0x80`, bool `+0x90`, `u32` `+0x138`, three varint vectors, one varint list) + `u8` bool `+0x30` |
| `0x382` | `EntitlementComponentServerFacet_ClientInitializeTransaction` | `FUN_143010b00` / `FUN_143010e60` | variable: head + three byte strings <= 8 (`+0x50/60/70`) + `u32` BE <= 4 (`+0x80`) + 16 raw bytes (`+0x90`) + three byte strings <= 38 (`+0xa0/d0/100`) + one byte string <= 256 (`+0x130`) + `u32` BE (`+0x238`) + `u8` bool (`+0x30`) |
| `0xc2e` | `EntitlementComponentServerFacet_RequestServerGetEntitlements` | `FUN_143016080` / `FUN_143016200` | `17 + len`: head + `u8` bool (`+0x48`) + varint-prefixed byte string <= 25 (`+0x20..+0x40`) |
| `0xc30` | `EntitlementComponentServerFacet_RequestServerSyncEntitlements` | `0x14259f170` / `0x14259f180` | head-only **16 B** (same pair as `0x1676`/`0x969`) |
| `0x1914` | `PlayerAppearanceComponentServerFacet_PurchaseAppearanceChange` | `FUN_146591280` / `FUN_146591ea0` | head + twelve `u8` enum bytes in slot order `+0x29, +0x2a, +0x28, +0x2b..+0x33` (validated <= 100 / <= 2 / <= 100) -> **28 B** |

**What the server must do:** parse each body exactly (strings and vectors are varint-length prefixed), then apply the transaction/change to the replicated entitlement/store state; a wrong length desynchronizes the stream. Client build `30fe6461...`. **Unknown:** all field semantics (names are positional) and the `0xc36` nested-container element shapes beyond the list above.

### The field layouts of the Ability/Progression entry points (`0xb29`, `0xa8d`, `0x458`), decoded statically

Decoded 2026-10-29 with the same method. Writer and reader agree field for field and slot for slot; **no live record**, so each row stays `partial`. `Ability` has one reply message (`MasteryTreeRespecResponse 0xb2a`) but none of these expects one; `ProgressionPoint` has zero replies. Evidence: `.azoth/logs/run-20261029-ability-msg/ability-field-layouts.md`.

| wire | message | writer / reader | body |
| --- | --- | --- | --- |
| `0xb29` | `AbilityComponentServerFacet_RequestApplyAbilityPoints` | `0x14259f170` / `0x14259f180` | head-only **16 B** (same pair as `0x1676`/`0x969`/`0xc30`) |
| `0xa8d` | `AbilityComponentServerFacet_RequestChangeMappedAbility` | `FUN_1465a8bb0` / `FUN_1465a9810` | **26 B**: head + `u16` BE (`+0x28`) + two `u32` BE (`+0x24` then `+0x20`; first `<= 2`) |
| `0x458` | `ProgressionPointComponentServerFacet_RequestAssignPoolPoints` | `FUN_143ccbb30` / `FUN_143ccbb60` | **28 B**: head + three `u32` BE (`+0x28`, `+0x24`, `+0x20`; last `<= 0x1000`) |

**What the server must do:** read the head and the fields in the order above, then apply the pending ability-point / mapped-ability / pool-point change in replicated state; a wrong length desynchronizes the stream. Client build `30fe6461...`.

### The field layouts of the P2P-trade entry points (`0x7a`, `0x106a`, `0x1ef`), decoded statically

Decoded 2026-10-29 **fresh** on build `30fe6461...` with the same method. `P2PTrade` is genuinely request/response (9 server replies); these three are requests whose fields are named positionally only. Writer and reader agree; **no live record**, so each row stays `partial`. Evidence: `.azoth/logs/run-20261029-trade-msg/trade-field-layouts.md`.

| wire | message | writer / reader | body |
| --- | --- | --- | --- |
| `0x7a` | `P2PTradeComponentServerFacet_UpdateOfferedCoin` | `FUN_142e915a0` / `FUN_1440aaac0` | **24 B**: head + one `u64` BE (`+0x20`, asserted `<= 1e9`) |
| `0x106a` | `P2PTradeComponentServerFacet_LockInOffer` | `0x14259f170` / `0x14259f180` | head-only **16 B** |
| `0x1ef` | `P2PTradeComponentServerFacet_ConfirmTrade` | `0x14259f170` / `0x14259f180` | head-only **16 B** |

**What the server must do:** read the head (and the offered-coin `u64` for `0x7a`), update the trade offer / lock in / confirm, then reply with the trade snapshot; a wrong length desynchronizes the stream. Client build `30fe6461...`.

### The field layouts of the Mount and remaining Paperdoll entry points (`0x1677`, `0x15f3`, `0xacc`, `0x4e5`, `0x1542`, `0xf3b`), decoded statically

Decoded 2026-10-29 with the same method; all six resolve `entry-match` in trait `ClientMessages` and share the head writer `FUN_1414dbca0` (2x `u64` BE) / reader `FUN_14150e670`. Writer and reader agree; **no live record**, so each row stays `partial`. Evidence: `.azoth/logs/run-20261029-mount-paperdoll-msg/mount-paperdoll-field-layouts.md`.

| wire | message | writer / reader | body |
| --- | --- | --- | --- |
| `0x1677` | `MountComponentServerFacet_DismissMount` | `FUN_1435f0d20` / `FUN_1438bb2b0` | **18 B**: head + `u8` raw (`+0x21`, `<= 17`) + bool (`+0x20`) |
| `0x15f3` | `MountComponentServerFacet_OnRequestChangeMount` | `FUN_1426d64f0` / `FUN_1426ffc00` | **20 B**: head + `u32` BE (`+0x20`) (same pair as `0x55`) |
| `0xacc` | `MountComponentServerFacet_OnEnableMounts` | `FUN_1425a3070` / `FUN_1425a30b0` | **17 B**: head + bool (`+0x20`) |
| `0x4e5` | `PaperdollComponentServerFacet_UnequipAllItems` | `FUN_1425a3070` / `FUN_1425a30b0` | **17 B**: head + bool (`+0x20`) (same pair as `0xacc`) |
| `0x1542` | `PaperdollComponentServerFacet_RequestSwitchToLoadout` | `FUN_142746100` / `FUN_14657a670` | **17 B**: head + `u8` raw (`+0x20`, `<= 30`, **not** a bool) |
| `0xf3b` | `PaperdollComponentServerFacet_ToggleSheath` | `FUN_1426d64f0` / `FUN_1440f4760` | **20 B**: head + `u32` BE (`+0x20`, `<= 51`) |

**What the server must do:** read the head and the one trailing field per message, then change the mount / paperdoll replicated state; a wrong length desynchronizes the stream. Client build `30fe6461...`.

### The Journal families: enumerated wires and the first decoded entry points (2026-10-29)

Enumerated and decoded 2026-10-29 (fresh Ghidra) with the same method; every wire verified `entry-match` in `ClientMessages` via the registration hook (not the adjacency table). **The registry now counts Objectives = 30 and Contracts = 16** (Journal surface join = 46); the plan's `27 / 14` (and an old `Journal | 41` line) are **stale**. All five rows below share MARSHAL thunk `0x1414c0730` and the head `FUN_1414dbca0` / `FUN_14150e670` (2x `u64` BE, 16 B); **no live record**, so each stays `partial`. Evidence: `.azoth/logs/run-20261029-journal-msg/`.

**Objectives = 30:** `0xefd 0xa4d 0xb69 0xefc 0xf02 0xcdf 0x716 0x961 0xf06 0xf09 0xd9c 0x59c 0x17d5 0x1ace 0x17f1 0xf0a 0x1a4d 0x1a4e 0xf07 0x19fa 0x1376 0x1d3 0x17d4 0xf01 0xa39 0xeff 0x15e0 0xa95 0xf03 0x5b2`

**Contracts = 16:** `0x814 0x8a4 0x4c9 0xb9c 0x440 0xba2 0x1487 0xb9f 0x9fc 0x340 0x1459 0x145c 0xba1 0x1623 0x1609 0xba0`

| wire | message | body | writer / reader |
| --- | --- | --- | --- |
| `0xa95` | `ObjectivesComponentServerFacet_SetObjectiveAutoPinning` | 17..53 B: head + varint(len <= 36) + N bool bytes | `FUN_1439f0870` / `FUN_1439f0910` |
| `0x5b2` | `ObjectivesComponentServerFacet_UpdateTrackedObjectives` | 17..81 B: head + varint(len <= 8) + N `u64` BE | `FUN_1439f2c00` / `FUN_1439f2c60` |
| `0xefc` | `ObjectivesComponentServerFacet_AbandonSingleObjective` | **24 B**: head + one `u64` BE | `FUN_1439e9ea0` / `FUN_1439ea010` |
| `0x814` | `ContractsComponentServerFacet_AcceptContractRequest` | **52 B**: head + raw 16 + raw 16 + `u32` BE | `FUN_142da5db0` / `FUN_142da5f90` |
| `0x9fc` | `ContractsComponentServerFacet_LookupContractsByParticipant` | **72/74 B measured**: head + 16 raw + 3x `u32` + blob64 (prefix varint, cap 64) + blob256 (prefix varint, cap 256) + `u32` + `u32`-vec (prefix varint, cap 3) + `u16`-vec (prefix varint, cap 25) + 16 raw last | `FUN_142d9e5d0` / `FUN_142d9e7a0` |

**What the server must do:** parse each body and change the objectives/contracts replicated state (`AbandonSingleObjective` has no reply; `AcceptContractRequest`/`LookupContractsByParticipant` expect one). **Next in these families:** `0xeff`, `0xa39`, `0xb9f`, `0x8a4`. Client build `30fe6461...`.

**Contracts closed, 2026-10-29 - the two wires that were blocked on nested sub-codecs.** The sub-codecs were decoded first, then the messages; writer and reader agree field for field and the two copy-ctors reproduce the field lists from the ctor side. Evidence: `.azoth/logs/run-20261029-contracts-subcodecs/`.

| sub-codec | writer / reader | layout | cap | over-cap behaviour |
| --- | --- | --- | --- | --- |
| A | `FUN_142dd8dc0` / `FUN_142db4a40` | `varint(n)` + n x 1 raw byte | 64 | writer emits length **0**; reader returns status 4 |
| B | `FUN_142db2750` / `FUN_142db4910` | `varint(n)` + n x 1 raw byte | 256 | same |
| C | `FUN_142db2960` / `FUN_142db8a20` | `varint(n)` + n x `u32` BE | 5 | same |

Prefix-varint widths (`FUN_140877b10`/`FUN_14087b760`): 1 B `< 0x80`, 2 B `< 0x4000`, 3 B `< 0x200000`, 4 B `< 0x10000000`, else 5 B.

**`0xb9f LookupContracts`** (writer `0x142da9aa0` / reader `0x142da9c10`) - **47..384 B**: head; `varint(<= 1)` + n x 16 raw bytes (`+0x40`); two `u32` BE 0..3 (`+0x60`, `+0x64`); sub-codec A <= 64 (`+0x68`); sub-codec B <= 256 (`+0xb0`); `u32` BE 0..100 (`+0x1b8`); 16 raw bytes **last** (`+0x30`).

**`0x8a4 CompleteContractRequest`** (writer `0x142da8760` / reader `0x142da8890`) - **75..95 B**: head; 16 raw (`+0x80`) then 16 raw (`+0x70`); `u32` BE 0..2 (`+0x38`, the same 3-way enum as `0xad3`/`0xaca`); `u32` 0..10000 (`+0x3c`); `u32` 0..4 (`+0x40`); `u32` **no range check** (`+0x44`); `u32` 0..10000 (`+0x48`); `u16` 0..10000 (`+0x4c`); sub-codec C <= 5 (`+0x50`); `u32` 0..5 **last on the wire, first in the object** (`+0x30`).

**Measured warning for any encoder:** an over-cap vector is **silent** on the write side (length 0, no error) while the reader rejects it with status 4 and clears the object, so over-running a cap produces a wrong answer rather than a visible failure. Client build `30fe6461...`.

### The Territory families: enumerated wires and the first decoded entry points (2026-10-29)

Enumerated and decoded 2026-10-29 (fresh Ghidra) with the same method; every wire verified `entry-match` in `ClientMessages`. **The registry counts `TerritoryInteractor` = 47 and `TerritoryDetector` = 5** client->server (52 total); the plan's `43` is stale. (`Territory` is a separate facet: `0xa77 UnclaimTerritory`.) All five rows share MARSHAL thunk `0x1414c0730`, the head `FUN_1414dbca0`/`FUN_14150e670`, and a shared **roster-entry sub-codec** `FUN_145c739d0`/`FUN_145ce8d80` (string@`+0x08`, string@`+0x30`, byte@`+0x58`). **No live record**, so each stays `partial`. Evidence: `.azoth/logs/run-20261029-territory-msg/`.

**`TerritoryInteractor` = 47:** `0xf6 0x1ab 0x1b6 0x1c5 0x36e 0x45e 0x550 0x5e1 0x68c 0x6bf 0x74f 0x764 0x7b3 0x86b 0x9d7 0x9fe 0xab2 0xab3 0xab4 0xab5 0xab6 0xab8 0xab9 0xaba 0xabb 0xabf 0xac1 0xac2 0xac3 0xac5 0xaca 0xacf 0xad3 0xad4 0xad7 0xad9 0xadb 0xadd 0xade 0xae0 0xae5 0xae7 0x139b 0x14cc 0x14cd 0x152a 0x17f4`

**`TerritoryDetector` = 5:** `0x8f9 0xa84 0xa88 0x13d9 0x1910`

| wire | message | body | writer / reader |
| --- | --- | --- | --- |
| `0xf6` | `TerritoryInteractorComponentServerFacet_RequestSetRoster` | >= 22 B var: head + 5 raw bytes + varint(<= 10) of `0x90`-byte roster entries | `FUN_1447e26d0` / `FUN_1447e2770` |
| `0x1c5` | `..._RequestStartProject` | **25 B** fixed: head + `u32` BE + bool + `u32` BE | `FUN_1447e34a0` / `FUN_1447e35f0` |
| `0x68c` | `..._RequestMovePlayer` | >= 31 B var: head + roster entry + 3x `u32` BE | `FUN_1447ee6e0` / `FUN_1447ee800` |
| `0x6bf` | `..._RequestSetGroupData` | **24 B** fixed: head + `u32` BE (<= 10) + 4 raw bytes | `FUN_1447ea930` / `FUN_1447eaaf0` |
| `0x74f` | `..._RequestSwapPlayers` | >= 38 B var: head + entryA + 2x `u32` + entryB + 2x `u32` | `FUN_1447f1890` / `FUN_1447f19f0` |

**What the server must do:** parse the head + roster entry/entries + scalars as above, then change the territory roster/project/group replicated state. **Next:** `0xad4 RequestRoster`, `0xae0 RequestLeave`, `0xae7 RequestRemoteInteract`, `0x9d7 SetTaxOrFee`. Client build `30fe6461...`.

**Second batch, 2026-10-29 - five more layouts (plus one bonus) and the updated counts.** Decoded fresh with the same method; the chain walker was calibrated on the two already-decoded controls (`0xf6`, `0x1c5`) and reproduced their atlas rows exactly before walking a new wire, and the object vtable is accepted only when its `+0x08` name accessor equals the `re message-names` string.

| wire | message | body | writer / reader |
| --- | --- | --- | --- |
| `0xad4` | `TerritoryInteractorComponentServerFacet_RequestRoster` | head-only **16 B** | `0x14259f170` / `0x14259f180` |
| `0xae0` | `..._RequestLeave` | **18 B**: head + `u16` BE (`+0x20`) | `0x1430c9f70` / `0x1430c9fb0` |
| `0xae7` | `..._RequestRemoteInteract` | **18 B**: head + `u16` BE (`+0x20`) | same pair as `0xae0` |
| `0x9d7` | `..._SetTaxOrFee` | **23 B**: head + `u16` BE (`+0x28`) + raw byte (`+0x24`) + **`f32` BE** (`+0x20`, reader clamps) | `0x1447e9cb0` / `0x1447e9ff0` |
| `0xeff` | `ObjectivesComponentServerFacet_RequestShareObjectiveWithGroup` | **24 B**: head + `u64` BE (`+0x28`) | `0x1439e9ea0` / `0x1439ea010` (same pair as `0xefc`) |
| `0xa39` | `ObjectivesComponentServerFacet_NotifyOpenUiScreen` | **20 B**: head + `u32` BE (`+0x20`) | `0x1426d64f0` / `0x1426ffc00` (same pair as `0x55`) |

**New primitive named:** `FUN_140876ea0` writes `f32` BE and `FUN_14087a410` reads it. **Counts after this batch:** Objectives 30 with 5 decoded (`0xa95 0x5b2 0xefc 0xeff 0xa39`), Contracts 16 with 2 (`0x814 0x9fc`), TerritoryInteractor 47 with 9 (`0xf6 0x1c5 0x68c 0x6bf 0x74f 0xad4 0xae0 0xae7 0x9d7`), TerritoryDetector 5 with 0. **Still open in these families:** `0xb9f LookupContracts` and `0x8a4 CompleteContractRequest` (both need their sub-codecs `FUN_142dd8dc0`/`FUN_142db2750`/`FUN_142db2960` decoded first). Next best: `0xad3 RequestSignupCount`, `0xacf RequestSignupList`, `0xaca RequestSignup`, then the two non-`DEBUG_` detector wires `0x8f9 AttemptTerritoryUnlock`, `0x1910 AttemptTerritoryExit`. Client build `30fe6461...`.

**Third batch, 2026-10-29 - the signup queries and both detector wires (fresh).** The chain walker was re-calibrated on `0xad4`/`0x1c5` (reproducing their atlas VAs) before any new wire, and the shared sub-codec `FUN_1429d6a30` was decoded first.

| wire | message | body | writer / reader |
| --- | --- | --- | --- |
| `0xad3` | `TerritoryInteractorComponentServerFacet_RequestSignupCount` | **20 B**: head + `u32` BE, range **0..2** | `0x1426d64f0` / `0x143ea65b0` |
| `0xacf` | `..._RequestSignupList` | **20 B**: head + `u32` BE, range **0..100** | `0x1426d64f0` / `0x1447eba20` |
| `0xaca` | `..._RequestSignup` | **22 B**: head + `u32` BE (0..2, `+0x24`) + `u16` BE (`+0x20`) | `0x1447e8cb0` / `0x1447e9070` |
| `0x8f9` | `TerritoryDetectorComponentServerFacet_AttemptTerritoryUnlock` | **54 B**: head + 16 raw token (`+0x38`) + `u64` BE `+0x48` + `u64` BE `+0x50` + `u16` `+0x24` + `u32` `+0x20` | `0x1429c1f60` / `0x1429c2010` |
| `0x1910` | `..._AttemptTerritoryExit` | **50 B**: same as `0x8f9` **minus the trailing `u32`** | `0x1429c31c0` / `0x1429c3420` |

**Sub-codec `FUN_1429d6a30` = 32 B:** raw 16 into `base+0x10` (no swap), `u64` BE into `base+0x20`, `u64` BE into `base+0x28`; with `base = object+0x28` that is `+0x38/+0x48/+0x50`. Ctor defaults: null UUID, `-1`, `0`. **Two measured lessons:** (1) **a shared writer does not imply a shared reader** - `0xad3`/`0xacf` share writer `0x1426d64f0` but differ only by which range validator stores the `u32` (`0x142de8260` 0..2 vs `0x142de85a0` 0..100), so reader-VA matching is not a way to group wire shapes; (2) the **`0..2` enum** (`0x142de8260`) appears at both `0xad3` and `0xaca` - the same C++ type at two wires, so it is a 3-valued signup selector, not a free `u32`. **Counts:** TerritoryInteractor 12/47 decoded; TerritoryDetector 2/5 (the 3 remaining are `DEBUG_` wires; `0xa88` cannot be named unambiguously because its GUID string is shared by two hooks). Client build `30fe6461...`.

### The Crafting / Inventories / GlobalStorage / Social families (2026-10-29)

Enumerated and decoded 2026-10-29 (fresh Ghidra) with the same method; 87/87 wires verified `entry-match` in `ClientMessages`. Counts: **Crafting 11, Inventories 11, GlobalStorage 15, Social 50** (the plan's `Social (45)` is stale; surface joins are Inventory(tab) 11, CraftingTreeExpandCollapse 11, inventario-storage 36). Five decodes pin **12 wires** because three of them are shared writer/reader groups. **No live record**, so each stays `partial`. Evidence: `.azoth/logs/run-20261029-craft-inv-social-msg/`.

| wire | message | body | group |
| --- | --- | --- | --- |
| `0xbb7` | `CraftingComponentServerFacet_CancelCrafting` | head-only **16 B** | 1 |
| `0x6c5` | `CraftingComponentServerFacet_InitiateSalvage` | **48 B** fixed (validators `FUN_141788630` <= 4, `FUN_142d49390` [-1,65535], `FUN_142d94df0` <= 10000) | 1 |
| `0x169f` | `GlobalStorageComponentServerFacet_ReadyGlobalOwnerData` | head + string vector + `u64` + 16 raw | 2 |
| `0x183` | `GlobalStorageComponentServerFacet_SetReplicateStorage` | **32 B measured**: head + 16 raw | shared by **5** GlobalStorage wires |
| `0x103f` | `SocialComponentServerFacet_RequestRemoveAllFriendInvites` | **17 B** | shared by **3** wires |

**What the server must do:** parse each body and change the crafting / storage / social replicated state. **Next:** `0xbb5 SetCraftingDetails`, `0x167b GetItems`, `0x1b84 RequestSearchStorage`, `0x9cb RequestSetChattingState`. Client build `30fe6461...`.

### The four refused inbound requests, recovered (2026-10-31)

The previous unit established that the blocker on the four remaining inbound requests was knowledge, not data: all their bodies already sit in `.azoth/logs/world.log` and are extracted to `research/fixtures/wire/wire-bodies.json`. Each of the four below was recovered with the plan's §2 method - anchor the type through the client's own registration hook, take the writer/reader from the registration chain, decompile, and match field by field against the real extracted body. Client build `30fe6461...`.

| wire | message | body | writer / reader | evidence |
| --- | --- | --- | --- | --- |
| `0x9d3` | `PlayerSettingsComponentServerFacet_ReceiveSettingsFromClient` | **20 B**: head + `u32` BE | `FUN_1426d64f0` / `FUN_142a57a30` | measured |
| `0x9fc` | `ContractsComponentServerFacet_LookupContractsByParticipant` | **72/74 B**: head + 16 raw + 3x `u32` + blob64 (prefix varint, cap 64) + blob256 (prefix varint, cap 256) + `u32` + `u32`-vec (prefix varint, cap 3) + `u16`-vec (prefix varint, cap 25) + 16 raw last | `FUN_142d9e5d0` / `FUN_142d9e7a0` | measured |
| `0x183` | `GlobalStorageComponentServerFacet_SetReplicateStorage` | **32 B**: head + 16 raw | `FUN_142cd2bf0` / `FUN_142cd2c30` | measured |
| `0x1098` | `TimeComponentServerFacet_SyncToClient` | head-only **16 B** | `0x14259f170` / `0x14259f180` | measured |

**Chain, per target.** All four resolve the same way: `re message-names <wire>` -> `record_fn` -> codec facet vtable (slot `+0x20` MARSHAL is the shared thunk `0x1414c0730`) -> object vtable set by the facet's `+0x28` ctor. The object vtable is accepted only because its `+0x70` string equals the `re message-names` name.

| wire | record_fn | facet vtable | object vtable | `+0x60` writer | `+0x68` reader |
| --- | --- | --- | --- | --- | --- |
| `0x9d3` | `0x142a63080` | `0x148102930` | `0x1481029c0` | `0x1426d64f0` | `0x142a57a30` |
| `0x9fc` | `0x142dd4ea0` | `0x148149848` | `0x148147e68` | `0x142d9e5d0` | `0x142d9e7a0` |
| `0x183` | `0x142d08080` | `0x1481394c8` | `0x1481399f8` | `0x142cd2bf0` | `0x142cd2c30` |
| `0x1098` | `0x144086cf0` | `0x1482fff40` | `0x1482ff7d0` | `0x14259f170` | `0x14259f180` |

**`0x9d3`, 20 B:** head (2x `u64` BE, `FUN_1414dbca0` / `FUN_14150e670`) + one `u32` BE (`FUN_140876e70` / `FUN_14087a3c0`). The committed body `d1a94ccc870660b0 bf85314bbc4a951a 000097c9` is consumed exactly.

**`0x9fc`, 72/74 B:** the two length-capped fields are **raw prefix-varint-counted blobs**, not strings: sub-codec A (`FUN_142dd8dc0` / `FUN_142db4a40`, cap 64) and B (`FUN_142db2750` / `FUN_142db4910`, cap 256), both using the shared prefix varint `FUN_140877b10` / `FUN_14087b760` as the length. The `u32`-vec (`FUN_142db28d0` / `FUN_142db87a0`, cap 3) and `u16`-vec (inline / `FUN_142db7e40`, cap 25) are prefix-varint counted. **The length encoding is pinned by the codec pair, not inferred from the sample:** every committed body carries zero-length blobs, which only rules out a multi-byte fixed length. Both widths decode field for field and re-encode byte for byte.

**`0x183`, 32 B - the facet conflict is resolved: GlobalStorage.** `re message-names 0x183` and the object-vtable `+0x70` string both say `GlobalStorageComponentServerFacet_SetReplicateStorage`; the earlier atlas label `InventoriesComponentServerFacet_SetReplicateStorage` is wrong and is corrected above. Body is head + a raw 16-byte run (`FUN_1408787b0(object+0x20, 0x10)`); writer and reader agree field for field, and the same codec is shared by five GlobalStorage wires.

**`0x1098`, 16 B head-only:** absent from the atlas before this. The writer `0x14259f170` is a `jmp` thunk (bytes `e9 2b cb f3 fe`) to the shared head writer `FUN_1414dbca0` and the reader `0x14259f180` stops after the head, so the body is exactly the two head `u64` BE. The committed 16-byte body is consumed exactly.

Evidence word **measured** for all four: each layout is matched field for field against a real record and every committed body round-trips byte for byte. Field *meanings* (what the bytes say) remain unnamed. Evidence: `research/fixtures/wire/wire-bodies.json`; the four functions are in `research/atlas/client-functions.json`.

### The Vitals / Aoi / PlayerAppearance / Entitlement families (2026-10-29)

Enumerated and decoded 2026-10-29 (fresh Ghidra) with the same method; **49/49 wires verified `entry-match`**. Counts: **Vitals 25, Aoi 4, PlayerAppearance 2, Entitlement 18** (the plan's `Vitals (21)` is stale; Aoi/PlayerAppearance/Entitlement match). Five decodes pin **nine** wires because four are shared writer/reader groups. **No live record**: a scan of every `inbound-typed` line (141 distinct inbound wires) contains none of the 49, so every row stays `partial`. Evidence: `.azoth/logs/run-20261029-vitals-aoi-msg/`.

**`Vitals` = 25:** `0x5c 0x160 0x377 0x3f5 0x43d 0x561 0x837 0xd7a 0xeef 0xf39 0xfb3 0x1010 0x10cd 0x10ce 0x10cf 0x10d6 0x10d8 0x10d9 0x10db 0x10dc 0x10dd 0x14b2 0x180e 0x1885 0x1b77`

**`Aoi` = 4:** `0x120 0x283 0x406 0x7e5` · **`PlayerAppearance` = 2:** `0x190c 0x1914` · **`Entitlement` = 18:** `0x382 0xc28 0xc2e 0xc30 0xc36 0xc38 0xc39 0x12d5 0x138d 0x13f3 0x1485 0x1633 0x169e 0x1879 0x1a0a 0x1a0b 0x1a0c 0x1a29`

| wire | message | body | writer / reader |
| --- | --- | --- | --- |
| `0x1885` | `VitalsComponentServerFacet_RequestSetCurrentHealth` (+ `0x10d9`) | **20 B**: head + `f32` BE (`+0x20`) | `FUN_1425a28b0` / `FUN_1425a28f0` |
| `0x837` | `VitalsComponentServerFacet_RequestSetStatValue` (+ `0x10cd`) | **21 B**: head + `u8` (`+0x24`) + `f32` BE (`+0x20`) | `FUN_1447ec4c0` / `FUN_1465b0240` (tail `FUN_1466a1630`) |
| `0x43d` | `VitalsComponentServerFacet_RequestDamageSelf` | **32 B**: head + `u32` (`+0x2c`) + `f32` (`+0x28`) + `u32` (`+0x24`) + `f32` (`+0x20`) | `FUN_1465894b0` / `FUN_146589590` |
| `0x10d6` | `VitalsComponentServerFacet_RegisterListener` (+ `0x10d8`) | **40 B**: head + 16 raw (`+0x30`) + `u64` BE (`+0x40`) | `FUN_1427d3210` / `FUN_1427d3270` |
| `0x7e5` | `AoiComponentServerFacet_RequestDebugGridData` (+ `0x120`) | **52 B**: head + `u32` (`+0x28`) + 16 raw (`+0x2c`) + 16 raw (`+0x3c`) | `FUN_1414cce00` / `FUN_1414ccef0` (tail `FUN_1415ad690`) |

**What the server must do:** set the stat/health in replicated vitals state (clamp against the max), run self-damage through the damage pipeline once, add/remove the listener subscription, and answer (or empty-answer) the AOI debug grid query; the parse must never desynchronize the stream. **Next best:** `0x13f3 RequestClaimEntitlement` (its pair `0x1426d64f0`/`0x1426ffc00` is already the atlas `0x55` pair, so it costs no new codec), `0x190c DebugSetAppearance`, `0x283 DebugAssignGridLayer`, `0x561 RequestDoAfflictionDamage`, `0xf39 RequestSuicide` + `0x10ce` (asymmetric pair). The 11 head-only Vitals wires need no decode (the `0x14259f170`/`FUN_14259f180` pair, 16 B). Client build `30fe6461...`.

**Cheap rows, 2026-10-29 (fresh; six wires).** Calibration reproduced the `0x55` chain exactly before any new address was trusted.

| wire | message | body | writer / reader |
| --- | --- | --- | --- |
| `0x13f3` | `EntitlementComponentServerFacet_RequestClaimEntitlement` | **20 B**: head + `u32` BE (`+0x20`) - the `0x55` pair, byte for byte | `0x1426d64f0` / `0x1426ffc00` |
| `0xf39` | `VitalsComponentServerFacet_RequestSuicide` | **18 B**: head + bool (`+0x21`) + bool (`+0x20`) | `0x1425f2530` / `0x14326f6c0` |
| `0x10ce` | `VitalsComponentServerFacet_DebugRequestSuicide` | **18 B**, identical to `0xf39` | `0x1425f2530` / `0x1425f2590` |
| `0x561` | `VitalsComponentServerFacet_RequestDoAfflictionDamage` | 24 + varint + n: head + string (`+0x28`) + `f32` BE (`+0x24`) + `u32` BE (`+0x20`) | `0x14659a3f0` / `0x14659a4e0` |
| `0x283` | `AoiComponentServerFacet_DebugAssignGridLayer` | **222 B** + two strings: head + three 36-byte cell sub-heads + 2 strings + scalars (27 fields, container at `+0x30`) | `0x141512090` / `0x141512130` |
| `0x406` | `AoiComponentServerFacet_DebugResetAoiTracking` | head-only **16 B** | `0x1414dbca0` (the head writer itself, not the `0x14259f170` thunk) / `0x1414dbd10` |

**`0xf39`/`0x10ce` asymmetry, stated exactly:** one shared writer, two different readers whose inlined bool helpers (`FUN_1432812b0` vs `FUN_1425f5e20`) are instruction-for-instruction identical apart from one pointer load and both enforce `byte < 2`. The field order, codec and 18-byte body are the **same** for both: the asymmetry is in generated code and intent (the `DEBUG_` variant), **not on the wire**. Client build `30fe6461...`.

**Entitlement second pass, 2026-10-29 (fresh; 5 decodes pinning 6 wires).** Of 13 candidates, 6 were skipped as `DEBUG_` variants (`0xc28 0xc38 0xc39 0x1485 0x169e 0x1879`); the control `0x13f3` reproduced its atlas VAs before any new wire was walked.

| wire | message | body | writer / reader |
| --- | --- | --- | --- |
| `0x12d5` | `EntitlementComponentServerFacet_RequestResetEntitlements` | head-only **16 B** | `0x14259f170` / `0x14259f180` |
| `0x1a29` | `EntitlementComponentServerFacet_RequestMutePenaltyExpired` | head-only **16 B** (same pair) | `0x14259f170` / `0x14259f180` |
| `0x1633` | `..._ConfirmTransactionWithClientTransactionId` | **32 B** fixed: head + 16 raw bytes (no swap, `+0x30`) | `0x142959860` / `0x1429598a0` |
| `0x138d` | `..._RequestSyncPrimeGaming` | **16 + varint + len**, variable: head + one byte string (**no writer-side bound**) | `0x14294ef30` / `0x14294ef60` |
| `0x1a0a` | `..._ClientConfirmTransaction` | **17..55 B**: head + varint byte string, len **<= 38** (guarded both ways, `0x26`) | `0x143013b80` / `0x143013fb0` |
| `0x1a0c` | `..._ClientDeleteTransaction` | same as `0x1a0a` (one decode pins both) | same pair |

**What the server must do:** read the head only for `0x12d5`/`0x1a29`, then reset the entitlement set / clear the mute penalty; for `0x1633` match the 16 raw bytes to the open transaction before confirming; for `0x138d` push the opaque blob to the Prime Gaming path (**cap its length defensively** - the client does not); for `0x1a0a`/`0x1a0c` resolve or delete that client transaction (len <= 38). **Not decoded:** `0x1a0b ClientTransactionCancelled` (`0x143016720`/`0x143016780`) - the cheapest remaining row. Client build `30fe6461...`.

### The field layout of `0x55` (Chat AddSubscription), decoded statically

`ChatComponentServerFacet_AddSubscription` (`0x55`, GUID `4b8ff2a2-0b01-4a13-9808-8eae117ad2d9`, type-table index 85) is decoded with the same method as `0x5de`, `0xf37` and `0xda2`. `re message-names 0x55` resolves the registration record `0x143e7ab60`; its accessor stores a codec facet at descriptor+`0x48` with vtable `0x1482cfe60`, whose slot `+0x20` (MARSHAL) is the shared thunk `0x1414c0730` (`mov rax,[rdx]; jmp [rax+0x60]`) and whose slot `+0x28` (UNMARSHAL) is the ctor `0x143e61850`. That ctor sets the message object's vtable to `0x1482d03f8` (its `+0x08` is the name accessor `0x143e62d00`, a `lea rax,[rip+...]` -> `"ChatComponentServerFacet_AddSubscription"` at `0x1482d0468`), so the writer is object vtable `+0x60` = `FUN_1426d64f0` and the reader is `+0x68` = `FUN_1426ffc00`. Writer and reader agree field for field.

| # | Field | Codec | Object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x08` |
| 2 | `local_actor_id_word0` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x10` |
| 3 | `field_c` | `u32`, big-endian (`FUN_140876e70`, htonl `FUN_146166830`) | `+0x20` |

The body is 20 bytes: the shared 16-byte head (`FUN_1414dbca0`, two `u64` BE) that `0x5de`, `0xf37` and `0xda2` also use, then one `u32` BE. The writer takes its third field from the message object's `+0x20` and the reader stores its third field at the same `+0x20`; the u32 reader is `FUN_14087a3c0` and the reader head is `FUN_14150e670`. **Evidence word: partial** - the order and the codec come from the writer and the reader independently, but no live record has been matched and the field meanings are unnamed. Client build `30fe6461...`. **What the server must do:** handle inbound `0x55` as a 20-byte body - read the two `u64` BE head fields, then one `u32` BE - before changing the chat-subscription state, since a wrong length desynchronizes the stream.

### The field layout of `0x1676` (Mount SummonMount), decoded statically

`MountComponentServerFacet_SummonMount` (`0x1676`, GUID `2c1c2135-368d-47c9-b2e9-3fd101b71f67`, type-table index 5750) is decoded with the same method as `0x5de`, `0xf37` and `0xda2`. `re message-names 0x1676` resolves the registration record `0x1438ec0b0`; its accessor stores a codec facet at descriptor+`0x48` with vtable `0x148234c58`, whose slot `+0x20` (MARSHAL) is the shared thunk `0x1414c0730` (`mov rax,[rdx]; jmp [rax+0x60]`) and whose slot `+0x28` (UNMARSHAL) is the ctor `0x1438bb7b0`. That ctor sets the message object's vtable to `0x148237228` (its `+0x08` is the name accessor `0x1438c1ee0`, a `lea rax,[rip+...]` -> `"MountComponentServerFacet_SummonMount"` at `0x148237298`), so the writer is object vtable `+0x60` = `0x14259f170` (a `jmp` thunk, bytes `e9 2b cb f3 fe`, to the shared head writer `FUN_1414dbca0`) and the reader is `+0x68` = `FUN_14259f180`. Writer and reader agree field for field: **both stop after the head**, so this message is head-only.

| # | Field | Codec | Object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x08` |
| 2 | `local_actor_id_word0` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x10` |

The body is 16 bytes: only the shared head (`FUN_1414dbca0`, two `u64` BE) that `0x5de`, `0xf37` and `0xda2` also use. The writer is the head writer reached through a `jmp` thunk and the reader `FUN_14259f180` calls only the head reader `FUN_14150e670`, with no extra codec; there is no third field on either side. **Evidence word: partial** - the order and the codec come from the writer and the reader independently, but no live record has been matched and the field meanings are unnamed. Client build `30fe6461...`. **What the server must do:** handle inbound `0x1676` as a 16-byte body - read the two `u64` BE head fields and nothing else - before summoning the mount, since expecting a longer body would desynchronize the stream.

### The field layout of `0x1b7` (Auction ExecuteTransaction), decoded statically

`CurrencyConversionComponentServerFacet_RequestExecuteTradingPostTransaction` (`0x1b7`, GUID `ac7d4486-80bc-48cf-9e22-aabcc5652f77`, type-table index 439) is decoded with the same method as `0x5de`, `0xf37`, `0xda2`, `0x55` and `0x1676`. `re message-names 0x1b7` resolves the registration record `0x14381f420`; its accessor stores a codec facet at descriptor+`0x48` with vtable `0x1482240d8`, whose slot `+0x20` (MARSHAL) is the shared thunk `0x1414c0730` (`mov rax,[rdx]; jmp [rax+0x60]`) and whose slot `+0x28` (UNMARSHAL) is the ctor `0x1437c1f20`. That ctor sets the message object's vtable to `0x148223810` (its `+0x08` is the name accessor `0x1437c0130`, bytes `48 8d 05 49 37 a6 04 c3`, a `lea rax,[rip+0x4a63749]` -> `"CurrencyConversionComponentServerFacet_RequestExecuteTradingPostTransaction"` at `0x148223880` = vtable+`0x70`), so the writer is object vtable `+0x60` = `FUN_142cd4180` and the reader is `+0x68` = `FUN_1437bffe0` (the same pointer the ctor calls). Writer and reader agree field for field.

| # | Field | Codec | Object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x08` |
| 2 | `local_actor_id_word0` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x10` |
| 3 | `field_c` | `u32`, big-endian (`FUN_140876e70`, reader `FUN_14087a3c0`) | `+0x28` |
| 4 | `field_d` | `u32`, big-endian (`FUN_140876e70`, reader `FUN_14087a3c0`), validated `<= 100000000` by `FUN_142e6bbb0` | `+0x24` |
| 5 | `field_e` | `u8` bool (0/1), raw 1-byte block (writer stream vtable `+0x40`, reader `FUN_1408787b0`), must be `< 2` | `+0x20` |

The body is 25 bytes: the shared 16-byte head (`FUN_1414dbca0`, two `u64` BE) that `0x5de`, `0xf37`, `0xda2`, `0x55` and `0x1676` also use, then two `u32` BE in the order `+0x28` then `+0x24`, then one bool byte. The writer takes its two `u32` from the message object's `+0x28` and `+0x24` in that order and the reader stores them at the same two slots in the same order, so the two are not swapped; the `u32` reader is `FUN_14087a3c0` and the reader head is `FUN_14150e670`. **Evidence word: partial** - the order and the codec come from the writer and the reader independently, but no live record has been matched and the field meanings are unnamed. Client build `30fe6461...`. **What the server must do:** handle inbound `0x1b7` as a 25-byte body - the two `u64` BE head fields, then two `u32` BE, then one bool byte - before applying the trading-post transaction, since a wrong length desynchronizes the stream.

### The field layout of `0x969` (Attribute RefundSpentPoints), decoded statically

`AttributeComponentServerFacet_RequestRefundSpentPoints` (`0x969`, GUID `9f759be2-2fea-4d9b-8572-366bfd07de70`, type-table index 2409) is decoded with the same method as `0x5de`, `0xf37`, `0xda2`, `0x55` and `0x1676`. `re message-names 0x969` resolves the registration record `0x142784d30`; its accessor stores a codec facet at descriptor+`0x48` with vtable `0x1480b7a40`, whose slot `+0x20` (MARSHAL) is the shared thunk `0x1414c0730` (`mov rax,[rdx]; jmp [rax+0x60]`) and whose slot `+0x28` (UNMARSHAL) is the ctor `0x142749990`. That ctor sets the message object's vtable to `0x1480b6700` (its `+0x08` is the name accessor `0x142745e30`, bytes `48 8d 05 39 09 97 05 c3`, a `lea rax,[rip+0x5970939]` -> `"AttributeComponentServerFacet_RequestRefundSpentPoints"` at `0x1480b6770` = vtable+`0x70`), so the writer is object vtable `+0x60` = `0x14259f170` (a `jmp` thunk, bytes `e9 2b cb f3 fe`, to the shared head writer `FUN_1414dbca0`) and the reader is `+0x68` = `FUN_14259f180`. Writer and reader agree field for field: **both stop after the head**, so this message is head-only.

| # | Field | Codec | Object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x08` |
| 2 | `local_actor_id_word0` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x10` |

The body is 16 bytes: only the shared head (`FUN_1414dbca0`, two `u64` BE) that `0x5de`, `0xf37`, `0xda2`, `0x55` and `0x1676` also use. The writer is the head writer reached through a `jmp` thunk and the reader `FUN_14259f180` calls only the head reader `FUN_14150e670`, with no extra codec; there is no third field on either side. **This differs from its `0x5de` sibling:** `0x5de` (`RequestSpendAttributePoints`) carried two varint-counted `u32` vectors (attribute indices `<= 4`, then points `<= 700`) and its body was 26 bytes, but the refund sibling carries no vectors at all - it is a parameterless 16-byte head-only request. The writer (thunk `0x14259f170`) and reader (`0x14259f180`) are literally the same pair `0x1676` uses. **Evidence word: partial** - the order and the codec come from the writer and the reader independently, but no live record has been matched and the field meanings are unnamed. Client build `30fe6461...`. **What the server must do:** handle inbound `0x969` as a 16-byte body - read the two `u64` BE head fields and nothing else - then refund the spent attribute points in replicated state; the `Attribute` family has zero reply messages, so nothing is sent back.

### `0x658` is a mis-map: it resolves to the Javelin trait `IGritComponentListener`, so the decode target is the real `ServerUnequipItem` at `0xf38`

The plan (`research/docs/INTERACTION-DECOMP-PLAN.md`) lists the entry point
`PaperdollComponentServerFacet_ServerUnequipItem` at wire `0x658`, and the derived tables
(`research/derived/wire-type-names.json` source `az-registry`, `input-contract.json`)
repeat it. **The client's own registration contradicts it.** `re message-names 0x658`
resolves index 1624 (GUID `9842bde5-2a7d-4388-b128-524347a9e18e`) to
`IGritComponentListener`, a **Javelin trait, not a `ClientMessages` type** (registration
lambda mangled `InstallRegistrationHook@VIGritComponentListener@Javelin@@...`, trait
`Javelin`). Its registration record `0x14680a4b0` installs a codec facet at descriptor+
`0x48` with vtable `0x148517878`, whose slot `+0x20` is `0x140294a00` - **not** the shared
marshal thunk `0x1414c0730` - and whose slot `+0x28` is `0x146564450`, which is **not
inside any `.pdata` function**. Wire `0x658` therefore has no `ClientMessages` writer/reader
and no field layout to read, so it is left out of the decode set on that ground alone. Its
sibling pair confirms the swap: `re message-names 0xf38` (index 3896, GUID
`8282246d-7664-4676-a8ce-05e04a9daacd`, one row above the already-decoded `0xf37`)
resolves to `PaperdollComponentServerFacet_ServerUnequipItem` through the same
`entry-match` path, and `wire-type-names.json` independently carries index 3896 =
`ServerUnequipItem` from the `rdata` source. The next subsection decodes that real
`ServerUnequipItem`.

### The field layout of `0xf38` (Paperdoll ServerUnequipItem), decoded statically

This is the sibling the plan means by its `0x658` line (see the mis-map note above):
`PaperdollComponentServerFacet_ServerUnequipItem` at wire **`0xf38`** (GUID
`8282246d-7664-4676-a8ce-05e04a9daacd`, type-table index 3896), decoded with the same
method as `0x5de`, `0xf37`, `0xda2`, `0x55`, `0x1676`, `0x1b7` and `0x969`. `re
message-names 0xf38` resolves the registration record `0x1468138b0` (GUID string
`0x148518a28`); it stores a codec facet at descriptor+`0x48` with vtable `0x148518b58`,
whose slot `+0x20` (MARSHAL) is the shared thunk `0x1414c0730` (`mov rax,[rdx]; jmp
[rax+0x60]`) and whose slot `+0x28` (UNMARSHAL) is the ctor `0x1465686f0`. That ctor sets
the message object's vtable to `0x148518918` (its `+0x08` is the name accessor
`0x146567640`, bytes `48 8d 05 89 13 fb 01 c3`, a `lea rax,[rip+0x1fb1389]` ->
`"PaperdollComponentServerFacet_ServerUnequipItem"` at `0x1485189d0`), so the writer is
object vtable `+0x60` = `FUN_146566a10` and the reader is `+0x68` = `FUN_1465672f0`
(reading the tail through `FUN_1465e7d70`). Writer and reader agree field for field.

| # | Field | Codec | Object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x08` |
| 2 | `local_actor_id_word0` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x10` |
| 3 | `field_c` | `u32` BE (`FUN_140876e70` writer / `FUN_14087a3c0` reader), validated by `FUN_142d94d20` | `+0x2c` |
| 4 | `field_d` | `u32` BE (same codec pair), an int in `[-1, 501]` (`FUN_142e6bae0`) | `+0x28` |
| 5 | `field_e` | `u32` BE (same codec pair), validated by `FUN_142d94df0` | `+0x24` |
| 6 | `field_f` | `u8` bool (0/1), raw 1-byte block (writer stream vtable `+0x40`, reader `FUN_1408787b0`), must be `< 2` | `+0x20` |

The body is 29 bytes: the shared 16-byte head (`FUN_1414dbca0`, two `u64` BE) that
`0x5de`, `0xf37`, `0xda2`, `0x55`, `0x1676`, `0x1b7` and `0x969` also use, then three
`u32` BE in the writer's order `+0x2c`, `+0x28`, `+0x24`, then one bool byte. The reader
runs the three `u32` through the same validators and stores them at the same slots in the
same order (`FUN_142d94d20`->`+0x2c`, `FUN_142e6bae0`->`+0x28`, `FUN_142d94df0`->`+0x24`,
bool->`+0x20`), so nothing is swapped; the `u32` reader is `FUN_14087a3c0` and the reader
head is `FUN_14150e670`. Two extra calls in both halves
(`FUN_141626440`/`FUN_141651260`) are a local AZStd copy-construct and destroy of the
message's own `+0x20` member, not wire codec.

**It does NOT share `0xf37`'s shape.** The equip sibling `0xf37` was 45 bytes and carried a
**16-byte raw item-id block** at `+0x40` (written verbatim, no byte swap) plus its bool at
`+0x30`; the unequip sibling has **no raw block**, its bool sits at `+0x20`, and it
identifies what to remove by the three `u32` (its own slots `+0x2c`/`+0x28`/`+0x24`)
rather than by an item id. Both use the same three range validators, but unequip orders
them `FUN_142d94d20`, `FUN_142e6bae0`, `FUN_142d94df0` whereas equip ordered them
`FUN_142e6bae0`, `FUN_142d94d20`, `FUN_142d94df0`. **Evidence word: partial** - the order
and the codec come from the writer and the reader independently, but no live record has
been matched and the field meanings are unnamed. Client build `30fe6461...`. **What the
server must do:** handle inbound `0xf38` as a 29-byte body - the two `u64` BE head fields,
then three `u32` BE, then one bool byte - then remove the identified item in replicated
state, since a wrong length desynchronizes the stream.

**Live attempt, 2026-10-29 (negative on the gesture) - no `0xf38` composed.** One in-world session on build `30fe6461...` opened the inventory (hold TAB 0.6 s), located the equipped weapon slot on the doll at window `(274,233)`, and tried (a) a **double-click on the equipped weapon** and (b) a **drag from that slot to the inventory grid** at `(900,470)`. Neither produced a `0xf38` on the wire and the client sent **no typed message at all** in those windows - unlike the equip double-click, which fires `gate`/`bus`/`builder`/`writer`. (The session also corrected a coordinate: an earlier click at `(276,196)` was ~37 px high and merely closed the panel.) The unequip gesture's UI trigger is therefore **not** the equip sibling's double-click and is still unidentified; evidence word stays **partial**. Evidence: `.azoth/logs/run-20261029c-unequip-0xf38/`.

### The field layout of `0x169d` (Inventories QueryInventories), decoded statically

`InventoriesComponentServerFacet_QueryInventories` (`0x169d`, GUID
`5042e9de-567c-45eb-a112-829e68a7c263`, type-table index 5789) is decoded with the same
method as `0x5de`, `0xf37`, `0xda2`, `0x55`, `0x1676`, `0x1b7` and `0x969`, and
`re message-names 0x169d` confirms the name (entry-match). It resolves the registration
record `0x143617b30` (GUID string `0x148201738`); that record stores a codec facet at
descriptor+`0x48` with vtable `0x148200370`, whose slot `+0x20` (MARSHAL) is the shared
thunk `0x1414c0730` (`mov rax,[rdx]; jmp [rax+0x60]`) and whose slot `+0x28` (UNMARSHAL)
is the ctor `0x1435f0110`. That ctor sets the message object's vtable to `0x148201650`
(its `+0x08` is the name accessor `0x1435f48d0`, bytes `48 8d 05 29 ce c0 04 c3`, a
`lea rax,[rip+0x4c0ce29]` -> `"InventoriesComponentServerFacet_QueryInventories"` at
`0x148201700`), so the writer is object vtable `+0x60` = `FUN_1435f4700` and the reader is
`+0x68` = `FUN_1435f47a0`. Writer and reader agree field for field.

| # | Field | Codec | Object slot |
| --- | --- | --- | --- |
| 1 | `local_facet_id` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x08` |
| 2 | `local_actor_id_word0` | `u64`, big-endian (shared head `FUN_1414dbca0`) | `+0x10` |
| 3 | `field_c` | `u32` BE (`FUN_140876e70` writer / `FUN_14087a3c0` reader) | `+0x88` |
| 4 | `field_d` | nested container (see below): presence byte, prefix-varint vector of `0x58`-byte string pairs, one string, one `u32` BE | `+0x20` |

`field_d` is **not a scalar**, which is why this body is variable-length while every other
decoded sibling so far is fixed-size. The writer `FUN_141725e20(msg+0x20)` and the reader
`FUN_1417af5b0(msg+0x20)` agree on its shape: (a) one byte via the stream vtable `+0x40`
telling whether an AZStd ref-object pointer is present (`FUN_1415a4920` / `FUN_1417b2e70`;
the reader's byte must be `< 2`); (b) a **prefix-varint count** (`FUN_140877b10` writer /
`FUN_14087b760` reader) of `0x58`-byte items, each carrying two length-prefixed byte
strings at item+`0x08` and item+`0x30` (`FUN_140876f20` writer / `FUN_14087a570` reader, a
prefix-varint length then raw bytes); (c) one length-prefixed byte string at container+
`0x38`; (d) one `u32` BE at container+`0x60`. The count is bounded by `0x2000001` on both
sides, and the empty/overflow branch writes a zero count.

The shared 16-byte head (`FUN_1414dbca0`, two `u64` BE) is the same one `0x5de`, `0xf37`,
`0xda2`, `0x55`, `0x1676`, `0x1b7` and `0x969` use; the `u32` writer is `FUN_140876e70`
and the reader head is `FUN_14150e670`. **Evidence word: partial** - the order and the
codec come from the writer and the reader independently, but no live record has been
matched and the field meanings are unnamed. Client build `30fe6461...`. **What the server
must do:** handle inbound `0x169d` by reading the two `u64` BE head fields, then one `u32`
BE, then the nested container (one presence byte, a varint count of `0x58`-byte string
pairs, one string, one `u32` BE), then change the inventory replicated state; a wrong
length desynchronizes the stream.

### Wire-label audit of the interaction plan (2026-10-28)

Every wire number `research/docs/INTERACTION-DECOMP-PLAN.md` lists in its per-system
sections (section 3) and section 5 order, plus the one name it gives in the section 4
asymmetry table, is resolved with `re message-names <wire>`. Each row is a direct binary
lookup, so the evidence word for the resolution is **measured**. Client build
`30fe6461...` (`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`). The
plan's short labels are quoted as written; the binary-name column is the full
`re message-names` result at that wire.

| Plan label | plan wire | binary name at that wire | verdict | wire where the name really is |
| --- | --- | --- | --- | --- |
| `ChatComponentServerFacet_AddSubscription` | `0x55` | `ChatComponentServerFacet_AddSubscription` | MATCH | — |
| `SetLanguageEnum` | `0x101e` | `ChatComponentServerFacet_SetLanguageEnum` | MATCH | — |
| `GroupsComponentServerFacet_RequestPing` | `0x967` | `GroupsComponentServerFacet_RequestPing` | MATCH | — |
| `RequestTargetPing` | `0xda2` | `GroupsComponentServerFacet_RequestTargetPing` | MATCH | — |
| `CancelPing` | `0xd9e` | `GroupsComponentServerFacet_CancelPing` | MATCH | — |
| `CancelTargetPing` | `0xda3` | `GroupsComponentServerFacet_CancelTargetPing` | MATCH | — |
| `RequestRemoveRaidMember` | `0x1557` | `GroupsComponentServerFacet_RequestJoinableLobbyCountsForActivity` | MIS-MATCH | `0xdac` = `GroupsComponentServerFacet_RequestRemoveRaidMember` |
| `RequestAllActivityJoinableLobbyCounts` | `0x1555` | `GroupsComponentServerFacet_RequestAllActivityJoinableLobbyCounts` | MATCH | — |
| `EntitlementComponentServerFacet_InitializeTransaction` | `0xc36` | `EntitlementComponentServerFacet_InitializeTransaction` | MATCH | — |
| `ClientInitializeTransaction` | `0x382` | `EntitlementComponentServerFacet_ClientInitializeTransaction` | MATCH | — |
| `RequestServerGetEntitlements` | `0xc2e` | `EntitlementComponentServerFacet_RequestServerGetEntitlements` | MATCH | — |
| `RequestServerSyncEntitlements` | `0xc30` | `EntitlementComponentServerFacet_RequestServerSyncEntitlements` | MATCH | — |
| `PlayerAppearance…PurchaseAppearanceChange` | `0x1914` | `PlayerAppearanceComponentServerFacet_PurchaseAppearanceChange` | MATCH | — |
| `MountComponentServerFacet_SummonMount` | `0x1676` | `MountComponentServerFacet_SummonMount` | MATCH | — |
| `DismissMount` | `0x1677` | `MountComponentServerFacet_DismissMount` | MATCH | — |
| `OnRequestChangeMount` | `0x15f3` | `MountComponentServerFacet_OnRequestChangeMount` | MATCH | — |
| `OnEnableMounts` | `0xacc` | `MountComponentServerFacet_OnEnableMounts` | MATCH | — |
| `OnEnableMounts` (client facet) | `0xabd` | `MountComponentClientFacet_OnEnableMounts` | MATCH | — |
| `OnMountDashToggleChanged` | `0x187c` | `MountComponentServerFacet_OnMountDashToggleChanged` | MATCH | — |
| `OnMountSlowWalkChanged` | `0x187f` | `MountComponentServerFacet_OnMountSlowWalkChanged` | MATCH | — |
| `CurrencyConversionComponentServerFacet_RequestExecuteTradingPostTransaction` | `0x1b7` | `CurrencyConversionComponentServerFacet_RequestExecuteTradingPostTransaction` | MATCH | — |
| `P2PTradeComponentServerFacet_UpdateOfferedCoin` | `0x7a` | `P2PTradeComponentServerFacet_UpdateOfferedCoin` | MATCH | — |
| `LockInOffer` | `0x106a` | `P2PTradeComponentServerFacet_LockInOffer` | MATCH | — |
| `ConfirmTrade` | `0x1ef` | `P2PTradeComponentServerFacet_ConfirmTrade` | MATCH | — |
| `PaperdollComponentServerFacet_ServerEquipItem` | `0xf37` | `PaperdollComponentServerFacet_ServerEquipItem` | MATCH | — |
| `ServerUnequipItem` | `0x658` | `IGritComponentListener` (`Javelin`, no codec facet) | MIS-MATCH | `0xf38` = `PaperdollComponentServerFacet_ServerUnequipItem` |
| `UnequipAllItems` | `0x1743` | `PlayerComponentServerFacet_DebugSetMatchId` | MIS-MATCH | `0x4e5` = `PaperdollComponentServerFacet_UnequipAllItems` |
| `RequestSwitchToLoadout` | `0x160` | `VitalsComponentServerFacet_SaveSnapshot` | MIS-MATCH | `0x1542` = `PaperdollComponentServerFacet_RequestSwitchToLoadout` |
| `ToggleSheath` | `0xf3b` | `PaperdollComponentServerFacet_ToggleSheath` | MATCH | — |
| `RequestSpendAttributePoints` | `0x5de` | `AttributeComponentServerFacet_RequestSpendAttributePoints` | MATCH | — |
| `RequestApplyAbilityPoints` | `0xb29` | `AbilityComponentServerFacet_RequestApplyAbilityPoints` | MATCH | — |
| `RequestChangeMappedAbility` | `0xa8d` | `AbilityComponentServerFacet_RequestChangeMappedAbility` | MATCH | — |
| `RequestAssignPoolPoints` | `0x458` | `ProgressionPointComponentServerFacet_RequestAssignPoolPoints` | MATCH | — |
| `MasteryTreeRespecResponse` (section 4) | `0xb2a` | `AbilityComponentClientFacet_MasteryTreeRespecResponse` | MATCH | — |

**Four** of the 34 checked labels are wrong: `RequestRemoveRaidMember` `0x1557`,
`ServerUnequipItem` `0x658`, `UnequipAllItems` `0x1743`, and `RequestSwitchToLoadout`
`0x160`.

Only the `0xf38` correction sits in the ±4-row neighbourhood of its plan wire (`0xf37` is
`ServerEquipItem`, `0xf38` is `ServerUnequipItem`, adjacent rows). The other three real
names are not in the neighbourhood of the plan's wire — the ±4 rows around `0x1557`,
`0x1743` and `0x160` hold no row with those names — so they were located by resolving the
full type table and confirmed with a direct `re message-names` on the wire named in the
last column; no name is guessed.

**Root cause (reported, not fixed in code).** All four wrong labels come from
`research/derived/wire-type-names.json`, the table produced by the adjacency heuristic
`reverse/tools/scan-wire-names.py` that this atlas already documents as **disproven**, and
they are inherited by `research/derived/input-contract.json` because it joins its message
families to that file's names; the client's own registration hook, `re message-names`
(`research/derived/message-names.json`), is **measured** correct for all four. Therefore
any derived table that resolves a wire to a NAME through `wire-type-names.json` may be
wrong and must be checked against `re message-names` before it is used to aim a probe or
write a server.

### The channel-1 body changes SHAPE with the UI, not with the key

The one structural positive. The ALC body (`0x635`,
`ActionListComponentServerFacet_ReceiveInputFromClient`) is **not a fixed layout**. Its
length and its position-marker offset take a small set of stable values that track what the
player is looking at:

| Player state | Body length | `3d 4c cc cd` at | Share in its window |
| --- | --- | --- | --- |
| idle, walking, combat, any key press | **283** | **91** | 100% of every idle window |
| inventory open | **298** | **94** | 99/99 |
| skills panel open | **298** | **94** | 100/100 |
| panel being opened (burst) | 298..370 | 94 | 22/61 |
| panel being closed (burst) | 293..323 | 91 | 60/80 |

The 15-byte growth is inserted **before** the position marker, so every absolute offset
after it shifts by 3 — and the tail stays anchored to the end of the body. That single fact
explains the trap the first pass fell into: a naive byte-by-byte map reported **133
offsets** as "different with a panel open", and they were one shifted region, not 133
fields. Any tool that compares `0x635` bodies without grouping by shape is measuring its
own misalignment.

**What the two panel segments differ in.** Comparing only bodies of the *same* width — the
only valid comparison, and the one the tool did not make at first — the two panel-open
segments (`inventory-open-idle` and `skills-open-idle`, both 298 B, 99 and 100 bodies) differ
at **14** offsets. Five of them carry a clean two-valued pattern:

| Absolute offset | From-end (298 B) | inventory open | skills open |
| --- | --- | --- | --- |
| `0x059` | `b[-209]` | `0x04` | `0x00` |
| `0x09c` | `b[-142]` | `0x04` | `0x00` |
| `0x0c8` | `b[-98]` | `0x04` | `0x00` |
| `0x0f4` | `b[-54]` | `0x04` | `0x00` |
| `0x120` | `b[-10]` | `0x04` | `0x00` |

Five offsets in lockstep is one field repeated at a stride (the gaps are 67, 44, 44, 44
bytes), not five independent fields — the same shape as the position marker's repetition. So
the reading is a **per-slot record** whose flag is `0x04` for the inventory, and the skills
panel sets `0x00` in every slot.

**This corrects the first version of this section**, which reported *two* from-end offsets
(`b[-10]`, `b[-54]`) and concluded that the skills panel had no separating offset at all.
That test compared from-end offsets across bodies of **different widths**, where an absolute
offset is a different field in each width, so it excluded `0x59`, `0x9c` and `0xc8` — the
same field, read at the wrong anchor. The equal-width comparison recovers all five. The two
originally reported offsets are two of the five, so nothing that was reported was wrong;
what was wrong was the count and the conclusion drawn from it.

Validated on two windows that are **not** part of the plan (the ad-hoc manual clicks at
20:58): 120/120 and 180/180 bodies carried `(298, 94)` with `0x04` at those offsets,
reproducing the signature independently.

Evidence word: **measured** for the shapes, the offsets and the `0x04`/`0x00` pattern;
**unknown** for what the 15 inserted bytes mean, for the field's width (one byte of a
bitfield, or an enum), and for what the other nine differing offsets are.

### The trap, written down because it cost a pass

An offset is only a candidate field when it is **constant inside every segment and differs
between them**. Applying that rule strictly to the 20 windows that share the modal
`(283, 91)` shape yields **9** offsets — and all 9 differ only for `idle-before`, the first
window, which is a position drift at the start of the run. Zero of them separate the keys.
That is the honest answer for key-driven input: at this level of the protocol, pressing
`q` or `tab` is **not** distinguishable in the idle body. Whatever distinguishes them is
either in the 15-byte UI block or in the encoding of the record, not in a per-key byte.

A second trap, in the same family: a `0xa39` payload has its type marker at offset **24**,
not 0, because the client wraps it in its own container. Reading only offset 0 reports
zero records for a type that is present 20 times.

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

### The next three inbound requests: equip, UI screen, territory unlock (2026-11-06)

The plan's section-5 order starts Attribute (`0x5de`) then Paperdoll (`0xf37`/`0xf38`)
then Groups (`0xda2`), Chat (`0x55`), Mount (`0x1676`), CurrencyConversion (`0x1b7`),
then Journal / map / crafting / inventory / social. The atlas decodes all of those, but
the evidence standard is a REAL body in the session log, and only some have one.
`0x5de` has **no** body anywhere - `export-wire-bodies.py` reports it NOT FOUND in
`.azoth/logs/world.log` and `services/world/rep_traffic.jsonl`, and
`test_seeded_spend_layout_is_typed_but_has_no_body` pins that honesty - so Attribute is
skipped. `0xda2`, `0x55`, `0x1676` and `0x1b7` are decoded but also have **no** body in
either log (the extractor reports each NOT FOUND). Families the atlas does not decode yet
(Guilds, Social, VoiceChat, MetaAchievement, Traversal, SpectatedPlayer, Twitch, the Player
bandwidth/cull requests, the ActionList throttle) are skipped on that ground alone.

The next three decoded requests that carry a real body are therefore Paperdoll
`0xf37` (plan #2), then within plan #7 Journal -> Objectives `0xa39` and map/territory ->
TerritoryDetector `0x8f9`. Each layout below is matched against a real record field for
field and round-trips byte for byte; **the atlas agrees with the bytes and no correction was
needed**. All three share the 16-byte head and have no reply message, so the server writes
replicated state. Client build `30fe6461...`.

| wire | message | body | writer / reader | bodies | evidence |
| --- | --- | --- | --- | --- | --- |
| `0xf37` | `PaperdollComponentServerFacet_ServerEquipItem` | **45 B**: head + 3x `u32` BE + 16-byte `item_id` + bool | `FUN_1465ad7e0` / `FUN_1465ae570` | 4 (rep_traffic) | measured |
| `0xa39` | `ObjectivesComponentServerFacet_NotifyOpenUiScreen` | **20 B**: head + `u32` BE `screen_id` | `FUN_1426d64f0` / `FUN_1426ffc00` | 8 (world.log) | measured |
| `0x8f9` | `TerritoryDetectorComponentServerFacet_AttemptTerritoryUnlock` | **54 B**: head + 16 raw token + 2x `u64` BE + `u16` BE + `u32` BE | `0x1429c1f60` / `0x1429c2010` | 1 (world.log) | measured |

**`0xf37` `field_f` is named `item_id`.** The builder `FUN_146681060` fills object `+0x40`
from `FUN_145c495c0(itemDescriptor)`, so the client's own code names the 16-byte run the
item's id; its meaning moves from `layout-only` to `known` (offset and bytes unchanged).
The three `u32` and the bool stay `layout-only`. **`0xa39` `field_c` is named `screen_id`**:
the message's own name says it is the screen, and the measured transition sequence gives
its values (`a1126b78` after every dismissal - the HUD - and one id per panel). **`0x8f9`**
names only its head; `unlock_token` and the two `u64`, the `u16` and the `u32` are
`layout-only`.

The cards are `msg.server-equip-item` (promoted candidate -> verified),
`msg.objectives-notify-open-ui-screen` and `msg.territory-detector-attempt-territory-unlock`.
Their functions are filed in `research/atlas/client-functions.json`
(`paperdoll_server_equip_item_writer_20261027`,
`objectives_notify_open_ui_screen_writer_20261106`,
`territory_detector_attempt_territory_unlock_writer_20261106`), and their bodies are in
`research/fixtures/wire/wire-bodies.json` (31 records, extracted by
`scripts/export/export-wire-bodies.py`). The `item_id` and `unlock_token` runs stay
`Opaque` in the codec, so the world records the report rather than reading an unnamed run.

## The shared 2 x u64be head, recovered (2026-11-01)

Every client->server `ComponentServerFacet` request that carries the 16-byte head
is built the same way, and the head is the sending facet's own address, not
request data. Client build `30fe6461...`.

**The writer.** `FUN_1414dbca0(msg, stream)` is three lines: `FUN_140877280(&local,
msg+0x08, stream)`, then - after copying `msg+0x10` into a stack local -
`FUN_140877280(&local, &tmp, stream)` again. `FUN_140877280` is `FUN_1461668a0`
(htonl64) followed by the stream's own raw-write slot `+0x40` with a length of 8.
So `field_a` is `msg+0x08` written straight and `field_b` is `msg+0x10` copied
through a local and written by the same call: one source per field, one codec.

**The reader.** `FUN_14150e670(msg, out, stream)` mirrors it: `FUN_14087af30(..,
msg+0x08, stream)` reads the first `u64` (ntohll `FUN_146168b00`) and sets the
success flag at `out+1`; on success a second `FUN_14087af30(.., &tmp, stream)`
reads the next one and stores it at `msg+0x10`. The message-object constructors
initialise `msg+0x08 = 0` and `msg+0x10 = 0xffffffff`, so the head is a plain
pair of message-object slots, not a computed structure.

**Where the two values come from - six wirings, one answer.** Two accessors on
the component fill them, and every builder found calls exactly these two, in
this order:

| accessor | reads | becomes |
| --- | --- | --- |
| `FUN_1416c1c40(comp)` | `[ [GDE+8] + 8 ] + [GDE+0x10]` | `msg+0x08` (`local_facet_id`) |
| `FUN_1416be9f0(comp, &tmp)` | `*[ FUN_14165c230(weak{GDE+0x60,+0x68,+0x70}) + 0x88 ]` | `msg+0x10` (field_b) |

`GDE` is `*(comp+8)`: the object whose null-assert calls `UnsafePtr` / `SafePtr`
and whose local-only send guard `func_0x000141721010` polices (`"Can't send
messages with a local only GDE"`, `"ClientGDE"`). `FUN_14165c230` is the
validated dereference of the weak handle, so `+0x88` is read off the session
object the GDE holds, not off anything the request carries.

Builders per wire: `0x9d3` `FUN_142a5c250` <- `FUN_142a644e0`; `0x1098`
`FUN_14407b520` <- `FUN_14408d410`; `0x9fc` `FUN_142dbd490` <- `FUN_142db3ec0`;
`0x183` `FUN_142ce5c50`; `0x5b2` `FUN_143a06ec0`; `0xa95` `FUN_143a06cb0`; plus
the two the atlas had already decoded, `0x5de` `FUN_142760cf0` and `0xf37`
`FUN_146681060`. The first three copy `*param_2`/`*param_3` from their caller and
that caller is where the two accessors run; the rest call them inline.

**Cross-check against the committed bodies.** Fourteen bodies, six wires, five
sessions (2026-10-19 20:52, 2026-10-19 21:06, 2026-10-20 17:02, 2026-10-20 17:19,
2026-10-20 18:38):

| wire | bodies | `local_facet_id` | `local_actor_id_word0` |
| --- | --- | --- | --- |
| `0x9d3` | 1 | `d1a94ccc870660b0` | `bf85314bbc4a951a` |
| `0x9fc` | 8 | `4c0c0ed6478a69da` | `bf85314bbc4a951a` |
| `0x183` | 1 | `e2640b7ce5408036` | `bf85314bbc4a951a` |
| `0x1098` | 1 | `93a3e477cb5fd51e` | `bf85314bbc4a951a` |
| `0x5b2` | 2 | `180f8d4e573697c6` | `bf85314bbc4a951a` |
| `0xa95` | 1 | `180f8d4e573697c6` | `bf85314bbc4a951a` |

field_b is `bf85314bbc4a951a` in 14 of 14, always second. That rules out a nonce,
a sequence number, a timestamp and any per-message payload, and it rules out a
*per-session* identity too: the value is identical across all five sessions,
which it could not be if the server assigned it. field_a is one value per facet -
identical for `0x5b2` and `0xa95` (same facet, same session), identical for
`0x9fc` across four sessions, different from `0x1098` in the same session - which
rules out a heap or arena address (ASLR would move it) and rules out anything
per-message.

**What each field is, and how far the evidence goes.** On the `0x9d3` record the
16-byte actor id in the record header is `1a 95 4a bc 4b 31 85 bf be 37 c3 d8 59
26 18 e0`, i.e. the little-endian bytes of `bf85314bbc4a951a` followed by those of
`e0182659d8c337be`. Those 16 bytes are the local player's actor id, handed to the
client by `ClientAddEntryMsg` (`0xa4`, already `known`, three independent
sources), and field_b is its first `u64` written big-endian. So field_b is named
`local_actor_id_word0` and marked `meaning: known`: it is the front 8 bytes of
the client's own actor id, an identity, never request data.

field_a was left `layout-only` here because the code only showed a base plus an
offset and the bytes only showed stability. The writer of both terms was then
found, and the value turned out to be the facet's own registered local id: see
**The shared head's first u64 is the sending facet's local id** below. It is now
named `local_facet_id` and marked `meaning: known` in every card that carries the
head.

## `0xca4` closes the corpus: a notification map, exact on the byte (2026-11-09)

`EventNotificationComponentClientFacet_SyncNotifications` was the last unnamed type in the
1.365 corpus and the only remaining **server-to-client** one. It is 102 bytes: typed header
`00 01 a4 32` (`a4 32` is a WIDE prefix varint, 50<<6 | 36 = 3236, not `0xa4 0x02`) and a
98-byte body that closes on all of it:

```
16  head, the two u64 BE
 1  prefix-varint count = 0x0a = 10
80  ten elements, each (u32 key, u32 value)
 1  strict boolean tail = 0x01
```

`16 + 1 + 80 + 1 = 98` with no remainder. Both sides agree independently: the writer
`FUN_14319b2a0` is head, then `FUN_143025640` on `+0x28`, then one byte; the reader
`FUN_14319b310` is head, then `FUN_143027250`, then one byte with the `< 2` check.

**The element is a key/value pair, and that is structural rather than sampled.** Three
functions fix it:

- The writer `FUN_143025640` walks a `std::list` and writes **two** `u32 BE` per node -
  `FUN_140876e70` from node `+0x10`, then from `+0x14`.
- The reader `FUN_143027250` reads a prefix-varint count, then per element **exactly two**
  `FUN_14087a3c0` u32 reads, and both sides refuse a count at or above `0x2000001`.
- The map insert `FUN_143029f80` allocates a `0x18`-byte node and stores **only the first**
  u32 at node `+0x10`, hashing it - the second rides along at `+0x14`.

So the first word is the map KEY and the second is its VALUE. Two independent u32s would
produce the same bytes; only the insert separates them.

**The family is a second signal.** `0xca2`
`RequestSendNotificationWithReplacements` uses the same node walk with a u32 key and a
*string* in the value slot, so "key, then one member" is the shape shared across the
EventNotification types while the member's type is per-message. `0xca1` and `0xca7` share
the one-u32 reader `FUN_1426d64f0`; `0xca8` shares the bool codec `FUN_1425a3070`.

**What stays unnamed, and why it must.** All ten keys are absent from the client binary in
both byte orders and absent from the replay corpus, so they are per-session data - a key
for a notification this *account* has, not a client enum the atlas could name. The values
are all small (`0x2b, 6, 1, 0xe2, 0x518, 0x18, 0x10, 0x6b1, 0x17ca, 0x17`), consistent
with a count or a duration but proving neither. The tail flag is `0x01` in the one sample.
One record exists, so no field beyond the container has a second sample behind it; the
layout is complete because both writer and reader account for every byte, and the meanings
are honestly `layout-only`.

**One stated gap.** The client's reader refuses a tail byte at or above 2, but the
vocabulary's `bool_byte` models only the width and the non-zero test, so the generated
codec accepts `0x02` where the client would reject it. The card says so, and a test pins
the codec's actual contract (`event_notification_tail_uses_the_shared_bool_byte_codec`)
rather than silently claiming a strictness the type does not enforce.

The card's `notifications` field also carries `max: 0x2000000`, and that bound comes from
the client's own refusal rather than from an invented constant. It is the first card to
express a bound that wide, which exposed a generator bug: `max` was emitted raw and tripped
`clippy::unreadable_literal` above five digits. `ontology-gen.py` now formats every `max`
through `rust_int_literal`, so the bound prints as `33_554_432`.

## The message-object vtable slots, named the right way round (2026-11-09)

The name-accessor walk gives an object vtable, and that vtable's three interesting slots
were being read backwards in this campaign. The atlas had already settled them on
2026-10-29 for `0xf37` and `0xda2` and the convention is written down there: the MARSHAL
thunk is `0x1414c0730`, whose body is `mov rax,[rdx]; jmp [rax+0x60]`, so

| Slot | What it is |
| --- | --- |
| `+0x58` | **APPLY** - resolves a manager singleton through `FUN_1416bd7c0` and copies the value in. It never touches the stream. |
| `+0x60` | **WRITER** - serializes the object onto the stream, through `stream+0x40` and the write primitives. |
| `+0x68` | **READER** - deserializes the body off the stream, through `FUN_1408787b0` and `FUN_14087af30`. |

The 2026-11-09 batch called `+0x58` the writer and `+0x60` the reader, which is wrong on
both counts: `+0x58` is the apply handler and `+0x60` is the writer. Sixteen cards carried
that inversion and are now corrected, and a scripted audit (`no role word contradicts its
measured slot role`) runs over them so the cards cannot drift back.

**The measured layouts were never affected**, which is why the codecs did not change: every
field order in those cards came from decompiling the `+0x60` function - the writer - and
the `+0x68` reader was decompiled as well and agrees field for field. The mistake was in
the vocabulary, not in the bytes. This is worth stating plainly because it is the kind of
error a sample can never catch: the layout round-trips perfectly either way.

The tell, if a future card needs it: a `+0x58` slot takes **one argument** (the object) and
its body contains no `stream` write; `+0x60` and `+0x68` take `(object, stream)` and
`(object, out, stream)` respectively. Anything else is a different slot.

## The eight remaining small client messages, and the writer five of them share (2026-11-09)

The corpus had fifteen named-but-unread wire types left. Eight of them are small client
settings messages, all C2S, all 16 to 18 body bytes, and all eight are now cards. Five of
them are the SAME shape, and that is the finding:

```
0x101a SpectatedPlayerComponentServerFacet_SetIsPublic
0x101d ChatComponentServerFacet_SetProfanityFilterEnabled
0x10b0 TraversalComponentServerFacet_SyncIsAutoTraversalEnabled
0x187c MountComponentServerFacet_OnMountDashToggleChanged
0x187f MountComponentServerFacet_OnMountSlowWalkChanged
```

All five point at writer `FUN_1425a3070`, which is two calls: `FUN_1414dbca0()` for the
shared head, then one raw byte from object `+0x20` written as a strict non-zero test.
Its reader `FUN_1425a30b0` reads one byte and **refuses anything at or above 2**.
So "boolean" here is a codec fact from the client's own code, not a guess at a 0/1
sample - which matters, because all five captures hold `0x00` and a sample alone could
never have told a bool from a small count.

The other three differ, each in a way its own writer states:

- **`0x143d` OnAckLevelInfoChanged** shares `0xf7f`'s writer `FUN_142746100` - head then
  one raw byte - and carries `0x01`. Two unrelated message types on one byte-tail writer
  is a second signal for the 17-byte width.
- **`0x102e` RequestStreamerModeDataSync** writes TWO raw bytes in one stream call with
  the length as a literal argument, so the payload is one `bytes(2)` run. Two bools would
  produce identical bytes; only the codec separates the readings.
- **`0x102f` SendAvailableTitlesToClient** is the head alone. Its writer slot resolves to
  a shared optional wrapper rather than a plain pair, so its width rests on the capture -
  but it is the social title REQUEST, and `0x1033` ReceiveAvailableTitles on the same
  facet `ce81136a2b7ad33e` is the answer, which the atlas had already decoded.

**Three cross-bus checks fell out of this batch**, and they are the reason the batch was
worth doing as a batch rather than one at a time: `0x102e`, `0x102f` and `0x1033` all
carry `ce81136a2b7ad33e` (one social facet); `0x143d` and `0xf7f` both carry
`9e921a154971f6b7` (one player facet); `0x187c` and `0x187f` both carry
`16009918b041c1f9` and are byte-identical apart from their type id.

## `0xf7f` is the head plus one byte, and the reader says so (2026-11-09)

`PlayerComponentServerFacet_OnCullLimitPctChangeRequest`, wire `0xf7f`, C2S. One record,
45 bytes, body **17**: the shared head, then a single `0x64`. The vtable is `0x14851cdd8`
(name accessor `FUN_146576500`, reader `+0x60` = `FUN_142746100`), and the reader is
unusually cooperative - it is exactly two calls, `FUN_1414dbca0()` for the head and one
`FUN_140876e10` write of the byte at object `+0x20`. No count, no string, no second field.

That matters because the sample alone could not settle the reading: the value is 100,
which is the maximum of a percentage and also a plausible raw count. The single-byte
width comes from the reader, and the name carries `Pct`, so percent is the reading -
but the card still marks the field `layout-only`, because one captured value cannot
falsify a percent interpretation, only support it.

## `0x66b` is `0x1067`'s other half, and the two name one facet (2026-11-09)

`VoiceChatComponentServerFacet_RegisterVoiceChatService`, wire `0x66b`, type index 1643,
direction C2S. One record, 44 bytes, body **16** - the shared head and nothing else,
the same head-only shape `0x1098` has, so a bare signal is an established form in this
protocol rather than a truncation.

The measured relation is the point. The body's first u64 is
`d8 c9 c8 af 5e 7a 35 3c`, byte for byte the value the server's `0x1067`
`OnVoiceChatServiceRegistered` carries as its `local_facet_id`. Opposite directions,
two wire types, one facet id: the two records are the two ends of one handshake, and
the capture sends `0x66b` at seq `0x64`, immediately before `0x1067` at `0x65`.

**Codec note, recorded because it matters.** The object vtable is `0x1482e2ab0`
(name accessor `FUN_143f297b0`), but its `+0x58` and `+0x60` slots resolve to a per-type
registration hook and a shared optional wrapper, not to a plain marshal/unmarshal pair,
so the codec was not read from the vtable. The card is emitted anyway, and that is
honest here only because the body is a fixed 16-byte head whose two members are already
named and measured: there is no interior for a wrong codec to hide in. A body with
fields would have needed the reader.

## `0x635` is a delta-encoded input container, and only the container is closed (2026-11-09)

`ActionListComponentServerFacet_ReceiveInputFromClient`, wire `0x635`, type index 1589,
direction C2S. It is the only repeatedly-sent unnamed type in the corpus - five records
at seqs `0x6e`..`0x72` - and it is the client's **input stream**: the atlas already
decoded the movement block inside this wire type on channel 1
(`the_movement_block_is_pitch_yaw_x_y_20261018`, 197810 samples: four big-endian
float32 for camera pitch, camera yaw, world x, world y). So the server must parse this,
and it is the first C2S type whose container is now named.

**Application evidence: unknown (2026-12-19).** This input does not acknowledge
a particular player update. See the [channel and direction check for L19/L21](../docs/state-application.md)
for full client hashes, measurement windows and the unconfirmed application hypothesis.

**The container is exact on all five records.** Object vtable `0x14838bb08`, resolved
by the name-accessor walk: `+0x08` is `FUN_144868ba0` (returns the name string), writer
`+0x58` = `FUN_144868a90`, reader `+0x60` = `FUN_144868ac0`. The reader is
`FUN_1414dbca0` for the shared head, then `FUN_144869020` → `FUN_142a28f30` → per-element
`FUN_142a26320`. Body-relative:

```
shared head                    16 B   0x00  (local_facet_id, local_actor_id_word0)
reference-state block          29 B   0x10  (byte 0x11 is 01 only in the first record)
frame flag                      1 B   0x2d  (0x01 in all five)
frame count                     1 B   0x2e  (01, 02, 03, 04, 05 in seq order)
presence mask                   3 B   0x2f  (01 00 00 in all five)
input frames          15 * count B   0x32  (ends the body, zero remainder)
```

`16 + 29 + 1 + 1 + 3 + 15*count` equals 65, 80, 95, 110 and 125 **exactly** in all
five. A wrong stride would leave a remainder, so the stride is measured and not fitted.

**Why the frames stay opaque, and why the card is refused.** `FUN_142a26340` is a
**delta encoder**: it compares every field against a reference object and sets one bit
in a 3-byte mask (written back at the end through stream `+0x28` seek and `+0x40` write
of length 3) only for the fields that differ. That is why frames 2..N are mostly
`80 80 80 80 03` - the unchanged fields the encoder suppressed. The capture shows the
frames descending and wrapping: the 5-frame record holds ids `5,4,3,2,1` and the
1-frame record holds only `1`, so every later record repeats all prior frames plus one
new one. The closed Atlas vocabulary has no counted fixed-run member, and each of its
three substitutes would be a lie here: `bytes(15*k)` drops the delta semantics, 15
named scalars invent meanings the capture does not carry, and a `nested(...)` frame card
would have to name the reference baseline, which has not been read. The gate therefore
refuses the card with `opaque fields: input_frames`, which is the honest state: a Rust
codec that parsed this container and left the frames opaque could not extract the
pitch, yaw, x and y the server actually needs.

**What is still missing.** The reference baseline the delta is taken against. Until it
is read - live unmarshal, or the element reader walked field by field - `0x635` cannot
be an emittable codec, and the server cannot decode client input. That is the single
next blocker for movement authority.

## The channel-1 movement block is read-only measured, while the delta frames stay opaque (2026-12-19)

This updates the container-only state above. Two body regions are now named; the five-record
1.460 delta container and its frames stay as described above.

**Container (measured).** Every channel-1 record carries
`[u32 BE crc32][u32 BE len][16-byte target][00 01][prefix-varint type][body]`: `len` bounds
everything after the eight-byte header exactly, `crc32` is zlib/IEEE CRC-32 over it, `target`
is the local actor GUID (`1a954abc4b3185bfbe37c3d8592618e0` in the lab fixtures and the run-F
heads), the type varint is two bytes `b5 18` = 1589 = `0x635`, and the body starts at payload
offset 28. The new read-only Rust parser validates all four fields fail-closed before reading
the body.

**Movement block (measured on the 2026-10-14/18 lab captures and on the full 1.460
python-stream payloads; the four field meanings are measured, while a live 1.460 moving capture
and application remain partial).** The body is variable-length, so the block is located by the
unique f32 BE marker `0.05` (`3d 4c cc cd`), not by a fixed offset: measured at body offset 91
in the dominant 311-byte payload and 93 in a 313-byte payload, and 0 of 213,202 lab records
carried more than one marker. In the same installed 1.460 build
(`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`),
`.azoth/logs/runs/run-20261203-python-raw/python-stream.jsonl` holds 2,069 channel-1 `0x635`
records: 337 markerless pre-load, 1,732 single-marker, 0 with more than one marker. Four
big-endian f32 follow: `+4` camera yaw in radians (measured from +Y; forward is
`(-sin(yaw), cos(yaw))`), `+8` camera pitch in radians (recorded, not used for planar movement),
`+12` world x, `+16` world y. The real `LOADED_311` fixture carries yaw -2.9299 rad (-167.87
deg) at +4 and pitch -0.0122 rad (-0.70 deg) at +8; `services/world/tests/test_alc.py` and
`alc.py::MovementState.camera_yaw/camera_pitch` pin that order (the 2026-10-18
`the_movement_block_is_pitch_yaw_x_y_20261018` prose that labels +4 pitch/+8 yaw contradicted
its own measured ranges and the fixture; corrected 2026-12-19 in
`research/atlas/client-functions.json`). The named fields end at `marker + 20`. Bytes
`marker + 20..+28` are an unnamed variable trailer, **not two measured-zero f32**: the 1.460
payloads carry values such as `2bc1030000000101`, `2c1c030000000101` and
`2bd3030000000101`. `MOVEMENT_BLOCK_SIZE = 28` is kept only as the conservative cut bound
matching `alc.py` (a body cut at 20..27 still fails closed as `TruncatedMovementBlock`); only
the four floats at +4/+8/+12/+16 are named or exposed. A body with no marker is the idle/pre-load
form and yields no movement sample.

**Buffer (measured, 20 Hz, newest first).** Starting at `marker + 12` are `(x, y)` pairs: the
first is the newest sample or the spawn anchor; up to five entries total (newest plus up to four
older) are found by scanning `[prev + 50, prev + 128)` bytes for a finite plausible pair
(`0 <= coord <= 65536`) within 20 wire units of the previous entry. The 1.460 python-stream
measured strides span 51..122 bytes (dominant 80..88): e.g. payload 488 B/body 460/marker 112
has samples at body offsets 124, 205, 285, 365, 445 (strides 81/80/80/80), and payload 521
B/body 493/marker 117 has samples at 129, 217, 304, 391, 478 (strides 88/87/87/87); a few 421-428
B records reach 115-122. The earlier `[prev + 50, prev + 80)` window missed those moving
samples. Equal consecutive pairs are accepted: the stationary 351/353 B forms at marker 91
repeat the same `(x, y)` pair in up to five frames at 51..53-byte strides, so `samples > 1` is
not motion. Each further entry is `[f32 BE x][f32 BE y]` followed by a variable delta trailer,
not a fixed 63..64-byte stride. The loaded 1.460 form is one anchor entry: payload 311 B, body
283, marker 91 (1,424 of 2,069 records; newest 9341.410/2783.580, yaw -0.7456, pitch -0.2923);
the moving surface ranges 353..556 B; the 400-556 B range includes bodies with 3, 4 or 5
samples (e.g. 488 B and 521 B carry five; other 407/410/421/428/449/454 B forms carry three or
four), and the 351/353 B forms carry five identical samples at the anchor (51-53 B strides). The
2026-10-18 accessor validation (600/600
entries within 0.5 u over 120 messages during a 23 u walk) measured the 1.400-era capture, and
`wire = accessor + (-2.2002, +3.3777)` is partial for 1.460 until re-polled; the server stays
in the wire frame. Note: `services/world/src/azoth_world/javelin/alc.py` is the frozen reference
and still scans `[prev + 50, prev + 80)` and comments marker+20/+24 as zero f32;
`everfall-wire` is the updated measurement and `services/world` is not edited here.

**1.460 run F, F1b and the remaining partial edge.** Installed build
`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`, evidence
`.azoth/logs/runs/run-20261219-journal-F/netd.log`: 7,197 channel-1 records (7,193 flags 0x20,
4 flags 0x08), payload lengths 94..154 B only: 94 (148), 109 (1), 119 (1), 121 (7019), 124 (1),
139 (1), 154 (26); only 16-byte heads were kept per record. Run F1b
(`.azoth/logs/runs/run-20261219-f1b-movement/`) shows 119/121 B payloads with bodies 91/93 and
markers 63/65, one sample each, with `malformed=0`; the earlier statement that "the 121 B body
is assumed no-marker" is withdrawn: both 119 and 121 B carry a marker and one anchor sample.
`everfall_wire::parse_action_list_input` is read-only: it validates the container, returns the
movement block/buffer when present with the widened `[cursor + 50, cursor + 128)` window, and
keeps the rest of the body opaque with id `msg.action-list-receive-input-from-client.body`; it
emits nothing and changes no authoritative behaviour. F1c in `everfall-netd` adds first-time
payload hex per `(payload_len, marker_offset, samples)` shape (1024-byte bound, at most 128
shapes with an omitted counter) and `EVERFALL_INPUT_VERBOSE=1` per-record short lines; its
`InputState` moving compares the current position with ~20 records earlier (~1 s at 20 Hz),
enters after 3 consecutive windows with net displacement >= 3.0 u, exits after 10 low-net
records (~0.5 s) at <= 1.5 u, resets on a >20 u teleport, and is not driven by `samples > 1`;
no live run was made for F1c (run A1 below is the later live verbose run). The delta frames
above stay opaque, so this card remains `candidate` / `layout`.

**1.460 run A1, 2026-12-19.** Evidence `.azoth/logs/runs/run-20261219-f1e-variants/`: installed
build `30fe6461...`, private DTLS-patched copy `97f17df3...` (not stock), `everfall-netd` SHA-256
`26D857C6CB797B8A0897AB529C7B9FCBFF0E6E66F2C4B33D3391CDCEA40DE445` with args
`9000 1a954abc4b3185bfbe37c3d8592618e0` (no catalog) and `EVERFALL_INPUT_VERBOSE=1`, in a clean
environment (BG3 closed, foreground `New World`, no XInput contamination). With the four record-1
stream variants `0x98/0x9a/0x9c/0x9e` rotating at 4 Hz, channel-1 `0x635` settles at rest on the
loaded form **311 B** (`body=283`, `marker=91`, `samples=1`, x=9341.4336 y=2790.1025) at
20:47:48.056Z, ~11.6 s after InGame, without input. A clean 4.5 s W hold (20:48:58.7–20:49:03.2)
yields moving forms **401–409 B** (`body=373..381`, `marker=101`, `samples=5`, 94 verbose
`moving` lines, 0 malformed; first `len=409 body=381 marker=101 samples=5 x=9343.0186 y=2786.8442`
at 20:48:59.488Z), braking **351/341 B** (`marker=91`, `samples=5/4`), and post-W idle
`len=351 body=323 marker=91 samples=5`; position moves from `(9341.4336, 2790.1025)` to
`(9351.5010, 2769.4297)`, **22.9939 u** net. This confirms that the widened `[cursor + 50, cursor + 128)`
window and the measured strides read the live 1.460 moving frames, and it withdraws the pending
"400+ B moving payload under W" gap. Still partial: a live F1c full 121 B body hex, the 1.460
accessor/frame-offset check, and the delta reference baseline; server-side position authority is
not yet validated.

## `0x16a0` is measured as far as its nested service types, and stops there (2026-11-09)

`InventoriesComponentClientFacet_OnQueryInventories`. Two committed records, 113- and
40912-byte bodies. Object vtable `0x148200868` (name accessor `FUN_1435f1a70`,
writer `FUN_1435f17f0`, reader `FUN_1435f18d0`). Client build `30fe6461...`.

**The shape, from the reader, is unambiguous** - `FUN_1435f18d0` calls
`FUN_141726580` once for the whole body after the shared head, and that function is
an explicit list:

```
shared head                                        16 B
optional(RequestContext)  presence byte, then      1 + n
    prefix-varint type index = 5828 (0x16c4)
    16 raw bytes
u32 BE
string
prefix-varint count + N × 0xa0 inventory elements
    each element (inner stride 0x90):
        u32 BE · string · string
        optional(<service>) · optional(<service>)
string
```

**Where it stops.** The nested `RequestContext` and the two optional service
objects inside each element are **Javelin service types with their own buses**,
not plain record codecs. `FUN_1461684f0` writes a type index and a 16-byte identity
and then hands the object to its own vtable; the three candidate record functions
I walked (`0x1416f9540`, `0x1416f8740`, `0x1416f8140`) all turn out to be
per-type registration lambdas, and the object vtable at `0x148044a90` carries no
plain marshal/unmarshal pair. Resolving those bodies needs a live unmarshal or
walking each type's record separately - a separate task, not this one.

**So the card models no emittable fields, deliberately.** `protocols` states the
rule plainly: *"If the row says unknown, the Python lab may keep emitting the old
blob. Rust may not encode that message."* A Rust codec here would have to drop ~60
bytes at the head of a 40 KB body and still claim to have parsed it - the same
class of mistake as the old `0x18a6` card, which modelled 35 bytes of a 36-byte
body and called the leftover unexplained. The card is therefore `field-less`:
it is neither emitted nor refused, and `lambda_layout` style modelling would have
been worse than nothing.

**Measured content, for orientation only.** The 40912-byte body holds **428**
occurrences of `isCollected`, **237** of `SkinCollection` and **857** of
`Gnew-world|`; entries read like `<item id>...SkinCollection...isCollected`. The
113-byte body holds `ItemPool` with a length byte of 8 at body offset 78. That is
the texture of inventory item data, and it is recorded because it says the vector
is per-item - not because it names a field.

## `0x1033` is two title-id vectors, and the small one is a subset of the big one (2026-11-09)

`SocialComponentClientFacet_ReceiveAvailableTitles`. Body 494 bytes: the shared
head, then **two** prefix-counted `u32` BE vectors - **109** ids, then **10**.
Codec pair from object vtable `0x1482d8670` (name accessor `FUN_143eb0b60`,
writer `FUN_143eb0850`, reader `FUN_143eb0950`). Client build `30fe6461...`;
record `0x62_T0x1033_R.bin`.

`16 + (1 + 109*4) + (1 + 10*4) = 494` - the whole body, nothing over. Both count
bytes are single-byte prefix varints (`0x6d` = 109 at body `0x10`, `0x0a` = 10 at
body `0x1c5`).

**The vector reader is generic and visible.** `FUN_14293d640` computes the count as
`(end - begin) >> 2`, writes it with `FUN_140877b10`, then loops each element
through `FUN_140876e70` - the same `u32` BE primitive the atlas pinned for the
Territory roster vectors. So the codec has a second independent signal; it is not
inferred from this one sample.

**The measured relation, and why it stops there.** The ten values are a **strict
subset** of the hundred and nine - all ten occur in the first vector, but in a
different order (positions 3, 0, 4, 1, 2, 18, 83, 92, 63, 104). A subset written
out of order is a *selection*, not a parallel list, and that is the whole basis for
naming the second vector `title_selection_ids`.

What the selection *means* - held now, unlocked, displayed - is **not measured**,
and the card does not claim it. The client's own member names live in
runtime-built descriptors (`reverse/AGENTS.md`: "Presence layouts on 1.460 need
live unmarshal"), and this session did not do that. The bus strings in the
binary (`RequestAvailableTitles`, `RequestSetTitle`, `GetActiveTitleId`,
`eTitleType_Character`, `titleMale`, `predecessorIds`) describe the Social
component's UI vocabulary and a title's own *data* fields - they are not this
message's two vector members, and using them would have been pasting a
neighbouring byte string in place of a name.

**The ids are per-account data.** Searches for three of them in `.rdata` return
zero hits in both byte orders, so they are not constant tables in the binary;
they come from the server.

## `0x1067` hands the client its Vivox credentials, and the field order was wrong (2026-11-09)

`VoiceChatComponentClientFacet_OnVoiceChatServiceRegistered`. The body is 82 bytes:
the shared head, then **three** prefix-counted ASCII strings, then **one byte**.
Codec pair from object vtable `0x1482e38e0` (name accessor `FUN_143f2c280`,
writer `FUN_143f2be50`, reader `FUN_143f2be80`). Client build `30fe6461...`;
record `0x65_T0x1067_R.bin`.

| # | offset | value | what it is |
| --- | --- | --- | --- |
| 1 | `0x10` | `https://nwxp.www.vivox.com/api2/` | Vivox API server |
| 2 | `0x31` | `amazon9050-ne83` | login token |
| 3 | `0x41` | `@nwxp.vivox.com` | **realm** |
| 4 | `0x51` | `00` | one bool byte |

`16 + (1+32) + (1+15) + (1+15) + 1 = 82`, which is the whole body and leaves
nothing over. These are plain ASCII, so unlike an `Opaque` run they can be
asserted as *values* in the test, not merely as widths.

**The correction.** A reading in circulation had this as `api-server`,
`achannel` (the realm string), `send-uri` (the empty value). Two things wrong:

- `@nwxp.vivox.com` is the **realm**, and it is the **third** string. The reader
  calls `FUN_140876f20` three times - from object `+0x78`, then `+0x50`, then
  `+0x28` - and the writer independently routes the `+0x28` member to the third
  stack block via `FUN_1402b0720`. Both sides agree the realm is last.
- The trailing empty value is **not a string at all**. The reader's fourth step
  is a single raw byte (`object +0x20` tested against zero, written through the
  stream raw slot `+0x40`) and the writer passes the same byte as the fifth
  argument to `FUN_143f67570`. There are three string calls, not four.

**Where the names come from.** `research/docs/CLIENT_CONTRACT.md` already
documents the live wording: `Login .amazon9050-ne28.<characterId>+B.` and
`SIP sip:confctl-d-amazon9050-ne28.<grid>@nwxp0euc1.vivox.com`. The captured
token's `amazon9050-` prefix and the realm's `@<domain>` role both line up with
that, which is the second signal for both names. The captured token lacks the
character id the live form appends, so the card says *token*, not *login string*.

**Named only as far as measured.** `service_flag` is `layout-only`: one byte, value
`0`, and the reader hands it to a state setter. Calling it "voice enabled" would
be a guess wearing a name, so the card does not.

## `0x1b88` is one empty broadcast repeated 23 times - and the count matches the dispatch failures (2026-11-09)

`GlobalStorageComponentClientFacet_ReceiveStorageSearchItems`. The corpus holds 23
records of this wire and **all 23 are byte-identical**. Client build
`30fe6461...`; codec pair from object vtable `0x1481385c0` (name accessor
`FUN_142cd2140` -> `GlobalStorageComponentClientFacet_ReceiveStorageSearchItems`,
writer `FUN_142cd1e00`, reader `FUN_142cd1f00`).

**The reader's shape fixes the width, and the arithmetic lands exactly.** In wire
order: the shared head (16), one raw 16-byte transfer into object `+0x60`, then
`FUN_140877b10` writing a prefix-varint count, the element loop over a vector at
`+0x38..+0x40` with stride `0x18`, then a `u32` BE at `+0x34`, then one raw byte
from `+0x30`. With **count 0** that is `1 + 0 + 4 + 1 = 6` bytes, so the body is
`16 + 16 + 6 = 38` - which is the measured width exactly. Every tail byte is zero
because the list is empty, not because the layout is unknown.

**A cross-direction confirmation.** The head's first `u64` is
`0xe2640b7ce5408036`, and the atlas had already pinned that value as the
global-storage facet from the **client-to-server** `0x183` record. The two
directions naming the same component is the strongest available check that this
head field is per-component identity and not payload.

**The thing worth acting on.** `client-functions.json` records that in run
`exitval-194552` the client logged **23** `facet target ID couldn't be found`
errors for `GlobalStorageComponentClientFacet_ReceiveStorageSearchItems`
(wire 7048). The capture carries **exactly 23** records of this wire. This message
also carries a 16-byte id that is **all zero** in every sample - and a zero target
id cannot dispatch anywhere. Same count, same wire, zero target.

That is a correlation, not a cause: the lab's 23 errors could be the 23 repeats
failing for some other reason. But it is the first concrete candidate for why the
lab's own replay produces facet-target errors on a wire the real capture also
sends, and it is stated as a candidate in the card's evidence block.

**Not modelled:** the `0x18`-byte element layout a non-empty list would use. No
sample has ever carried one, so there is nothing to measure and the card carries
the empty tail as a fixed six-byte run rather than inventing a vector.

## The time facet's two syncs, `0x1096` and `0x1097`, decoded from the reader (2026-11-09)

Both are messages of ONE component, so both carry `93a3e477cb5fd51e` in the head's
first u64 - the same id `0x1098` carries. That is the per-component identity rule
again, and here it is checkable inside a single session. Client build
`30fe6461...`; records `0x75_T0x1096_R.bin` (80 B) and `0x76_T0x1097_R.bin` (24 B)
at adjacent seqs.

**Codec pairs.** Two object vtables, each resolved by the name-accessor walk
(the `+0x08` slot must `lea` the exact `re message-names` string):

| wire | object vtable | name accessor | writer | reader |
| --- | --- | --- | --- | --- |
| `0x1096` | `0x1482fff88` | `0x144073090` | `FUN_144072f10` | `FUN_144072fc0` |
| `0x1097` | `0x1482feed8` | `0x14406f530` | `FUN_14406f4b0` | `FUN_1426d64f0` |

**`0x1097` is head + one `u32`.** Its reader is five instructions: the shared head,
then object `+0x20` through the generic `u32` BE primitive `FUN_140876e70`. Nothing
else. 16 + 4 = 20 body bytes, and the 24-byte record is that plus the typed
header. Worth flagging: **this is the same reader the atlas already recorded for
`0xad4 RequestRoster` and `0xad3 RequestSignupCount`** - one codec slot serving
three unrelated messages is an independent check that "head + `u32`" is the
layout and not a coincidence of this record.

**`0x1096` is fourteen fields, read from the code, not fitted to the sample.**
`FUN_144072fc0` is head + one call to `FUN_1469e75e0`, and that function is an
explicit fourteen-call list with no loop and no count: three `f32` BE, six `u32`
BE, one `u64` BE through the split writer `FUN_140877280`, then four `f32` BE. The
writer `FUN_144072f10` copies object `+0x20..+0x60` in the same order. Decoded with
that order the fields consume **60 of the 60 bytes** after the head and leave none,
which is what makes the layout read rather than chosen.

What the values are, and where naming stops:

| field | value | the measurement |
| --- | --- | --- |
| `horizon_angle` | `6.0` | round number, opens the block |
| `scale_a` | `-1.0` | the only negative in the body |
| `scale_b` | `~0.000469` | ≈ 1/2131.33, the only non-round leading value |
| `day_length_seconds` | `21300` | 5 h 55 min |
| `day_switch_seconds` | `65100` | 18 h 05 min |
| `seconds_per_hour` | `3600` | one hour |
| `half_hour_seconds` | `1800` | `3600 / 2` |
| `phase_rise_*` | `1/6`, twice | byte-identical pair |
| `phase_set_*` | `5/6`, twice | byte-identical pair |

`21300 + 65100 = 86400` **exactly**. That sum is the whole argument for the
calendar reading: one day split into two spans that add up to a day, with an hour
and a half-hour sitting between them and two phase fractions bracketing the pair.
It is arithmetic on this one body, needing no external symbol - and it is exactly
as far as the naming goes. The two fields named `seconds_per_hour` and
`half_hour_seconds` are named for **what the value is**, never for a client
struct member that was not read.

**And one worry that the data killed.** `day_phase_index` is `0` here, and `0x1097`
reports `2` in the same session, so those two are NOT the same quantity under two
names. Worth recording because the tempting reading - "`0x1096` carries the day
phase too" - is false, and the two messages only look alike.

**Why this pair matters operationally.** The lab calls these two its "input
response": it replays them as the reply to the client's channel-1 stream, and both
refresh the client's InGame activity clock (they are not singletons, so the typed
dispatcher stamps the clock on them). The measured 27 s disconnect came from the
emitters gating on a drained replay, so the pair is the keep-alive, not decoration.
Rust now has a codec for both for the first time.

## `0x8e6` is the answer to `0x9fc`, and it echoes the request's trailing id (2026-11-09)

The Contracts family is the one genuinely request/response pair in the inventory,
and this is its response side, now decoded end to end. Client build
`30fe6461...`; record `0x43_T0x8e6_R.bin`, 42 bytes at seq `0x43`.

**Codec pair.** The object vtable at `0x148149648` carries its `+0x08` slot as
`FUN_142da49d0` = `lea rax,[0x1481496b8]; ret`, which returns the string
`ContractsComponentClientFacet_OnLookupContractsByParticipant`; the walk that
accepts a vtable only when its name accessor equals the `re message-names` string
is the same calibration used for the Territory batch. Writer `FUN_142da45e0`,
reader `FUN_142da4680`, and both read exactly three runs:

| offset | width | what |
| --- | --- | --- |
| `0x00` | 16 B | shared head (`FUN_1414dbca0`) |
| `0x10` | 16 B | raw run at object `+0x90` (stream slot `+0x40`, length `0x10`) |
| `0x20` | 6 B | the trailing block, all zero in the one sample |

16 + 16 + 6 = 38 body bytes, and the record's 42 bytes are those plus the 4-byte
typed header. Nothing is left over.

**The correlation, measured.** The 16 bytes at `0x10` are
`e1634370307b4d06a72fd9df005cd942`, and that **exact** value is the *trailing*
field of the client's own `0x9fc` request at seq `0x3b` — the request that names
this operation. A scan of all 177 records (138 R) finds that value in those two
records and nowhere else. The two messages also carry the same `local_facet_id`,
`4c0c0ed6478a69da`. So the answer is addressed to the same contracts facet the
request came from, and it carries an id the request supplied. The card keeps the
field `layout-only`: "the request's id" is measured, but whether it names the
looked-up participant or the caller is not, and no capture distinguishes them.

**The answer is empty.** The trailing block is six zero bytes, and it is the only
site a contract payload could occupy, so the captured reply returns no contracts.
What a non-empty reply looks like is unmeasured; the internal split of the six
bytes is left as a fixed run rather than a guessed `count + elements`.

**The sibling caller.** `FUN_142da4680` has one other caller of its 6-byte codec,
`FUN_142da18c0`, which reads the identical head + 16-byte run + trailing block
against a different object offset (`+0x30` vs the same `+0x30`). Two messages
sharing one codec shape is a second signal that the three-run layout is the
message, not this one record.

## The head and the tail are both corpus-wide, and `0x18a6` was hiding behind them (2026-11-09)

The head had been proven on six C2S wires carrying 14 committed bodies. Scanned
across the whole replay instead, it is the majority head on the **server-to-client**
side too, and it settles the one field the `0x18a6` card had carried as
`opaque`. Client build `30fe6461...`; measurement over all **138 R records** in
`services/world/replay/messages-redacted.txt`.

**The head: 36 of 138 R records, 10 wire types, one actor u64.** Body
`[8..16]` is `bf85314bbc4a951a` in exactly 36 records, and in no record of any
other type:

| wire | records | `local_facet_id` | component |
| --- | --- | --- | --- |
| `0x8e6` | 1 | `4c0c0ed6478a69da` | contracts |
| `0xca4` | 1 | `a0b45ffbd9b3264b` | — |
| `0x1033` | 1 | `ce81136a2b7ad33e` | social |
| `0x1067` | 1 | `d8c9c8af5e7a353c` | voice chat |
| `0x1096` | 1 | `93a3e477cb5fd51e` | time (`SyncTimeChange`) |
| `0x1097` | 1 | `93a3e477cb5fd51e` | time (`SyncDayPhase`) |
| `0x136a` | 1 | `4d6b64a4c7da53fa` | — |
| `0x16a0` | 2 | `69ceaf9f28443d0d` | inventories |
| `0x18a6` | 4 | `f8cbed57c68b18f4` | grid tracking |
| `0x1b88` | 23 | `e2640b7ce5408036` | global storage |

That table is the per-component proof the C2S sample could only suggest: **nine
localhost ids across ten wires, and the two time messages share one** — one
component, one local id, however many of its messages cross the wire. Note
`0xe2640b7ce5408036`, which the `0x183` card had already pinned as the
global-storage facet's id from a C2S record: the two directions agree.

**What this corrects.** `msg.grid-tracking-update-phasing` had modelled its
first 16 bytes as one `opaque(actor_id)`-style run named
`unresolved_id_at_0x04` and called it a GUID. It is two known `u64be`, and
the first one is not anonymous at all: it is the id of the very facet the
decompile names as the sender, `GridTrackingComponentClientFacet`. The
"unresolved" id was the most-named structure in the inventory.

**The tail: 6 of 138 R records, 2 wire types, and it stops after the tag.**
The 8-byte `9cfa5861781469f2` appears in exactly six records — four `0x18a6`
and two `0x663` — always preceded by `01010000` and followed by
`650300000000`. After that tag the two families diverge:

| wire | after `65 03 00 00 00 00` | field |
| --- | --- | --- |
| `0x18a6` | `02` then the counter | own discriminator, own counter |
| `0x663` | `01 01 01 00` then `000000c17f9be48f` | its trailing flags, its dedup key |

So the shared envelope is exactly `flags | nonce | tag`, eleven bytes short
of what the old `0x18a6` card modelled: it had absorbed the level-info tail
into the shared tail and had one byte left over. The card's arithmetic
`16+4+8+6+1 = 35` against a 36-byte body was the tell — the missing byte is
`0x18a6`'s own `02` discriminator, which the level-info record answers with
`01`. `0x18a6` is now codegen-ready and round-trips all four records.

## The shared head's first u64 is the sending facet's local id (2026-11-01)

This closes the recipe the section above left open ("find the writer of
`[[GDE+8]+8]` and of `[GDE+0x10]`, or the facet registration that stamps them, and
see what it calls them"). Both were found, and the client names the value itself.
Client build `30fe6461...`. Layout is untouched: the field is still `u64be` at
body offset `0x00`, eight bytes, object slot `msg+0x08`.

**The two terms have writers, and one of them is an id dispenser.**
`FUN_1416c1c40(facet)` is `*[*[facet+8]+8] + *[facet+0x10]`, and both slots are
written by one function, `FUN_141464890(facet, object)`:

| slot | written with | what that is |
| --- | --- | --- |
| `facet+0x10` | `FUN_14144a9f0(0x14a3105c0)` | the next id from a global dispenser: a cursor at `+0x9a0`, an id array at `+0x9b0`, refilled by `func_0x0001414a0d70` when the block is spent |
| `facet+0x08` | `FUN_1417db510(serverGdeRef)` | the object the GDE's own server-GDE reference resolves to, i.e. `*(serverGdeRef+8)` or the result of resolving its id at `+0x20` through `FUN_1416af8e0`; `0` when the reference has no live target |

`FUN_141464890` has one caller, `FUN_14167c760` - the ClientGDE attach -
which also sets `facet+0x78 = context`, `facet+0x60 = entity`, `+0x40/+0x48`
and `+0x58` from the server-GDE reference, then stores the GDE back-pointer in
the facet (`*(facet+8) = gde`). So `[facet+0x10]` is stamped per facet at attach
and `*[*[facet+8]+8]` is a base read off the resolved server-GDE object; the
accessor returns `0` when that base object is absent.

**The value is the facet's registry key, so the client itself names it.**
`FUN_14167c760` then calls `FUN_14167c560(facet)`, which is the facet
registration:

1. it computes `key = FUN_1416c1c40(facet)` and skips everything when the key is
   `0`;
2. it looks the key up in the facet map at `context+0x148` (find `FUN_1417db3d0`)
   and stores `{ key, facet }` in the parallel slot array at `context+0x1b0`
   (stride `0x10`) when the key is new;
3. when the key was **already taken** it logs `facetCount`,
   `existingFacetName`, `collidingLocalId`, `collidingFacetName` and the message
   **"We got a collision on facets IDs, RMIs may fail to be delivered to this
   facet."**

The same map is torn down by `FUN_1417b59d0(context, &key)`, which logs `facetId`
with **"Failed to unregister the facet."**; its sibling on the same object is the
entity map at `+0x280` with `entityId` / `entityCount` / "Failed to unregister
entity.", which is how we know the first one is the *facet* map rather than a
field-name guess. This is the same registry the RMI dispatcher reads: the
previous entries here document `FUN_1416bcba0` indexing `registry+0x1b0` with
"object pointer at `+8`" - which is exactly the `{ key, ptr }` pair written here -
and the dispatch failure line is `RMIDispatch: The facet target ID couldn't be
found {targetLocalId: ...}`.

**So the chain closes end to end.** `field_a` is the id the sending facet
registers itself under in the context's facet map (`facetId`), the id the
dispatcher looks up as `targetLocalId`, and the first 8 bytes of the 16-byte
target a reply must carry. The live 2026-10-13 walk of that registry is the
byte-level corroboration: `93a3e477cb5fd51e` was one of the four local ids
registered for `TimeComponentClientFacet`, and it is the `field_a` of the
`0x1098` body; a reply addressed to it dispatched 642/642 (`levers.md`).

**What the per-facet observation rules out, and what it does not.** One value
per facet, not per message and not per session (the table above: `0x5b2` and
`0xa95` share `180f8d4e573697c6`, `0x9fc` keeps `4c0c0ed6478a69da` across four
sessions while every other facet in those same sessions holds a different
value) rules out a nonce, a
sequence number, a timestamp, a per-message parameter, a per-session id and any
heap or arena address. On its own it does **not** separate a per-instance id from
a per-*type* id - the fixtures hold one instance per facet type - and it says
nothing about where the value is stamped. The code is what separates them: the id
is handed out by a dispenser per attach, registered against the facet object, and
a duplicate is treated as an error that breaks RMI delivery, which is only
coherent for per-instance identity.

**What is still unnamed.** The base term `*[*[facet+8]+8]` is a `u64` read off the
object the server-GDE reference resolves to; its own writer is not named, and no
observed body distinguishes it from a constant offset. The *sum* is named and
registered, so the field's meaning does not depend on that slot being named - but
anyone re-deriving the value must not read `[facet+0x10]` alone as the id.

## Next meaning to earn

The handler is settled. `FUN_146455ec0` on build `30fe6461…` is the client's
`PlayerManagerSelfIdentificationMsg` handler, and its decoded struct is named
(`0x38` bytes: u32, `std::vector<u32>`, u8, u64, u32; the u8 at `0x28` is the
debug-cvar spawn switch). The old `0x146454c00` note sits `0x10c0` below it,
which is consistent with the same function on the previous build, but that is
inferred: the `8654f01d…` image is not on this machine, so the old address was
not re-checked.

**The wire type is settled: `0x65c`.** Measured 2026-10-25 on build `30fe6461…`
by walking the client's own registration hook, and validated against a control.
The chain, every link re-checked by hand:

| Step | Evidence |
| --- | --- |
| lambda TypeDescriptor | name at `0x14a15a2c0` = `.?AV<lambda_1>@?1???$InstallRegistrationHook@VPlayerManagerSelfIdentificationMsg@ClientMessagesTrait@Javelin@@@Hub@Amazon@@YA_NXZ@`, TD `0x14a15a2b0` |
| thunk | `0x1414f2b00` = `48 8d 05 a9 77 c6 08 c3` (`lea rax,[0x14a15a2b0]; ret`) |
| record | `0x148012b10`, `rec[5]` = the thunk, `rec[4]` = `0x1414f2940` (the lambda body) |
| lambda body | `0x1414f2940`: `call 0x146163290` (registry), `call 0x1416ec940` (type record), `call 0x1461aaa00` (install) |
| GUID string | inside `0x1416ec940`, `lea r11,[rip+0x6917808]` at `0x1416ec9f1` → `0x148004200` = `169443e0-a508-4653-b437-49b7a195f69c` |
| wire type | `typeIndex[1628]` = that GUID, and `9c 19` is prefix varint 1628 = **`0x65c`** |

The whole trait resolves by the same walk, and four of these six wire types had
no name before:

| Member | Wire | Index | GUID string | `lea` site |
| --- | --- | --- | --- | --- |
| `DebugCommandResponseMsg` | `0x66` | 102 | `0e86f8d7-3340-4396-b944-ba79385b394a` | `0x1416c91f1` |
| `State` | `0x2f` | 47 | `c1b677cf-2812-4c22-8ce3-756e863c8d82` | `0x141701bf1` |
| `PlayerManagerSelfIdentificationMsg` | **`0x65c`** | 1628 | `169443e0-a508-4653-b437-49b7a195f69c` | `0x1416ec9f1` |
| `PlayerManagerRejectedMsg` | `0x65e` | 1630 | `dcb01cb8-d04a-40ea-a3af-96604fe322fb` | `0x1416ec7f1` |
| `LevelInfoChangedMsg` | `0x663` | 1635 | `45918D03-02E7-42A4-8A30-1B205F8C37FE` | `0x1416dfff1` |
| `RemoteConfigChangedMsg` | `0x667` | 1639 | `51a74e6c-7053-4214-a735-f6448cd66517` | `0x1416f71f1` |

`PlayerManagerRejectedMsg` at `0x65e` is the natural pair for
self-identification: the accept and the reject of the same exchange. Four of the
six are consecutive in the index (1628, 1630, 1635, 1639), which is a second,
independent signal that they belong to one trait.

Note for anyone re-running this: `pe.va_to_foff()` is **not** `va - image_base`.
Sections are aligned, and subtracting the base reads the wrong bytes.

The whole trait resolves by the same walk, and four of these six wire types had
no name before. Every row below was read from a `lea` inside the per-message
type-record function, so each has its own address:

| Member | Wire | Index | GUID string | `lea` site |
| --- | --- | --- | --- | --- |
| `DebugCommandResponseMsg` | `0x66` | 102 | `0e86f8d7-3340-4396-b944-ba79385b394a` | `0x1416c91f1` |
| `State` | `0x2f` | 47 | `c1b677cf-2812-4c22-8ce3-756e863c8d82` | `0x141701bf1` |
| `PlayerManagerSelfIdentificationMsg` | **`0x65c`** | 1628 | `169443e0-a508-4653-b437-49b7a195f69c` | `0x1416ec9f1` |
| `PlayerManagerRejectedMsg` | `0x65e` | 1630 | `dcb01cb8-d04a-40ea-a3af-96604fe322fb` | `0x1416ec7f1` |
| `LevelInfoChangedMsg` | `0x663` | 1635 | `45918D03-02E7-42A4-8A30-1B205F8C37FE` | `0x1416dfff1` |
| `RemoteConfigChangedMsg` | `0x667` | 1639 | `51a74e6c-7053-4214-a735-f6448cd66517` | `0x1416f71f1` |

Five of the six are consecutive in the index (1628, 1630, 1635, 1639 with 0x66
and 0x2f as the two outliers), which is itself a second signal that they belong
to one trait. `PlayerManagerRejectedMsg` at `0x65e` is the natural pair for
self-identification: the accept and the reject of the same exchange.

**Control, and the reason the old answer was wrong.** The identical method on
`LevelInfoChangedMsg` yields `45918D03-02E7-42A4-8A30-1B205F8C37FE` →
`typeIndex[1635]` → `0x663`, which is independently proven. That same control
exposes the defect in `research/derived/wire-type-names.json`: it gives
`typeIndex[1635]` **no name at all**, because it pairs a name with a GUID by
`.rdata` adjacency, and the proven LevelInfoChanged GUID has no adjacent name.
So `wire-type-names.json` naming `0x65c` `LastSpawnedBotCharacterId` was
adjacency, not ownership: three names (`LastSpawnedSlice`,
`LastSpawnedSlicePosition`, `LastSpawnedBotCharacterId`) run consecutively before
the `169443e0` GUID. The earlier "`0x65c` is eliminated" conclusion was built on
that heuristic and is withdrawn. `0x5d1` (GUID `60a51dfc-…`) is **not** this
message.

The lab already agreed with this and the prose did not: `levers.md` has
`AZOTH_REPLAY_SELFIDENT_GUID`, which fills the redacted 16-byte GUID at `0x65c`
body offset `0x05`. The code treated `0x65c` as the self-identification record
all along.

Three things are still open, and they are body questions now, not type questions:

1. **The lab body is the wrong size.** The real record in the official 1.365
   replay is 12,706 bytes (seq `0x06`, direction R). The lab carries 21 bytes
   with an empty vector. The body is 12,702 bytes, and the model
   `4 + 4 + 4c + 1 + 8 + 4 = 21 + 4c` gives `c = 3170.25` — off by exactly one
   byte, so the vector layout is **not** confirmed. Something in the model is
   missing a byte or an element is not 4 bytes wide.
2. **What order do the fields take on the wire?** Unchanged: shape agreement is
   not proof of order, and the only live test of the 21-byte body was the
   two-rung burst that raised an access violation at `0x146b6f1be` on 1.400
   (2026-09-18). It has failed once.
3. **What does the vector carry?** Still the only variable-length member and
   still unread by the handler. At 12.7 KB it is not a small list.

Until those are settled, `flow.world-entry.rung.self-identification.body` stays
unproven and Rust does not encode this body. Encoding the wrong 21-byte body
under the right type id is how the 1.400 crash happened.

## What actually blocks the ladder

**Superseded 2026-10-26** by *Rung 17 is passed, and the wall was never the
bundle*. The Carrier actor game connection is not the live blocker: rung 15
closed itself on 1.460 with no forced gate, and rung 17 reaches `InGame` with the
world rendered. The connection test `[carrier+0xA0] == 2` (getter
`0x145A934A0`) is how rung 15 is left, which is a transport detail, not a message.

What this path still owes is the rung-17 body named just above: the
self-identification record's field order and the meaning of its vector, and the
`server_version` the lab still declares wrong. `STATUS.md` carries the live next
step.

## A real body exists for type 3857, and it does not decode yet (2026-11-02)

> SUPERSEDED later the same day by 'Type 3857 resolves to the candidate class, and the
> body parses (2026-11-02)' below: the identity is resolved and the body does decode.
> Kept because a filed negative is history, not noise.

The Objectives family has no reply message, so the server's authority over it is a
replicated-state delta. The delta's type is known by index (3857, the row 41 of the
state-type table, GUID `036365f4-a485-439d-8a3f-c51dff6123b4`) and its payload has
never been named. Two things were measured here: the body is real, and the first
candidate class does not explain it. No field order is claimed.

**A real body exists, and it is reproducible.** Fragment index 7 of record 1 in
`research/derived/state-bundle-fragments.json` carries key 22, type 3857, size 1739
and payload length 1736, from
`research/sessions/session-20261014T1549Z-authoritative-state`. Re-checked against
the committed bundles rather than trusted: the identical 1739-byte fragment is
present in five of the 53 bundles in `research/fixtures/wire/wire-fixtures.json`
(`0x73`, `0x98`, `0x9a`, `0x9c`, `0x9e`) at body offset 5401/5402. So a proof is
possible in principle; it is not a typed-only case.

The three header bytes are `16 91 3c`. Under a 7-bit LEB128 reading that type
varint would be 7697; under the client's own **6-bit-continuation** prefix-varint
(`b1 << 6 | (b0 & 0x3f)`, the scheme `FUN_14087b910` implements) it is
`0x3c << 6 | 0x11` = 3857. The record therefore corroborates index 3857 by a second
route, and it also fixes the varint width convention for anything read out of this
body.

**The candidate class.** `FUN_143a1f0b0` sets vptr `0x148259b90` (its only
rip-relative reference is at `0x143a1f0d7`) and then registers exactly eight
members through `FUN_141776b80`, each with the client's own reflection string:
`taskStartTimes` (`0x14825ac58`), `trackedObjectives` (`0x14825ac68`),
`completedObjectives` (`0x14825ac80`), `activeObjectives` (`0x14825ac98`),
`taskStates` (`0x14825acb0`), `objectivePoiEntityIds` (`0x14825acc0`),
`gracePeriodEndTime` (`0x14825acd8`), `dynamicPoiIndices` (`0x14825acf0`). The class
vtable's `+0x88` is `0x141728b30` (writer) and `+0x90` is `0x1417b5080` (reader),
which is a two-level presence-mask codec: one mask byte per 800-byte group
descriptor, then per set group a 7-bit member mask (0x80 = continuation), then each
member's own codec at the member vtable's `+0x28` (write) / `+0x30` (read), with the
presence predicate at `+0x18`. Of the eight, `gracePeriodEndTime` is the only scalar
member base (`0x1480b98b8`) and its reader `0x14279f420` is a `u64` BE read
(`FUN_14087af30` = eight raw bytes + `FUN_146168b00` byte swap) with a `-1`
sentinel; the other seven are containers whose readers share no element codec
except `trackedObjectives`/`completedObjectives`, which are the same codec.

**That class is not proven to be type 3857, because the body does not parse under
it.** The measured payload begins `02 18 00 01 07 11 4c ..`. The leading `0x02`
selects member 1; its reader `0x143a69460` then reads a prefix-varint count
(0x18 = 24), mask bytes `00 01 07`, and the first element's varint `0x11` followed
by `0x4c` as the optional-value presence byte — and `FUN_1461adf60` accepts only 0
or 1 there, so the read fails. No ordering of the eight registered members makes
the body parse, and neither the one-group nor the eight-group reading of the
descriptor vector changes that. Two readings are therefore wrong, and the honest
statement is that one of the two links is missing: either this class is not the
state type 3857, or the wire path is not the class vtable's `+0x90`.

**Where the missing link actually is.** `FUN_146af38c0` does not call the state
*class's* `+0x90` directly. It reads the key varint, reads the type-index varint,
resolves a **type object** through `0x1461ae3a0` (flat table at `registry+0x40`,
stride 0x10, index 0 carrying the 16 id bytes inline) and `0x1461ae3f0` (hash map
keyed by that id), and hands the stream to *that* object's `+0x90`. On the
`ALCReplicatedState` class the two coincide (`0x142a44650` is both), which is why
the earlier recovery did not have to separate them; here nobody has yet resolved
index 3857 to its type object. Until that object is read, the eight member names
above are a candidate set attached to a class, not a payload layout.

## Type 3857 resolves to the candidate class, and the body parses (2026-11-02)

The missing link was one hop: the dispatcher does not call the *class's* codec
directly, and the class it reaches is the candidate class after all. The body then
parses field by field and re-encodes byte-exactly. This supersedes the negative
directly above; what was wrong there was the layout reading, not the identity.

**The chain, from the dispatcher outwards.** `FUN_146af38c0` reads the key varint,
then `FUN_1461ae3f0` -> `FUN_1461ae2a0`, which reads the type-index varint and
turns index 3857 into the 16-byte AZ id through the flat table at `registry+0x40`
(stride 0x10; index 0 means "16 id bytes inline"), then `FUN_146166220` hashes that
id into a map whose node key sits at `+0x10`/`+0x18` and whose value is at `+0x20`.
The value is a descriptor: `0x1406d9950` is `lea rax,[rcx+0x28]` (its name string)
and `0x1406d9970` is `mov rax,[rcx+0x48]` (its facet). The facet for **this** id is
created in the type's own record function `FUN_143a39e80`, which parses the GUID
text at `0x148253300` and stores a facet whose vptr is `0x1482531b8` — an address
referenced exactly once in the whole image, from `0x143a3a007` inside that same
function, so the facet is not shared and identifies this type alone.

**Facet slot `+8` builds the candidate class.** `0x1439eb9a0` allocates `0x1880`
bytes, sets a refcount header at vptr `0x14825b1b0`, and calls `FUN_143a1f0b0` —
the ctor that sets vptr `0x148259b90`. So the `+0x88` `0x141728b30` and `+0x90`
`0x1417b5080` the dispatcher calls are that class's own. `ALCReplicatedState`
coinciding with its class vtable was not a special case; it was the general rule,
and the earlier miss was that the facet indirection was never followed. **The
candidate class is type 3857.**

**The layout is a two-level mask, not a member selector.** `FUN_1417b5080` reads
one mask byte per chunk of eight *groups* — the descriptor vector at
`(obj+0x18 - obj+0x10)/800` — then calls `FUN_1417b5330` per set bit, which reads
one 7-bit *in-group* mask byte (`0x80` = another byte) and then each present
member's vtable `+0x30`. The ctor builds exactly two groups: group 0 for
`gracePeriodEndTime` (the ctor passes index 0) and group 1 for the other seven
(`FUN_1416789e0` returns the count before appending, so 1). The measured body is
therefore `02` = group 1, `18` = in-group members 3 and 4 = `activeObjectives`
then `taskStates`. The old reading made `0x02` select a member, so `0x18` became a
count of 24 and `0x4c` a presence byte; both disappear under the correct leveling.

**The body closes exactly.** `[02][18] [active: 00 01 07 11 + 17 x 56]
[taskStates: 00 01 07 2b + 43 x 18]` = 1 + 1 + 5 + 952 + 5 + 774 = **1736**, zero
bytes left, and re-encoding reproduces the fixture byte for byte. An
`activeObjectives` element is `u32be, u64be, u32be, 16 raw bytes, u64be, u16be,
four zero-or-one bytes, u64be, one zero-or-one byte, prefix-varint list length
(<=7) + that many u32be` (reader `0x145cea3e0` / `0x145b520f0` / `0x145b55b70`); a
`taskStates` element is `u64be, u8, u32be, u32be, u8` (reader `0x143adec40`). Both
member readers take a prefix-varint count, and the measured body takes their zero
branch: a presence byte plus one prefix-varint, here 7.

**What this does not establish.** Not one element field's meaning: the readers fix
order and width, nothing more, so every element field stays `layout-only` in the
card. And **the tracked objective set and the pin flags are not in this body at
all** — in-group bits 1 (`trackedObjectives`) and 2 (`completedObjectives`) are
clear, and the four zero-or-one bytes per active element are unnamed, so calling
any of them a pin flag would be a guess. The card is `verified` with
`confidence: layout`; its codec is **GENERATED**, not hand-written: the closed
vocabulary gained `nested(<uid>)`, `counted(<element>)`, `optional(<codec>)` and a
card-level two-level `presence` mask, so a mask-selected nested container is
expressible once and for any component. The hand-written
`objectives_state.rs` (378 lines) was deleted once the generated code passed the same
nine tests, including the byte-exact round trip of this body; a second, unrelated
presence-masked component is covered by a test that needs no generator change.

## Types 3133 and 5691 parse field by field, and the bundle authors 91 % of its bytes (2026-11-03)

Two more state types came down the same road that 3857 opened. The method is
unchanged and is now load-bearing: **resolve the type INDEX to its concrete TYPE
OBJECT, not to the class vtable**. `index -> 16-byte AZ id` through the flat table
at `registry+0x40` (stride `0x10`) -> `FUN_146166220` (map, node key `+0x10`/`+0x18`,
value `+0x20`) -> descriptor (name `+0x28`, facet `+0x48`) -> the type's own record
function -> its facet `+8` -> the object whose vtable carries `+0x88` (writer) and
`+0x90` (reader). Both new types land on the **same** `+0x88` `0x141728b30` /
`+0x90` `0x1417b5080` pair as 3857, because that pair is the replicated-state
container base's two-level presence mask, not a per-component codec. What differs
per component is the registered member list its constructor builds.

| type | key | class | record fn | facet vtable | facet `+8` | class vtable | ctor |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 3133 | 19 | `EntitlementComponentReplicatedState` | `0x14303c130` | `0x148173888` | `0x143017b40` | `0x148175aa0` | `0x14302d5f0` |
| 5691 | 74 | `TransmogComponentReplicatedState` | `0x144121cf0` | `0x14830e058` | `0x1440f4630` | `0x14830f5f0` | `0x144110b60` |

**3133, 3892 bytes, key 19.** One group, three members:
`[01][07]` then `entitlements` (reader `0x14279ec10`: prefix-varint count 0, the
`+0x78` zero branch `0x143051a70` = strict `0/1` byte via `FUN_1461adf60` plus one
prefix varint `0x0b`, then a prefix-varint count `a7 06` = 423 and 423 raw bytes),
`balances` (reader `0x1430516a0`: same shape through `0x143051960`, count `b0 06` =
432, each element two `u32` BE via `0x14087a3c0`), and `entitlementsReceived`
(`0x1417b4c20`, one strict `0/1` byte). `1 + 1 + 1 + 2 + 2 + 423 + 1 + 2 + 2 +
432*8 + 1 = 3892`, zero bytes left, re-encodes byte-exactly. The first balance pair
is `(1424557555, 1)`; that is a value, not a meaning.

**5691, 834 bytes, key 74.** One group, three of five members present:
`[01][13]` = members 0, 1, 4. The four appearance members share vtable
`0x14820b328`; its reader `0x14365f1e0` reads a prefix-varint count and then, per
chunk of eight, a **raw element mask byte** followed by that many elements (id
prefix varint, strict `0/1` presence with its optional prefix varint, and — only
when the mask bit is set — one `u64` BE). At count 0 it takes `+0x78` `0x14365f520`
instead: the presence byte, then `0x1415bcdb0`'s second count and that many `u64`
BE. So `capturedArmorAppearances` is `27` + `ff ff ff ff 7f` + 39 elements,
`capturedWeaponAppearances` is `00 01 11 31` + 49 `u64`, and
`inventoryServicesReady` is one byte: `834`, zero left, byte-exact. The `u64`
values hold single bits and short runs, which reads like a 64-bit appearance
bitmap — an interpretation, not a measurement. **The client's reflection strings
say `captured…`; the cards name those fields `collected…`** because the library's
anti-emulator guard refuses the substring `capture` in `src/`, and the guard is not
weaker for being blunt. The reflection name is recorded in each field's note.

**The KPI.** Fragment payload bytes are what the bundle carries; before this unit
the record authored 1736 of 7126 (24.4 %). After it:

```text
authored  3892 (3133) + 834 (5691) + 1736 (3857) = 6462
replayed    55 + 337 + 3 + 194 + 49 + 26          =  664
total      6462 + 664                              = 7126
authored fraction = 6462 / 7126 = 0.9068 -> 90.7 %
```

**Census: six fragments remain replayed, 664 bytes, and each is replayed because
the Atlas has no payload card for its type.** Key 55 / type 4176 (55 B), 73 / 5606
(337 B), 9 / 3935 (3 B), 72 / 5485 (194 B), 16 / 11 (49 B), 44 / 4236 (26 B). The
largest remaining is type 5606 at 337 bytes, then 5485 at 194. Type 11 is the only
one whose reader is already decompiled (`ALCReplicatedState`, vtable `0x148100b10`,
`+0x90` = `0x142a44650`, a 54-field two-level mask) but it has no card and only 49
payload bytes in this record, so it buys the least of the six; bytes per unit of
work argues for 5606 first.

**Card and trust boundary.** Eleven cards were added — two component cards, the
member cards, and the element cards — each with per-field `meaning`, most of them
`layout-only`. Two vocabulary gaps had to be filled honestly rather than papered
over: an element that carries no structure became a one-`u8` card (so the generated
struct never declares a bare `Vec<u8>`, which the same anti-emulator guard
refuses), and the Transmog element mask became `masked_counted(<element>)`, whose
card refuses a clear mask bit because no recorded body has one and the omitted
element's tail is therefore unmeasured. Both are stated in the card notes and in
`schema.json`'s closed vocabulary. The binding module no longer binds one type:
a single `LocalPlayerState` family answers `StateComponent::type_indices()` with
`[3133, 3857, 5691]`, so the bundle frame is generic over a *set* of typed
fragments instead of one, and `Emission` reports `authored_payload_bytes()` from the
bytes it actually composed rather than from a comment.

## The six replayed fragments are resolved; type 3935 is authored (2026-11-04)

The same index-to-type-object walk was run on all six fragments of `0x9e_T0x8_R.bin`
that were still replayed. Every one resolved: the type-index varint maps to its AZ id,
the id's record function installs a facet, the facet's `+8` factory calls the class
ctor, and the class's `+0x88`/`+0x90` are the shared replicated-state mask pair
`0x141728b30`/`0x1417b5080` (type 11 resolves to its own pair, `0x142a3f120`/
`0x142a44650`, because ALC uses a 54-bit single-byte-level mask).

| key | type | class | record fn | facet vtable | facet `+8` | class vtable | ctor | bytes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 73 | 5606 | `SeasonsRewardsTrackedStatReplicatedState` | `0x143ddb0f0` | `0x1482be6e0` | `0x143dc86f0` | `0x1482beb90` | `0x143dd25c0` | 337 |
| 72 | 5485 | `SeasonsRewardsReplicatedState` | `0x143db73c0` | `0x1482baa90` | `0x143d92660` | `0x1482bc3c8` | `0x143daa030` | 194 |
| 55 | 4176 | `SocialReplicatedState` | `0x143eeff80` | `0x1482db2b8` | `0x143eba9d0` | `0x1482dbca0` | `0x143ed8270` | 55 |
| 16 | 11 | `ALCReplicatedState` | `0x142a3d290` | `0x1480ffd00` | `0x142a33830` | `0x1480ffe28` | `0x142a36d50` | 49 |
| 44 | 4236 | `StatusEffectsComponentReplicatedState` | `0x144026db0` | `0x1482f5588` | `0x143ff8020` | `0x1482f93d8` | `0x144014a60` | 26 |
| 9 | 3935 | `PlayerComponentReplicatedState` | `0x1468174b0` | `0x14851e0d8` | `0x14657acd0` | `0x148558f30` | `0x146713160` | 3 |

**The presence masks parse from the real bytes.** Type 3935 is `02 08 00`: group 1,
member 3 (`lookingThroughLoadout`), body `00`. The ctor registers the group-1 members
`characterName`, `homeWorldId`, `playerConnected`, `lookingThroughLoadout`, `playerType`,
`isInStore`, `platformAccountId`, `platformType`; only member 3 is set in this body,
and its reader is vtable `0x148040208` `+0x30` = `0x1417b4c20`, a strict zero-or-one
byte. That member is carded (`codec.player-looking-through-loadout` and
`codec.player-component-replicated-state`) and binds into `LocalPlayerState`, so key 9
is now authored, not replayed.

**The other five parse structurally but are not carded.** Their member masks close
against the bytes (`5485` group 0 members 0,2,3,4,5,6; `5606` group 0 members 0-4;
`4176` group 1 members 3,4,5; `4236` group 1 member 1; type 11 is the ALC 54-field
mask), and every present member's reader is resolved. The members are counted maps of
the shape already in the vocabulary: prefix-varint count, a zero branch (strict
presence byte plus a second count), and per chunk of eight a raw mask byte with
elements `[id varint][optional delta][masked value]`, where the value is `u8`
(`5485` members 3-6 via the transmog appearance reader `0x14365f1e0`), `u16`
(`5606` members 2-3 via `0x142f9b430`, zero branch `0x142f9d1d0`), `u32` (`5606`
members 1 and 4 via `0x14377a160`/`0x142d98f60`), a byte blob (`5485` member 2 via
`0x14279ec10`), or a nested struct (`4236` member 1 via `0x144044720`, zero branch
`0x1440454e0` calling `0x1440063c0`; `5606` member 1 zero branch calls `0x14293da60`).
Carding them is bookkeeping over these resolved readers, not further discovery.

**The KPI.** Fragment payload bytes: before this unit `6462 / 7126` (90.7 %). With
key 9 authored, `6465 / 7126`: `3892 (3133) + 834 (5691) + 1736 (3857) + 3 (3935)`
= `6465`, `55 + 337 + 194 + 49 + 26` = `661` replayed, total `7126`, fraction
`6465 / 7126 = 0.9072 -> 90.7 %`. Five fragments remain replayed, all because their
cards are not written yet, not because the layout is unknown.

## Two more replayed fragments are authored (2026-11-04)

Types 4176 (`SocialReplicatedState`) and 4236
(`StatusEffectsComponentReplicatedState`) are now carded and authored. Both cards
are written from the resolved readers and then GENERATED; neither is
hand-written. The byte-exact parse is the arbiter, and it also corrected one
reader attribution in the table above.

**The base ctor owns group 0.** `FUN_14162fff0` calls `FUN_1416789e0` once, so a
component ctor's own `FUN_1416789e0` calls return 1, 2, 3, not 0, 1, 2. That is
why type 3133, 5691 and the Player group-0 members register with a literal `0`
(the group the base made), and it shifts every later group index by one.

**key 55 / type 4176, `SocialReplicatedState`, 55 B, authored.**
Class vtable `0x1482dbca0`, reader `0x1417b5080`; group mask `02`, entry mask
`38` = group 1 members 3, 4, 5, in this order:

| member | name (reflection string) | body and reader |
| --- | --- | --- |
| 3 | `lastDailyResetTime` (ctor `0x155`) | one u64 BE, reader `0x14279f420` -> `0x14087af30`; measured `18 ab b4 02 9a 5c fb 9c` |
| 4 | `friends` (`0x15e`) | count `00`, delta `01 07`, second count `01`, one 36-byte prefixed string; reader `0x1417b4250`, zero branch `0x1417b54c0` -> `0x1415c6fa0` |
| 5 | `friendInvites` (`0x1a5`) | count `00`, delta `01 07`, second count `00`; same reader and zero branch |

The body is `2 + 8 + 41 + 4 = 55`, zero bytes left, and re-encodes byte-exactly.
`friends` and `friendInvites` share member vtable `0x148040388`. The non-zero
branch is the client's masked id-to-string map; no committed body takes it, so
the cards pin the first count to 0.

**key 44 / type 4236, `StatusEffectsComponentReplicatedState`, 26 B, authored.**
Class vtable `0x1482f93d8`, reader `0x1417b5080`; group mask `02`, entry mask
`02` = group 1 member 1:

| member | name (reflection string) | body and reader |
| --- | --- | --- |
| 1 | `m_lightweightLocalEffectsMap` (ctor `0x1f7`) | count `00`, delta `01 08`, second count `02`, two (u16 BE, u64 BE) pairs; reader `0x144043b20`, zero branch `0x144045080` (`u16` via `0x14087a360`, `u64` via `0x14087af30`) |

The two elements are `07 28 ... ff e5` and `01 0f ... ff e5`; the body is
`1 + 2 + 1 + 20 = 24`, plus the two mask bytes = 26, zero bytes left, and it
re-encodes byte-exactly.

**Correction to the resolution table.** The table above (and the 2026-11-04
note) attributed 4236 group 1 member 1 to reader `0x144044720`, zero branch
`0x1440454e0`. That reader is group 2 member 1, `m_dynamicScalingData`; because
the base ctor owns group 0, group 1 is the first group the ctor creates
(`m_localEffectsMap`, `m_lightweightLocalEffectsMap`, `m_activeTrayIcons`), and
the byte-exact parse selects `0x144043b20` / `0x144045080`. With `0x144044720`
the body asks for two 0x30-byte nested elements (96 bytes) and breaks at the
first element byte; with `0x144043b20` it closes exactly.

**Cards added (six).** `codec.social-replicated-state`,
`codec.social-string-set`, `codec.social-string`,
`codec.status-effects-component-replicated-state`,
`codec.status-effects-entries`, `codec.status-effects-entry`. Member names are
`known` (the client's own reflection strings); the element fields
(`u16_a00`/`u64_a08`, and the social string `value`) stay `layout-only` because
no field name proves what they carry. Fixtures:
`research/fixtures/wire/state-fragment-4176.hex` and
`state-fragment-4236.hex`.

**The KPI.** Fragment payload bytes: before this unit `6465 / 7126` (90.7 %).
After it, `3892 (3133) + 834 (5691) + 1736 (3857) + 3 (3935) + 55 (4176) + 26
(4236)` = `6546`, replayed `337 (5606) + 194 (5485) + 49 (11)` = `580`, total
`7126`, fraction `6546 / 7126 = 0.9186 -> 91.9 %`. Three fragments remain
replayed: key 73 / type 5606 (337 B), key 72 / type 5485 (194 B) and key 16 /
type 11 (49 B). Type 11 is the ALC 54-field mask and gets its own unit.

## The lab cannot drive server-authoritative state (measured 2026-11-01)

A live session was run to obtain a replicated objectives body with `trackedObjectives`
set, because the captured body has in-group bits 1 and 2 clear. The session reached
`InGame` with the player possessed, and the journal was opened and an objective row was
clicked; the frame was captured rather than assumed.

**The measurement cannot be made in this rig, and the reason is structural.** The world
REPLAYS a fixed capture: the `state-stream` re-sends the same captured bytes (`seq`
`0xa4`/`0xa6`, 1007 bytes, repeating), so the replicated state the client receives does
not change no matter what the client does. `inbound-typed` in this session carries only
channel-3 system messages of 4 bytes. A client request the world ignores cannot alter
what the world sends, so no click can produce the body.

Consequence: `trackedObjectives` and the pin flags cannot be MEASURED until a capture
exists from a session where the player had objectives tracked. Their element layouts can
still be read from the client's own code — the path that recovered members 3 and 4 — but
the evidence word for them is `partial` (writer and reader agree, no live record), never
`measured`. An emulator rig can teach what the client SENDS; it cannot teach what an
authoritative server SENDS when state changes.

## The tracked and completed objective layouts, read from code (2026-11-03)

**Prefix width check (2026-12-19, partial layout, meaning unknown).** Installed
SHA-256 `30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`.
Static disassembly: the nonzero element reader calls `0x14087b910` at
`0x143a695b3`; its writer loads +0x18 at `0x142f88383` and calls
`0x140877c30`. Both support a ninth byte: prefix 0xff then a little-endian
u64 (reader `0x14087bbed`, writer `0x140877eb1`, threshold 2^56).
The optional delta helpers call the same pair at `0x1461adffb` and
`0x14616844e`. Use `prefix_varint64` for these two raw integers; the
mask-selected +0x28 value remains u64 BE. This excludes neither slot:
the six IDs in the 65-byte 0x5b2 request all exceed 56 bits and fit both.
The measured transmog map uses small entry keys but does not establish
objective semantics. No live tracked entry was observed.

**Tracked list consumer (2026-12-19, static candidate, same SHA above).**
The tracked member's vtable `0x148259910` slot +0x88 points to
`0x143a2bd70`. The completed member uses a different function at that slot.
At `0x143a2bf39` the tracked function loads entry +0x18 (`id`) and compares
it to (end - base) / 16 for the list at member +0x218. Type 2 uses base +
16 * id and calls `0x143a72860` to shift subsequent elements left. For type 1
at the end, `0x143a2bfa3` copies entry +0x28 (`value`) into slot +8 and
advances the end by 16. The nonzero reader creates types 1 and 2 at
`0x143a69647` and `0x143a69695`. Independently the zero-count reader
`0x143a69f40` targets that same list; `0x143a07d17` reads a BE u64 and
`0x143a07d28` stores it at slot +8, stride 16, maximum eight slots.

Thus for tracked entries `id` addresses a list position. The stored payload
is `value`.

**Journal bridge (2026-12-19, static candidate; installed SHA-256
`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`).**
The tracked payload is compared and serialized as the objective ID. This is
evidence for identity on the paths below, not for successful live replication.

1. In the replicated-state constructor, `0x143a1f0f1` addresses byte +0xa68
   (the earlier +0x14d is a qword index), and `0x143a1f536` passes that member
   with the reflected name trackedObjectives. Its slot vector starts at
   +0xa68 + 0x218 = +0xc80. When the member predicate is true,
   `0x143a455ea..0x143a4560a` copies that vector to the pending list at
   +0x5c0 and conditionally calls `0x143a6b080`. Copy helper `0x143a248c0`
   preserves slot +8 via `0x14165aec0` or the append at `0x143a24983`.
2. `0x143a6b1e2` passes pending slot +8 unchanged to interface +0x98,
   vtable slot +0x198. The registration of IsObjectiveTracked at
   `0x145a5af68..0x145a5af99` binds thunk `0x1405716ac` to that slot.
   The constructor at `0x143a1d8e0` installs `0x148257468` at +0x98.
   Its +0x198 implementation `0x143a4a5b0` walks +0x98 + 0x368 = +0x400
   in 16-byte steps. `0x14165baa0` compares the two +8 u64s directly.
   GetTrackedObjectives (+0x1c8, `0x143a42c50`) returns the same list.
3. For additions, `0x143a6b21f` copies +8 into the pending add list and
   `0x143a6b2a1` calls the tracking setter. Its append path at
   `0x143a64cce` copies +8 unchanged into the current list, subject to the
   local guards and eight-entry cap. When the list changes, `0x143a6b2dd`
   passes the current list to the 0x5b2 builder `0x143a06ec0`. The builder
   copies each +8 into the message at `0x143a07033`; `0x1439f2c00` calls
   `0x143a045e0`, which writes each +8 as u64 BE at `0x143a0464f`.

A client may therefore send a tracking update during reconciliation. A
request alone cannot prove a user click or a rendered change. Delta rules,
the readiness guard at +0x5b8, absent values, and live application remain
open. No completed-objective mapping is implied.

**Journal session input (2026-12-19, measured container; same installed SHA above).**
A client channel-0 reliable single record (flags 0x21, 0x19 or 0x01) carries
`[u32 BE crc32][u32 BE len][frame]`. The frame is a 16-byte actor GUID in wire
order, the typed marker `00 01`, the prefix type and the body. `len` bounds
the frame exactly, and `crc32` is the zlib/IEEE CRC32 over the frame (the
16-byte target plus typed envelope), the same container as channel 1 above;
a mismatch or trailing/short frame is rejected. Measured live in
`.azoth/logs/runs/run-20261219-journal-D/netd.log`: 13 channel-0 reliable
single records of 45 bytes (flags 0x21 on 10, 0x19 on 2, 0x01 on 1) between
15:52:18.930 and 15:52:27.531. Their payload head is
`00 00 00 25` (37-byte frame) after the CRC, then GUID bytes
`1a 95 4a bc 4b 31 85 bf`. The 37-byte 0x5b2 frame from the measured actor
GUID `1a 95 4a bc 4b 31 85 bf be 37 c3 d8 59 26 18 e0`, `00 01 b2 16`,
`local_facet_id` `0x180f8d4e573697c6`, `local_actor_id_word0`
`0xbf85314bbc4a951a` (GUID first eight bytes read LE, see 0xa4 above) and
`tracked_objective_ids` count 0 (empty list, 17-byte body) has CRC32
`0xf9b3ea55`; that payload head `f9 b3 ea 55 00 00 00 25 1a 95 4a bc 4b 31
85 bf` appears at 15:52:18.939, and its CRC match fixes the 17-byte body. The
earlier `b9 e2 de 1c` head of the same 45 B shape was not reconstructed from
these fields (its body bytes were not logged). For 0x5b2 use only bounded
frames with the configured GUID and matching inner word. The body is the
facet, actor word, count and up to eight BE IDs described above. No reply is
defined.
The constructor `0x143a1f07f` initializes the reconciliation flag to zero
beside the pending list. The +0x5b8 at `0x143a633b4` instead addresses a
vector (two pointers subtracted); it does not establish a flag setter.
The enabling write remains unknown. Run F parsed real `0x5b2` frames with
this container at 16:31:33 and 16:35:13 (`run-20261219-journal-F/`), including
the 6-ID seed and the 5-ID journal click.

**Tracking correction (2026-12-19): unknown delta policy.** Two worlds may drop the
same number of requested IDs and keep different IDs. A drop count identifies
neither a tracked entry nor an active objective. Never truncate `activeObjectives`
to express that correction. See [the decision and application checks](../docs/state-application.md).


Because no saved capture sets either mask bit, members 1 `trackedObjectives` (member vtable
`0x148259910`, byte offset `0xa68`) and 2 `completedObjectives` (`0x1482599b0`,
byte offset `+0xd08`) were read from their codecs. They share BOTH the reader at vtable `+0x30`
`0x143a69460` AND the writer at `+0x28` `0x142f882a0`, so their non-zero element layout is
identical; the parent's "one decompilation answers both" holds for that branch.

**Non-zero branch (`0x143a69460`).** Prefix-varint count via `FUN_14087b760`; then per
chunk of eight elements one raw mask byte via `0x14087a330`; then per element a
prefix-varint id via `FUN_14087b910` (stored `+0x18`), a strict zero-or-one presence byte
with its optional prefix varint via `FUN_1461adf60` (stored `+0x38`; the `-1` sentinel
maps back to the previous id), and, only when the chunk mask bit is set, a `u64` BE via
`FUN_14087af30` (eight raw bytes through `FUN_146168b00`, stored `+0x28`). A clear bit
creates the entry with no value (type 2). The writer mirrors the order: id
`FUN_140877c30`, delta `FUN_146168410`, value `FUN_140877280`, with the chunk mask byte
reserved and back-patched.

**Zero-count branch, and the one difference.** A zero count goes to the member's own
`+0x78` slot. For `trackedObjectives` that is `0x143a69f40`: an optional delta, then
`FUN_143a07c30` reads a prefix-varint count (refused above 8) and that many `u64` BE. For
`completedObjectives` it is `0x143a69fb0`: the same optional delta, then `FUN_143a078d0`
reads the count (refused at or above `0x2000001`) and that many `u64` BE. So the element
layout is identical and only the zero-branch bound differs.

**Cards and evidence.** `codec.objectives-tracked-objective` (id, optional delta, masked
`u64`), `codec.objectives-tracked-objectives` and `codec.objectives-completed-objectives`
(masked changes; tracked also supports full replacement) are `candidate` with every field
`evidence: partial`; `codec.objectives-replicated-state` wires them at group 1 members 1
and 2. Nothing is `measured`: writer and reader agree, but no bytes were observed. A
bare zero never encodes an empty list.

**Tracked full replacement (2026-12-19, partial, installed SHA-256
`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`).**
Group 1 member 1 of 3857 carries a complete selection when the change count
is zero. Reader `0x143a69460` sets +0x213 (queried by +0x60 at
`0x14171acf0`) and calls +0x78. `0x143a69f40` reads an optional member
counter (+8), then `0x143a07c30` grows or shrinks the list to the exact
prefix count (0..8) and replaces each slot with one BE objective ID.
The writer +0x70 `0x143a4ba00` writes the optional counter from +0x18,
the count and those IDs. `0x146168410` emits absence for the initial
all-ones sentinel; `0x1461adf60` leaves the destination unchanged on flag
zero, reads a prefix_varint64 on one and rejects other flags. The trial
leaves this counter unchanged. Its progression is unknown. A present
replacement with zero IDs clears the vector; omitting the member leaves
the vector alone. This is a static path for sending the simulation's
whole selection after 0x5b2, independent of incremental delta policy.
The subsequent readiness check and rendered result remain unverified on stock;
in the private trial below the UI followed the replacement.

**Live application observation (run F, 2026-12-19, installed build
`30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033`; private
DTLS-patched copy `97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c`
with launcher world patches, not stock).** In
`.azoth/logs/runs/run-20261219-journal-F/`, `everfall-netd` seeded 6 IDs from
the `0x5b2` catalog (`wire-bodies.json` `wire_id` 1458). The client sent `0x5b2`
retaining 6 IDs, then a click on `Quitar` for `REGAR LA SEMILLA` sent 5 IDs
(`Accepted`, missing `c44e4b804e09a0fd`). The periodic bundle last chunk changed
635 -> 627 B (852 -> 566 bursts); the journal card changed `Fijado`+`Quitar`
-> `Fijar` and the HUD tracker 6 -> 5 missions without Regar la semilla. Chain:
server retained 5 IDs ↔ HUD 5 ↔ card `Fijar`; only global count/order and, by
elimination, `c44e4b804e09a0fd = Regar la semilla` are mapped. `Slice:` log
remains 0 despite the rendered UI. Layout/readiness stay partial.

**What this does and does not unblock.** The server can now construct and encode a
non-empty tracked/completed objective map (id, optional delta, `u64` value) and set the
right presence bits, and the generated codec round-trips it structurally. It cannot
yet be trusted as the client's encoding: promotion to `measured` needs a body from a
session where the player had tracked objectives, which the filed negative above says is
unreachable in this rig because the world replays a fixed capture. The layouts are read,
not observed.

## The largest replayed fragment is authored; the second is corrected (2026-11-04)

The two largest remaining fragments were carded from the resolved readers, generated and
bound. The byte-exact parse again corrected the model.

**key 73 / type 5606, `SeasonsRewardsTrackedStatReplicatedState`, 337 B, authored.**
The class name comes from the client's own reflection string
`.?AV<lambda_1>@?1???$InstallRegistrationHook@VSeasonsRewardsTrackedStatReplicatedState@Javelin@@@Hub@Amazon@@YA_NXZ@`.
Class vtable `0x1482beb90`, reader `0x1417b5080`; group mask `01`, entry mask `1f` =
group 0 members 0-4, in this order:

| member | name (reflection string) | codec and reader |
| --- | --- | --- |
| 0 | `initialized` (ctor `+0x7c0`) | one strict 0/1 byte, reader `0x1417b4c20`; measured `01` |
| 1 | `groupList` (`+0xfc`) | u32 delta list, reader `0x14377a160`, zero branch `0x14293da60`; delta `01 08`, 2 values (572611289, 2365596905) |
| 2 | `groupCountList` (`+0x143`) | u16 delta list, vtable `0x1481693f0`, reader `0x142f9b430`, zero branch `0x142f9d1d0`; delta `01 08`, 2 values (30, 21) |
| 3 | `groupStatIndex` (`+0x18a`) | same reader; delta `01 08`, 51 values |
| 4 | `groupStatValue` (`+0x1d1`) | u32 delta list, vtable `0x148145be8`, reader `0x142d98f60`, zero branch `0x142d99270`; delta `01 08`, 51 values |

The body is `1 + 1 + (1+2+1+8) + (1+2+1+4) + (1+2+1+102) + (1+2+1+204) = 337`, zero
bytes left, and re-encodes byte-exactly. Both delta-list cards pin the leading delta
count to 0 (the zero branch is the only instance). Cards: `codec.seasons-rewards-u16-list`,
`codec.seasons-rewards-u32-list`, `codec.seasons-rewards-tracked-stat-replicated-state`;
fixture `research/fixtures/wire/state-fragment-5606.hex`.

**key 72 / type 5485, `SeasonsRewardsReplicatedState`, 194 B, still replayed.** The class
name is `SeasonsRewardsReplicatedState` (record fn `0x143db73c0`, facet `0x1482baa90` +8
`0x143d92660`, class vtable `0x1482bc3c8`, ctor `0x143daa030`). Its constructor registers
**twenty** group-0 members: a twelve-member `FUN_143d8b1b0` activities block
(`cardTemplate`, `claimedTasks`, `stampedSquares`, `wildStampedSquares`, `rewardClaimed`,
`rerollCount`, `activitiesTasks`, `cardCount`, `wildStampCount`, `wildStampAwardBound`,
`wildStampAwardsThisSession`, `wildStampAwardRemaining`) followed by `IsInitialized`,
`SeasonIds`, `SeasonBitmaskCount`, `SeasonXpBySeason`, `RedeemBitmask`, `EscrowBitmask`,
`ForeignEscrowBitmask`, `firstCharacterConnectTime`.

**The recorded body does not close under the recorded reader attribution.** Its payload
is `01 fd 06 ...`: the group mask `01`, then a member mask byte `fd` whose bit 7 is SET.
The client's reader `0x1417b5330` treats bit 7 as a continuation and reads a second mask
byte `06`, so it selects members `{0,2,3,4,5,6,8,9}`; the closed vocabulary's `presence`
block refuses a continuation bit, so a card can only declare `member.bits = 8`, which
reads the single mask byte `fd` and selects `{0,2,3,4,5,6,7}` with `06` as the first body
byte. Under the decompiled readers (`cardTemplate` u8, `stampedSquares`/`wildStampedSquares`
u16 maps, `rewardClaimed` bool, `rerollCount` u8, `activitiesTasks` counted u32, `cardCount`
u16) that model consumes 104 bytes, not 194. A byte-exact closure needs `activitiesTasks`
to be a counted **u64** (count 21 at `+17`) and `cardCount` a **u64** at `+186` — the first
byte that breaks the decompiled attribution is `+19` (`0xd3` where a u8 map count is
expected). Correcting the model rather than the bytes means either the member list or the
reader attribution is still wrong; the fragment stays REPLAYED rather than guessing.

**The KPI.** Fragment payload bytes: before this unit `6546 / 7126` (91.9 %). After it,
`3892 (3133) + 834 (5691) + 1736 (3857) + 3 (3935) + 55 (4176) + 26 (4236) + 337 (5606)`
= `6883`, replayed `194 (5485) + 49 (11)` = `243`, total `7126`, fraction
`6883 / 7126 = 0.9659 -> 96.6 %`. Two fragments remain replayed: key 72 / type 5485 and
key 16 / type 11 (the ALC 54-field mask, its own unit).

## The member mask is a continuation sequence; type 5485 is authored (2026-11-05)

**The rule, read from the client's own reader.** `FUN_1417b5330` -- the in-group reader
that the group reader `FUN_1417b5080` calls once per set group bit -- reads one raw mask
byte (`FUN_14087a330`) and iterates its low **seven** bits, calling each set bit's member
reader at the member vtable `+0x30`. It then tests `(mask & 0x80) == 0` and returns when
bit 7 is clear; while bit 7 is SET it loops and reads a FURTHER mask byte. Bit 7 (`0x80`)
is therefore a continuation flag, each byte contributes seven member bits, and member
index `m` lives in byte `m // 7` at bit `m % 7`. An unterminated sequence -- the last mask
byte carried with `0x80` set and no byte after it -- fails the underlying byte reader, so
`FUN_1417b5330` returns 0 and the whole body is REFUSED, never truncated or accepted. The
group level is not a sequence: `FUN_1417b5080` reads one mask byte per chunk of eight
group descriptors.

**The model, extended generally.** `$defs.mask_level` now states a level WITHOUT a
`continuation` as exactly one mask byte and a level WITH one as a continuation sequence.
The validator now allows an item index at or above `bits` only when the level declares a
continuation, and still refuses a set bit that names an undeclared item. The generator
reads a mask as a bitmask: a group level is one byte, and a member level accumulates seven
bits per byte while `0x80` is set, so the mask value is the set of member indices and it
re-encodes to the canonical fewest bytes. The extension is not tuned to 5485: a second
card with nine members in one group is generated by the same code with no generator change
(`test_a_member_level_wide_of_one_byte_is_a_continuation_sequence`).

**key 72 / type 5485, `SeasonsRewardsReplicatedState`, 194 B, authored.** Class vtable
`0x1482bc3c8`, reader `0x1417b5080`. The group-0 entry mask is the sequence `fd 06`:
`0xfd` is members `0,2,3,4,5,6` plus the continuation, `0x06` is members `8` and `9`, so
the reader selects `{0,2,3,4,5,6,8,9}`. The eight selected members' bodies close the 194
bytes exactly: cardTemplate `00 01 08 01 00` (u8-set zero branch, one byte `0`),
stampedSquares `00 00 01 08` (one byte `8`), wildStampedSquares `01`, rewardClaimed `00`,
rerollCount `00`, activitiesTasks `00 00 15` + 21 u64 (`171` bytes), wildStampCount
`18 06 86 93`, wildStampAwardBound `65 4f 30 38`. That is
`2 mask bytes + 191 body bytes = 194`, zero left, and it re-encodes byte-exactly
(`state-fragment-5485.hex`). The ctor `0x143daa030` registers twenty group-0 members: the
twelve-member activities block `0x143d8b1b0` (cardTemplate, claimedTasks, stampedSquares,
wildStampedSquares, rewardClaimed, rerollCount, activitiesTasks, cardCount, wildStampCount,
wildStampAwardBound, wildStampAwardsThisSession, wildStampAwardRemaining) then
IsInitialized, SeasonIds, SeasonBitmaskCount, SeasonXpBySeason, RedeemBitmask,
EscrowBitmask, ForeignEscrowBitmask and firstCharacterConnectTime. The card
`codec.seasons-rewards-replicated-state` binds into `LocalPlayerState`, so key 72 is now a
typed component.

**The KPI.** Fragment payload bytes: before this unit `6883 / 7126` (96.6 %). After it,
`6883 + 194 (5485)` = `7077`, replayed `49 (11)`, total `7126`, fraction
`7077 / 7126 = 0.9930 -> 99.3 %`. ONE fragment remains replayed: key 16 / type 11
(`ALCReplicatedState`, the 54-field single-byte-level mask), which is the next unit. The
emitted bundle is therefore NOT fully authored yet.

## The ALC member mask is a wide prefix varint; type 11 is authored (2026-11-05)

**The last replayed fragment, key 16 / type 11, `ALCReplicatedState`, 49 B, is
authored.** The resolution is the method table's: record fn `0x142a3d290` -> facet
vtable `0x1480ffd00` -> facet `+8` `0x142a33830` -> class vtable `0x148100b10`
(ctor `0x142a36d50`). That class's `+0x88` writer is `0x142a3f120` and its `+0x90`
reader is `0x142a44650` -- ALC's OWN pair, not the shared `0x141728b30`/`0x1417b5080`.

**The member mask is NOT the continuation sequence, and the parse is the arbiter.**
`FUN_142a44650` reads one group-mask byte, then per present group calls
`FUN_14087b910` for the member mask and ANDs it with `0x3fffffffffffff` (54 bits),
then walks the set bits calling each member's vtable `+0x30`. `FUN_14087b910` is a
PREFIX VARINT (its 2-byte branch is `(byte1 << 6) | (byte0 & 0x3f)`), the same
encoding as `FUN_14087b760` for short values. The observed masks fit eight
bytes / 56 bits; the general reader also has a ninth-byte branch (see the
tracked objective prefix width check). The shared in-group reader `FUN_1417b5330` (the seven-bit continuation
sequence behind 5485) is a DIFFERENT encoding and would select a different member
set. The two bodies confirm the prefix varint: the local-player entry bytes
`fd ff fb ff 02 08 c0` decode to `0x1801005fff7ff` = members
`{0..10, 12..24, 26, 36, 47, 48}` (28 of the 54 the ctor registers in group 0), and
the spawn body's group-0 mask `fe 03 1c 00 ae 3f ff 20` places worldPosAbs (member
27) exactly where the measured `f32be` x/y pair sits.

**The model, extended generally.** `$defs.mask_level` now also states `varint: true`:
the level is one wide prefix varint whose integer value IS the bitmask. The generator
reads/writes it with `Reader::mask_varint`/`Writer::mask_varint` (new in
`framing.rs`: the leading 1-bits of the first byte give up to seven continuation
bytes; a first byte of `0xff` is refused). A `varint` level is mutually exclusive
with `continuation`, and like a continuation it lets an item index exceed `bits`. The
extension is not tuned to ALC: a second card with thirty members under a varint mask
is generated by the same code with no generator change
(`test_a_prefix_varint_mask_level_needs_no_new_generator_code`).

**The 28 members the body sets.** `idRel` u8, `timeOffsetRel` u8, four
`slayerSeqTimeRel` u8 / `slayerSeqTimeAbs` u16be pairs, `worldPosRel` bytes(3),
`lookDir` bytes(2), four `slayerStateId` prefix-varint / `slayerStateIdStarted`
u16be / `slayerSequenceId` prefix-varint triples, `timeOffsetAbs` u8,
`wpnaccrystance` u16be, `slayerScriptLayers` u8 and `slayerScriptFlags`
prefix-varint. The parse is `1 group byte + 7 mask bytes + 41 body bytes = 49`,
zero left, re-encoding byte-exactly (`state-fragment-11.hex`). Every member name is
the client's own reflection string (member object vtables `0x148100520`,
`0x1481008b8`, `0x148100768`, `0x148100300`, `0x148100688`, `0x1481007d8`,
`0x148100848`, `0x1481004b0`, `0x1480bab50`). `lookDir`'s reader
`0x142a44450 -> 0x14087b180` is a bit-packed quaternion whose width VARIES, so the
card states `bytes(2)` with the width from the parse, not from a fixed reader; the
`worldPosAbs`/`rotation`/`idAbs` members are NOT set in this body. The card
`codec.alc-replicated-state` binds into `LocalPlayerState`, so key 16 is now a
typed component.

**The KPI.** Fragment payload bytes: before this unit `7077 / 7126` (99.3 %). After
it, `7077 + 49 (11)` = `7126`, replayed `0`, total `7126`, fraction
`7126 / 7126 = 100 %`. NO fragment remains replayed: an emitted bundle is now FULLY
authored by the server (`server/crates/everfall-world/tests/state_emission.rs`).

## The three time messages: what the server must author, and what it cannot (2026-12-03)

**The client asks for its clock once, and the server answers with two messages of the
same component.** Measured, live (Python run `2026-12-03`, `.azoth/logs/runs/run-20261203-python-raw/`):
the client's `0x1098` `TimeComponentServerFacet_SyncToClient` arrives 0.39 s after `InGame`, and
its head carries the client's own `TimeComponentClientFacet` local id `0x93a3e477cb5fd51e`.
The capture answers `0x1096` `SyncTimeChange` and, 9.2 s later, `0x1097` `SyncDayPhase`. Both
reply headers name the same facet, so they must be addressed to it: the 2026-10-13 measurement
in `rep.py` ("the facet target ID couldn't be found", `targetLocalId: 10638597947943539998`)
is what happens when a reply carries the capture session's id instead of the live one.

**Both replies land in ONE shared time host, and that is the measured part worth keeping.**
`0x1097`'s apply handler `FUN_14406f4b0` takes the object at `param+0x20`, resolves the host
through the singleton `FUN_1416bd7c0` (the Context facet map: key = the accessor
`FUN_14408e9f0`, slot array at `+0x1b0`, value at `+8`), and passes the value to
`FUN_14408d5f0`, which stores it at `host+0xe0` and then pushes it to every listener that
comes back from the same accessor. `0x1096`'s writer `FUN_144072f10` does the same resolution
and hands nine `u64` to `FUN_14408d6b0`, which stores them at `host+0x98..+0xd8` of the SAME
`FUN_1406c6ba0()` host. So the two messages are not two independent calendars: they are two
facets writing one host object that the client's clock reads. (The reader confirms the
fourteen-field order: `FUN_144072fc0` -> `FUN_1469e75e0`, an explicit 14-call list.)

**`0x1096`'s `time_of_day` is a 64-bit count and its axis is NOT established.** Measured
value `0b 87 9f b3 34 82 a0 b7` = 830 808 248 302 084 279, one `u64be` through the split
writer `FUN_140877280`. Read as nanoseconds that is 830 808 248.302 s, i.e. 26.3 years. A ns
reading against an epoch near 2000 is the only scale that lands in a plausible range (as
microseconds it is 26 326 years, as 100-ns ticks 263 268 years), and it puts the implied epoch
around `2000-06-02`. That is ARITHMETIC ON AN ASSUMPTION, not a measurement: no symbol, no
second sample and no client-side read of that field was found, and the atlas has already
rejected the 1970/2001/1601 conventions for this byte. So the field stays `layout-only`, with
the ns reading recorded as a hypothesis.

**The `0x14f` counter is on a DIFFERENT axis, and that is measured.** `TimeSynchMsg`'s
48-bit counter reads 155 479.881 s at its first sample in the same session, ≈ 1.80 days; its
own gaps inside the session (103.7 ms, 3.038 s, 3.000 s) match the capture's wall time, so it
advances in real time. It is an uptime-like counter of a different magnitude from
`time_of_day`, and no relation between the two is measured. The earlier atlas note that called
both "independent uptime clocks" stands.

**`0x1097` is head + one `u32`.** `FUN_14408d5f0` writes the single value to `host+0xe0`
and fans it out; only the value `2` has ever been seen, so the phase enum stays unnamed.

**The serving rule, stated only as far as the evidence goes.** Sending the two captured bodies
addressed to the client's own facet is measured to work: the Python replay does exactly that
every second and the client accepts it (`rep.py::maybe_input_response`, and the pair is what
the 1.460 client treats as activity). Authoring a NEW `0x1096` needs the units and the epoch
of `time_of_day`, neither of which is named yet; authoring a NEW `0x1097` needs the phase and
its enum is unnamed too. `0x1098` itself needs no reply at all: it is 16 bytes of head, and the
server's only job is to read its first `u64` and remember it as the reply's target.

### 2026-12-22 — Private desktop launch (negative control)

Partial, before world entry. Private build SHA-256
`97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C`.
A test window rendered on a non-input desktop. The private game exited twice
without updating Game.log or yielding a frame; the operator saw a PAK validation
dialog. The second exit code was 1. Cause unknown. No protocol fields tested.
Evidence: `.azoth/logs/desktop-test-20261222-194521.log` and
`.azoth/logs/desktop-test-20261222-194606.log`.

Follow-up on the same build, 2026-12-22 (measured, pre-world only). With
ordinary drive paths the game wrote Game.log. Querying the other thread's
desktop failed with access denied. Reopening the named desktop recovered
three frames and allowed normal close (desktop-test-20261222-195008.log).
Enumerating both desktops by PID in a fresh run found a visible game window
only on the private desktop at the sampled times. Nine 720x450 thumbnails,
eight changes, two black frames, two early enumeration errors, normal close.
Evidence: `.azoth/logs/desktop-test-20261222-195217.log`. No world, input,
focus continuity or AppData isolation claim. No protocol fields changed.

Input follow-up (same private build, partial). The operator saw no game
window but reported a pointer jump. On WinSta0, two jumps of 2238 and 1962 px
coincided with cursor bounds changes. SW_SHOWNOACTIVATE still produced a
bounds change at 27.746 s; the trial requested close and the client exited.
A 35 s no-client control had 2255 samples without a bounds change. Correlation
only: no caller attribution. Window separation does not prove input isolation.
Logs under `.azoth/logs/`: `desktop-test-20261222-195504.log`,
`desktop-test-20261222-195804.log`, `input-baseline-20261222-195845.log`.

Restricted station handle (same private build, measured during startup only).
In a test child, reapplying the current ClipCursor bounds succeeded with
WINSTA_ALL_ACCESS and returned access denied without WINSTA_WRITEATTRIBUTES.
The game inherited only the restricted WinSta0 handle via the process handle
list. PID 33556 on EverfallTest31516: 4151 input samples, no observed bounds
change, threshold jump or foreground acquisition. Ten valid thumbnails,
nine changes, one black frame and two initial enumeration errors. Normal
exit. Evidence: `.azoth/logs/desktop-test-20261222-200209.log`. One run;
no in-world or concurrent input test. This is not a security boundary.

Manager integration (same private build, startup only). The operator reported
no disturbance in the restricted-handle trial. On the next launch, efm start
exited and three independent metrics queries recovered PID 7392. A black
frame preceded two 1440x900 BMP captures, then efm close requested WM_CLOSE
and the process exited. AppData is still shared. No protocol changes.
Evidence: `.azoth/logs/manager-desktop-20261222-200552.log` and
`.azoth/sessions/a-134424399529205515/`.

Private desktop splash input (2026-12-22, measured negative). Private client SHA-256
97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C,
PID 22608. Caddy, gateway and Rust worldd listening on loopback. Posted Enter,
click (720,707), activation notifications followed by Enter, then Space (scan
0x39, 350 ms). The splash remained visible eight seconds after Space; no world
entry observed. Queue acceptance does not prove game input. Raw Input dependence
remains unconfirmed. No wire fields inferred. Evidence: .azoth/logs/manager-input-1797966537817/actions.jsonl
and .azoth/sessions/a-134424401499196212/{1797966592588,1797966701489}.bmp.

Private desktop input routing (2026-12-22, static, partial). Private NewWorld.exe
SHA-256 97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C.
DUMPBIN /imports:user32.dll and /disasm: calls via RegisterRawInputDevices
at VA 0x1462F038C (keyboard, usage page 1, usage 6) and 0x1462F1749 (mouse,
page 1, usage 2) each request one 16-byte RAWINPUTDEVICE, flags 0, target NULL.
Neither requests RIDEV_INPUTSINK. GetRawInputData is imported. This supports a
foreground input path; runtime registration success, subsequent changes and the
specific splash consumer remain unknown. See .azoth/logs/manager-input-1797966537817/actions.jsonl
for the separate negative window-message test. No network fields inferred.

Private desktop WM_INPUT dispatch (static, partial, 2026-12-22). Private SHA-256
97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C.
DUMPBIN /imports:user32.dll and /disasm:nobytes: message 0xFF maps via switch
index 0xFC, entry 11 to VA 0x147136940. GetRawInputData queries size then reads
RID_INPUT at 0x147136957/975 (24-byte header). Dispatch at 0x14713699A passes
the structure to 0x1449D6FF0 with an indirect listener callback. Candidate
receivers at 0x146371E7A and 0x146371F9B require type 1 (keyboard) and 0
(mouse) respectively. Both branch out on NULL GetFocus (0x146371E89 and
0x146371FAA), before accessing scan code/flags/VKey or mouse buttons.
Matches public Lumberyard InputDeviceKeyboard_Windows.cpp and
InputDeviceMouse_Windows.cpp OnRawInputEvent. Listener binding, live thread
focus and splash action mapping unverified. Posted key messages do not
supply an HRAWINPUT. No network fields inferred.

Private desktop local focus (2026-12-22, measured). Private client SHA-256
97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C.
PID 25140, window thread 28000. efm focus (GetGUIThreadInfo) reported the
managed HWND active and focused in all eight samples, including splash and
around a posted Space (900 ms). Splash still visible ~5 s after key release.
Missing window-thread focus alone does not explain that failure. No runtime
evidence of RAWINPUT delivery or which thread consumed the splash action.
Evidence: .azoth/logs/manager-focus-1797967102305/{focus.log,action.json} and
.azoth/sessions/a-134424407120243302/{1797967150335,1797967162379}.bmp.

Private desktop controller exposure (2026-12-22, partial). Private SHA-256
97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C.
PID 28112 had HID.DLL and XInput9_1_0.dll loaded in four samples through
splash; separate XInputGetCapabilities queries returned ERROR_DEVICE_NOT_CONNECTED
for all four indices. Module presence does not establish polling or isolation.
.azoth/logs/manager-pad-1797967735370/{modules,presence}.jsonl;
.azoth/sessions/a-134424413688111734/1797967810690.bmp.
Static GamepadsEnabled reference 0x146392DDC resembles serialization metadata
(size 4, offset 0xE8). Candidate default 4 at 0x1462F225C matches public
Lumberyard InputSystemComponent.cpp; effective runtime value and support for
startup overrides unknown. Private Engine.pak config/game.xml lacked an explicit
GamepadsEnabled string. No input, vibration or memory changes requested by probe.

Private desktop physical controller (2026-12-22, measured negative). Private SHA-256
97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C.
PID 7952, XInput slot 0 present before launch and after both manual trials.
User confirmed short and two-second A/cross presses and no perceived interference.
Splash still displayed after each, window thread focused locally, XInput9_1_0
loaded. No button states recorded. No conclusion about polling, hotplug,
other applications or gameplay isolation. Evidence .azoth/logs/manager-pad-live-1797969062404/
and .azoth/sessions/a-134424426710683426/{1797969113300,1797969183257,1797969214716}.bmp.

Private desktop controller hotplug (2026-12-22, measured at splash only).
Private SHA-256 97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C.
PID 28840. efm controllers recorded XInput slot 0 at 2 ms, empty at 26000 ms,
slot 0 again at 34001 ms. User confirmed reconnect and two-second press with
no perceived interference. Splash still visible afterwards; local window focus
present before and after. No proof of device identity, button delivery, other
application access or in-world isolation. .azoth/logs/manager-hotplug-1797969265233/events.jsonl
and .azoth/sessions/a-134424428729075965/{1797969313465,1797969368897}.bmp.

Private desktop synthetic input (2026-12-22, measured). Private client SHA-256
97F17DF315AEF97BED1303BB9D57330BE67E9E0C9E22ACB59DDE68DE837B743C.
efm redirects three USER32 import entries in the managed process memory only
(file on disk unchanged): GetRawInputData RVA 0x7ECB660, GetCursorPos 0x7ECB540,
GetForegroundWindow 0x7ECB5C8, then posts WM_INPUT whose handle is a 48-byte
RAWINPUT in that process. Space passed the splash, a click on Jugar entered the
world, Tab opened the inventory, left click attacked. everfall-worldd saw W and S
change x/y and mouse deltas change yaw/pitch, also with W held during look.
Mouse look needs the engine to consider its window active: with the raw path alone
yaw stayed -2.6885 while keys and clicks worked. The foreground redirect alone did
not fix it; adding posted WM_ACTIVATE (handler 0x14713686C) and WM_SETFOCUS
(0x1471368E4, calls 0x1471546D0) did. Which of the two messages is needed, and
whether the foreground redirect is needed with them, was not separated.
Separately: everfall-worldd kept the session of a closed client on peer port
27000 and the next client got a connection error until worldd was restarted.
Not tested: two clients at once, the user's devices while in world, right button,
wheel. No wire fields inferred. Evidence: .azoth/logs/manager-inject-1797969639516/ (movement.json,
look.json, actions.jsonl) and .azoth/logs/manager-inject-final-1797970848372/control.json.
