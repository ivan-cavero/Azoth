# Server-verified character identity before spawn

Date: 2026-12-27. Status: **verified identity implemented, off by default (section 7); restore not yet implemented**. This document answers what the
gateway gives the client, what comes back to worldd, what worldd can verify, and the
smallest design that lets worldd know **whose** character is entering before it builds
the spawn record. That verified identity unblocks restoring position, and later inventory
and progress. Plain labels are used throughout: **measured** (bytes/code/fixture/run),
**inferred** (follows from two signals but not measured end to end), **unknown**.

Sources read: gateway character store, queue, character and login-info routes; worldd
registration, session creation, ladder and tick; registration request codec; world-entry
cards; `research/docs/persistence.md` (main checkout, read only); runs
`run-20261225-new-character-id-live`, `run-20261225-new-character-prologue` and
`run-20261226-gateway-character-store`. No real ticket/token value is reproduced here.

## 1. Values the gateway gives the client and what returns to worldd

### 1.1 Gateway → client (HTTPS, before DTLS)

- **Omni tokens** — `POST /games/new-world/tokens` (gateway `routes/omni.rs`):
  `accessToken` and `fallbackToken` (JWT-shaped strings, `alg:none`, three dot parts),
  `expiresIn` (number, 7200), `limitedUseToken` (string), `isNewAccount` (bool),
  `region` (string), `platformAccount{ageGroup,identityType,platform,identityId,personaId}`,
  `account{type,ageGroup,identityId,personaId}`. **Measured in gateway code; decoded
  client parser documented in `omni.rs`.** These tokens are not sent to worldd.
- **Omni credentials** — `GET /prod/credentials/omni` (`routes/credentials.rs`):
  `accessKeyId`, `secretAccessKey`, `sessionToken` (strings), `expiration` (number,
  unix seconds, now + 55 min), `region` (string), legacy PascalCase copies, and
  `personaId`. **Measured in gateway code.** Not sent to worldd.
- **Login info** — `GET /prod/game/getlogininfo/...` (`routes/getlogininfo.rs`,
  `registry.rs`): root `LoginInfoList` object with `Characters[]` of PascalCase
  `CharacterMetadata` (`CharacterId` UUID string, `Name`, `NormalizedName`,
  `PersonaId`, `WorldId` UUID string, `FtueCompleted`, `IsFreshStart`, dates and
  flags) and `Worlds[]`; lowercase `worlds[]` for the dropdown. **Measured live
  (`run-20261225-new-character-id-live`, traffic n=381).** Not sent to worldd.
- **Created character** — `POST /prod/game/worlds/{worldId}/characters...` answers
  `{"Character": CharacterMetadata}` with a new UUID v4 `CharacterId` (36-char dashed
  lower-case string) and `WorldId`; delete answers `{}`. Stored locally in
  `<discovery_dir>/character-store.json` as `characters[]` + `deleted[]`
  (`character_store.rs`). **Measured in code and tests; live create/delete in runs.**
- **Queue / world ticket** — `POST /prod/game/login/queue/v2/jwt/omni...` and refresh
  `.../queue/v2/{ticket}/jwt/omni...` (`routes/queue.rs`):
  - Request `LoginQueueRequest{CharacterId, WorldId, ClientCapabilities[], IsTrialOwner,
    SteamAppId, SteamAuthTicket, ...}` (field names from live traffic n=384).
  - Initial response `LoginQueueResponse` is the flat ticket object: `TicketId`
    (UUID v4 string, 36 chars), `Signature` (string; gateway writes `sig:` plus the
    36-char ticket id = 40 chars),
    `CharacterId` (UUID string), `PersonaId` (string), `WorldId` (string),
    `WorldName` (string), `RepAddress` (string, `ip:port`), `IssueTime` and
    `GenerateTime` (unix seconds), `TokenVersion` (10), `SteamAppId`,
    `SteamUserId`, `AccountAge`, booleans, empty location strings, `RefreshInterval`
    (1 on the immediate path). **Measured in gateway code and live traffic.**
  - Ready/refresh response `LoginQueueResponse{AllowQueueTransfer, EstimatedTime,
    Position (0), QueueName, RecommendedTransferWorldId, RefreshInterval, TicketId,
    Token}`, where `Token` is the full ticket object. `Position=0` is what moves the
    client from `WaitingForQueuedLogin` to `StartREPConnection`. **Measured in
    gateway code, findings `2026-10-29-region-http-bodies-inventory`,
    `2026-12-25-character-http-shapes`, and live traffic n=384/385.**
  - Gateway ticket storage (2026-12-27, section 7): `QueueTickets` is a gateway-memory
    map keyed by ticket id with `character_id`, `persona_id`, `rep`, `world_id`,
    `world_name`, issued/expiry times (30 s TTL from measured entries), kind
    (`Initial|Refreshed`), state (`Active|Superseded`), chain number and redeemed worldd
    id; bounded to 1024 records and expiry-pruned, not persisted across restart. A refresh
    of a known id issues a new `Refreshed` id in the same chain; redeem consumes the
    chain once per worldd process (a different worldd may rebind an unexpired chain). The
    ticket `CharacterId` is resolved from the same characters
    the list endpoint serves (seed, stored, `characters.json` override) and checked
    against persona consistency and world, not account ownership. **Measured in
    `queue.rs` and tests.**

### 1.2 What returns to worldd, and when

The only client → worldd channel is REP over DTLS (after the HTTPS queue). The order is
measured:

1. **DTLS handshake** (UDP to `RepAddress`): server presents a self-signed RSA 2048
   cert (`CN=New World`). **Client certificates are not requested** (`everfall-net/src/server.rs`;
   `SslVerifyMode`/no `CertificateRequest`), so the handshake gives worldd no client
   identity. It produces `Milestone::Connected { peer }` with only the ephemeral UDP
   `SocketAddr`.
2. **Worldd session creation** (`sessions::connect`, on `Connected`): assigns an actor
   GUID from the trial slot list (rotating/reusable) or fallback ladder template, arms the
   ladder, and has **no character id yet**. **Measured.**
3. **Carrier `SM_CONNECT_REQUEST`**: system channel-3 record, no identity. Accepted by
   worldd with the acceptance flight; `handshake_done`. **Measured.**
4. **`RegistrationRequestV3Msg` (wire `0x13`, client → server, first data record)**:
   about 2,750 bytes, sent in first/retry form (may be LZ4 compressed; record payload is
   ~1,115 bytes in the live log). The decoded **identity prefix** is
   (`everfall-wire/src/registration_request.rs`; measured on 1.400 and 1.460):
   - `prelude`: 32 raw bytes; typed marker `00 01 13` at offset 24.
   - `build_tags`: six entries `[tag:u32 BE][len:u8][UTF-8 text]`; tags 0..5 all present.
   - `separator`: 1 byte.
   - `client_signature`: `[len:u8][text]`, shape `sig:<UUID>` (4 + 36 = 40 chars plus
     the length byte = 41 bytes when UUID is dashed).
   - `client_endpoint`: `[len:u8][text]`, measured shape `127.0.0.1:9000`.
   - `world_id`: `[len:u8][text]`, UUID string (1 + 36 = 37 bytes).
   - `character_id`: `[len:u8][text]`, UUID string (1 + 36 = 37 bytes).
   - Everything after `character_id` and later chunks is **not modelled** (pending
     `registration-request-fields.md`); the fixture shows further bytes, including a
     persona-looking ASCII string, but the codec does not name them.
   What worldd actually parses in `everfall-world/src/rep/registration.rs`
   (`registration_identity`): only `session_token()` from `client_signature` (32 ASCII
   hex chars, UUID without dashes) and `character_uuid()` from `character_id` (16 RFC
   bytes). It **ignores `world_id`, `client_endpoint`, build tags and the tail**.
   **Measured in code/fixture.**
5. **`RegistrationResponseMsg` (wire `0x3`, server → client)**: worldd answers; inside
   the same `on_app_data_reported` call it stores `character_id`, calls
   `ladder.seal_spawn_identity(character_id, actor_guid)` (builds the spawn baseline
   with the declared character UUID and slot actor GUID), and arms the ladder. **This is
   the "before it builds the spawn" point.** **Measured in `rep.rs`.**
6. **Post-V3 ladder**: heartbeat `0x15d`, calendar `0x40a`, coatlicue `0x1be`,
   self-identification `0x65c`, spawn point signal `0x651`, client-add `0xa4`, time
   sync `0x14f`, grid tracking `0x18a6`, client-add `0xa4`, level info `0x663`,
   **spawn baseline `0x08`**, emitted state `0x08`. The spawn bytes were already fixed at
   the V3 answer (step 5). **Measured in `ladder.rs` / `rep/pacing.rs`.**

The only potentially gateway-related values worldd sees in `0x13` are therefore:
`client_signature` (shape `sig:<UUID>`; stored as 32-hex `session_token`),
`character_id` (UUID string), and `world_id` (UUID string, currently discarded).
`persona_id`, `TicketId` as a named field, and the ticket `Signature` text are not
separately modelled in `0x13`.

**Key relation — inferred, not yet measured end to end:** the gateway writes ticket
`Signature = "sig:<TicketId>"` and the client V3 `client_signature` has shape
`"sig:<session uuid>"`. The fixture's `client_signature` is a UUID with dashes.
Whether the client copies the queue `TicketId` into `client_signature` (and which of the
initial or refreshed `TicketId` it uses) is **not proved by the files**; the run's queue
evidence redacts `TicketId`/`Signature` and worldd does not log `client_signature`.
This is the main risk of relying on it as the ticket lookup key (section 2).

### 1.3 How the gateway knows the persona today (measured in code)

The gateway does **not** verify an account or a signed token. For every request it
computes `instance = request_instance(headers, path)` (`gateway/src/app.rs`), then
`persona_id = persona_for_instance(instance)` (`identity.rs`):

- `X-Azoth-Instance: N` header wins if present (a plain client header; efm/tests use it);
- otherwise the `X-Nw-Auth`/`Authorization` header is read: `persona_from_headers` decodes
  only the JWT payload `sub` (`base64` + JSON; no signature check; gateway tokens are
  `alg:none`), maps `amzn1.developerPersonaId.instanceN` to N and the historical
  `AZOTH_PERSONA` to instance 1;
- otherwise `/players/amzn1...` path; otherwise the efm announced-login file.

Thus the persona is **declared by the client** (header, unsigned token subject, path, or
local announced file) and `persona_for_instance(Some(1))` is the default. The new queue
check compares the stored `CharacterMeta.PersonaId` (or the computed seed persona) with
that declared persona: it proves **consistency with what the gateway issued for that
persona**, not ownership of an authenticated account. Character creation likewise binds
the new character to `persona_for_instance(instance)`, so a client can create a character
for its declared persona. This is stated so later identity work does not overclaim it.

## 2. What worldd can verify

- **Nothing from DTLS alone:** client cert is not requested; peer address is ephemeral
  and changes on reconnect (measured port changes in `run-20261226-network-cuts`).
  There is no client-provided nonce signed by the gateway in the V3 prefix. A ticket can
  only be **bound to the current DTLS session after worldd has verified it**, by storing
  `peer ↔ verified identity` in worldd memory; binding it earlier would need a new
  client-carried value, which the stock client does not provide in the decoded fields.
- **Self-declared values are not verified:** `character_id` and `world_id` in `0x13`
  are client-chosen strings. The actor GUID is a server slot, not identity. Persona is not
  in the decoded prefix.
- **Ticket checked through a local channel (recommended):** gateway issues a short-lived
  ticket record and stores it (memory today, table later). Worldd receives the V3, takes
  the candidate ticket id from `client_signature` (if the live check confirms it is the
  queue `TicketId`; otherwise see risk), sends `ticket_id + character_id + world_id` to
  the gateway over a loopback channel, and compares the gateway's answer with the V3
  fields before sealing spawn. The gateway is the verifier; worldd does not trust the
  client's claim. This needs no new dependency: gateway is already a local HTTP server; a
  small loopback route (request/response fixed text or JSON) can be called by worldd with
  `std::net::TcpStream`; or the existing HTTP format can carry a fixed line body.
- **Value signed by the gateway:** viable only if the signature or a signed token reaches
  worldd. The client V3 prefix has `client_signature = sig:<session uuid>`; whether that
  is a signature or just the ticket id is unknown. If the ticket id itself were turned
  into a signed token, the client must accept its format as the session uuid (current
  register codec requires a canonical dashed UUID: `is_uuid` in
  `registration_request.rs`), limiting it to 128 bits; and stateless verification still
  cannot enforce single-use without a store. A local check is smaller and directly supports
  the PostgreSQL proposal.
- **Data bound to the DTLS session:** not available from the gateway (separate HTTPS
  process, no DTLS view). Worldd binds the verified identity to the connection after
  verification and enforces one active session per character. A stolen ticket is a bearer
  value: the first connection to redeem it wins; one-session policy limits damage.

**Main risk (stated plainly):** the exact field in the client's `0x13` that carries the
gateway ticket id is **inferred** (`client_signature` `sig:<uuid>`), not yet measured
equal to the queue `TicketId`. If it is a client-generated session UUID unrelated to
the ticket, worldd has no ticket lookup key in the decoded message; it would only have
`character_id`/`world_id` (self-declared). The observe-only delivery now decodes and
retains V3 `world_id` and validates `CharacterId` at queue issue (consistency only,
section 1.3). The live diagnostic in section 7 settles the equality; until it does, the
gate does not exist and entry is observe-only. If `ticket-match=none`, restoration
stays off and we look for a measured value that the client carries; no trusted
alternative is known today (do not fall back to redeeming by declared world/character).

## 3. Smallest design that works on one PC today

Recommended: **gateway-issued, short-lived, single-use entry ticket, verified by worldd
through a loopback gateway route**, with identity compared against the V3 before the
spawn baseline is sealed. No new dependencies, no database yet, same shape as the
PostgreSQL proposal.

- **Who issues:** `everfall-gateway`, in the queue route, when the ready response
  (`Position = 0`) is returned for a character. Validate at issue time:
  `LoginQueueRequest.CharacterId` exists in the same characters the list endpoint
  serves (seed, stored, `characters.json` override), is not in `deleted`, and belongs
  to the request persona (or the computed seed character for that instance); `WorldId`
  is the character's world (or the queue's chosen world) and points to our worldd's
  world. Mint `TicketId` as a dashed UUID-v4-shaped value from OpenSSL `rand_bytes`
  exposed by `everfall_net::random_bytes`. Refresh issues a new `Refreshed` id in the
  same chain (the earlier id stays `Superseded`, still recognized for compare/redeem).
  Store the ticket record in gateway memory with `character_id`, `persona_id`,
  `world_id`, issue/expiry (30 s measured TTL), chain and redeemed worldd id.
- **Who stores / expiry:** gateway memory now (behind the existing mutex map); expiry is
  gateway wall clock, 30 s measured and configurable constant, checked on redeem. A
  consumed ticket stays as a tombstone until expiry so a replay gets "already used"
  rather than "unknown". After expiry it is removed/ignored. Later PostgreSQL: one
  `entry_tickets` table keyed by `ticket_id`, columns `character_id, world_id, persona_id,
  issued_at, expires_at, consumed_at, consumed_by`, with one atomic
  `UPDATE ... WHERE ticket_id=? AND expires_at>now AND (consumed_by IS NULL OR consumed_by=?) RETURNING ...
  ` fitting the proposal's "brief one-use authorization".
- **Who verifies / local channel:** `everfall-worldd` before seal, with a loopback
  request to gateway on a **separate loopback listener** (not the main port Caddy
  forwards), e.g. `POST /prod/game/local/entry/compare` now and a future compare/single-
  use redeem after the live result, with a custom header so a web page cannot call it.
  Fixed simple body of three 32-hex UUIDs so worldd needs no `serde_json` dependency:
  `ticket_id` (32 hex from V3 session token), declared `character_id` (16 bytes),
  declared `world_id` (16 bytes). Gateway compares with the ticket record. Worldd
  accepts only if the ticket/character/world match (another player's character or another
  world is rejected before spawn), marks session verified, binds identity to `peer`,
  and only then seals spawn / applies saved place / seeds movement. On gateway
  unreachable or malformed response: reject before spawn (fail closed); if
  `ticket-match=none`, restoration stays off and we look for a measured value the client
  carries; no trusted alternative is known today.
- **Single use / replay / stolen ticket:** first redeem sets `consumed_by = worldd
  instance`; a second redeem for the same instance while the ticket is valid is answered
  with the same identity only for reconnect, or rejected if considered reuse; a different
  worldd process (after worldd restart) may rebind within expiry because the old process
  is gone (single-use per worldd process instance; one active session per character is
  still enforced). A stolen ticket presented while the owner is active is a second entry
  for the same verified character: policy below. After the owner leaves, the bearer can
  re-enter as that character until expiry (ticket is a bearer value; 30 s limits it).
- **Two sessions of the same character at once:** **refuse** the second while the first
  is active (mark the new peer rejected before spawn, log; do not disturb the old
  session). Reason: a replay/stolen ticket cannot kick the real player; matches the
  persistence proposal ("rechazar doble entrada activa"). If the old session is already
  gone (silence close) the new one enters normally. If a reconnect races the 10 s silence
  close, worldd retires the old only when its DTLS/silence close arrives; tests must cover
  both orderings; an alternative is replace, but that lets a stolen ticket take over.
- **Reconnecting after a network cut:** client keeps the same in-memory ticket/session
  UUID and reconnects over DTLS after ~10 s silence without re-queuing (measured in
  `run-20261226-network-cuts`: old Closed then new Connected 2 s later). A reconnect
  more than 30 s later repeats the old session UUID, so expiry rules must be designed
  for that (do not assume a fresh ticket or reject solely because 30 s elapsed). Worldd
  keeps a short-lived `redeemed_tickets` cache (`ticket_id -> identity, expires_at`) in
  memory; on a later V3 with the same ticket in the same worldd process it reuses the
  cached identity if the character has no active session, without asking the gateway
  again. Refuse active duplicate as above. If the ticket was never redeemed, normal
  gateway check runs.
- **Gateway restart:** gateway loses unused tickets and its in-memory queue identities;
  a client still in queue before redeem gets reject on redeem and must queue again (new
  ticket from restarted gateway; CharacterStore survives). Worldd sessions already
  verified continue (worldd holds identity) and reconnects use worldd's redeemed cache;
  a new entry after gateway restart needs a new ticket, which works once gateway is up.
- **Worldd restart:** sessions, verified identities, redeemed-ticket cache and places are
  lost (persistence across restart out of scope for position). Client auto-reconnect
  presents the consumed ticket to the new worldd; new worldd has no cache, so it asks the
  gateway. Gateway redeems again only when `consumed_by` names a previous worldd
  instance and the ticket is unexpired, rebinding to the new instance; after expiry the
  client must go through queue again. A fresh queue ticket also works. This keeps
  single-use per worldd process, and bounds replay to the 30 s ticket.

## 4. Development and test modes without a gateway

Make the identity source an explicit typed mode; never silently fall back in production.

- **Production `Verified`:** worldd is started with the gateway local address (for
  example `EVERFALL_IDENTITY_GATEWAY=127.0.0.1:PORT` or CLI). Every entry must carry a V3
  ticket and pass redeem; gateway down/timeout rejects before spawn. Startup fails loudly
  if the mode is not configured (or default config is `Verified` with the local address).
- **Unit tests:** a `TicketVerifier` trait injected into `Sessions` / registration path;
  tests use a fake verifier (accept, forged, expired, reused, wrong character/world) with
  no network. A test constructor can create `Verified` sessions with a fake ticket; no
  env vars. Place restoration tests use verified identity `(world_id, character_id)`, not
  actor slots.
- **Simulated client / no gateway:** explicit mode `Declared` exposed by a test/dev
  constructor or an explicit `--identity-mode declared` CLI flag on worldd, and tagged in
  the log (`identity=declared`); it is not the default and is not selected by a missing
  gateway address. It records that the identity is unverified; production config must name
  `verified`. Unit tests for `Declared` assert its explicit constructor/flag only.

## 5. Ordered implementation steps (small, testable)

1. **V3 identity decode/retain** — `server/crates/everfall-wire/src/registration_request.rs`,
   `everfall-world/src/rep/registration.rs`, `rep.rs`, `rep/report.rs`.
   Return `session_uuid`/32-hex token, `character_id`, `world_id` from the decoded
   registration prefix; carry them on the V3 answer outcome until worldd decides. Test:
   `v3_registration_exposes_session_character_and_world` (fixture), plus malformed/missing
   world test; no ticket validation yet.
2. **Gateway ticket record + issue-time consistency check** — `gateway/src/routes/queue.rs`,
   `character_store.rs`, `registry.rs`, tests in `gateway/src/tests/gateway.rs`.
   Add expiry/chain fields, require CharacterId in the list sources / belongs to
   persona / not deleted, world matches. Consistency only, not ownership. Tests cover
   seed, second instance, stored, override, prologue, deleted and empty CharacterId.
3. **Gateway loopback compare, then redeem when the gate exists** — new
   `gateway/src/routes/entry.rs`, separate loopback listener in `server.rs`,
   `settings.rs` (route docs test). Fixed body/response, no new dependency. The
   observe-only delivery has only non-consuming compare; redeem is added with the gate.
   Tests include valid/forged/expired/other-character/other-world and header/loopback.
4. **Worldd verifier client + pre-spawn gate** — new `worldd/src/identity.rs`,
   `sessions.rs`, `rep.rs` (defer seal until verifier answer), `inbound.rs`, `config.rs`.
   Implement loopback HTTP client with `std::net::TcpStream`; compare ticket identity
   with V3; reject before sealing spawn. Tests with fake verifier + local fixture gateway:
   `verified_ticket_identifies_character_before_spawn`,
   `forged_expired_reused_and_other_players_character_reject_before_spawn`,
   `gateway_unreachable_rejects_before_spawn`, `spawn_uses_verified_character_id`.
5. **One active session per verified character + reconnect** — `worldd/src/sessions.rs`,
   `identity.rs`, `control.rs`/tick retirement. Refuse active duplicate; redeemed cache;
   bind `peer <-> (world_id, character_id)`; retire old on silence as today. Tests:
   `same_character_second_session_refused_while_active`,
   `reconnect_after_silence_reuses_cached_identity`,
   `replayed_or_stolen_ticket_cannot_create_two_sessions`.
6. **Verified place storage/restoration** — `worldd/src/sessions.rs`,
   `sessions/movement.rs`, `everfall-world/src/ladder.rs` (already delivered components).
   Key saved accepted place by `(world_id, character_id)` from verified identity, not
   actor slot or declared id; enable in `Verified` production; apply before seal.
   Tests: reverse return, recycled actor, no-movement entry/exit, rejected input,
   invalid fallback, variable equipment (already exist; add identity-keyed equivalents).
7. **Explicit dev/test modes** — `worldd/src/config.rs`, `main.rs`,
   `sessions/test_support.rs`. Add `Verified`/`Declared` mode with explicit flag and
   startup failure rules; tests that missing gateway in production fails closed and
   `Declared` is only explicit.
8. **Records** — update cards/finding for V3 identity fields and gateway ticket when
   measured live; link this pending item. Run records check/checks all.

## 6. Smallest live check (files cannot settle it)

At most two clients, preferably one client and local logs; redact ticket values in output.

1. One client enters the world through the gateway with temporary logging of the queue
   `TicketId` (initial and refreshed) and the worldd decoded V3 `session_uuid`,
   `character_id`, `world_id` (compare internally; print only equal/not-equal).
2. Confirm whether V3 `client_signature` = the refreshed (or initial) queue `TicketId`,
   and whether V3 `character_id`/`world_id` match the ticket; this settles the main risk.
3. Cut only that client's UDP for >10 s so it auto-reconnects; record whether the new V3
   repeats the same `session_uuid`/ticket id and whether old Closed precedes new
   Connected (measured before, to be rechecked with actual ticket values). Optionally add
   a second client to observe the leave/enter, but identity check needs one.
4. Also observe whether V3 repeats the same ticket after worldd restart or re-queues;
   this validates the restart rule.

Not tested until live: equality of V3 session UUID and queue TicketId, exact fields used
by client on refresh, reconnect repetition, and which of initial/refresh ticket the
client sends. **Implementation step 4 should wait for step 1 of this check if the client
does not carry the ticket id.**

## 7. Implementation status: verified identity, off by default (2026-12-27)

Entry behaviour is still unchanged: no refusal and no restore. The live check
`run-20261227-identity-ticket-match` measured V3 `client_signature` carrying the refreshed
queue ticket in 3/3 entries (A, B, A fresh process; character/world match yes); same-process
menu re-entry was not measured. The gate is now off/observe/enforce, default off.

- **Ticket ids:** gateway ticket ids are dashed UUID-v4-shaped values from OpenSSL
  `rand_bytes` exposed as `everfall_net::random_bytes`. Gateway depends on everfall-net;
  `check_rust_boundaries` allows everfall-gateway as the second dependent and keeps
  `openssl::` only in everfall-net.
- **Gateway check:** separate loopback listener only while `EVERFALL_IDENTITY_COMPARE`
  is set; requires `X-Everfall-Identity-Compare: 1`, `X-Everfall-Identity-Secret`
  (from `EVERFALL_IDENTITY_SECRET`, never logged, constant-time compare), exact Host and
  body `ticket=<32hex>` + optional `worldd=<16hex>`. Compare returns the bound character
  and world non-consumingly; redeem consumes the chain once per worldd process and returns
  `ok`/`unknown`/`expired`/`reused`. Occupied port logs a warning and gateway stays up
  with no listener. Client-declared char/world are not in the request; worldd compares
  them with the response.
- **Modes:** `EVERFALL_IDENTITY_MODE=off|observe|enforce` (default off).
  - off: no worker/check.
  - observe: non-consuming compare, log only, no VerifiedCharacter.
  - enforce: redeem; on success builds `VerifiedCharacter` from bound char/world (private
    constructor in worldd identity) and stores it on PeerState; on failure/expired/reused/
    mismatch/timeout stores none and entry continues without restoring. No clean refusal is
    measured; continuing cannot hang. Entry bytes are unchanged in off and observe (and
    enforce).
  - Worker: one thread, queue 4, 250 ms overall deadline, bounded response; main loop
    drains results with try_recv and applies only to same peer generation/V3 registration.
- **Expiry/reuse:** TTL 30 s from measured entries; refreshed id is the measured V3 value;
  initial/refreshed share a chain and either works (earlier Superseded). Redeem writes the
  worldd process id on the chain: same worldd -> `reused`; another worldd may rebind an
  unexpired chain. Retransmitted V3 is processed once (no second check). Reconnect after
  >30 s in the same worldd uses the in-memory cache of the latest verified UUID per
  (world, character) after comparing declared char/world to cached values; it is dropped
  90 s after the session ends (measured close-to-reconnect: 2.1 s network cut, 62.8 s idle
  menu re-entry; 90 s covers 62.8 s with ~27 s margin) and holds at most 256 entries,
  evicting ended entries and refusing a new entry when all 256 are connected. Second connection with the same ticket while the
  first lives skips cache (another live peer has UUID) and same worldd gets `reused`, so
  the second gets no VerifiedCharacter. Gateway restart loses tickets: verified worldd
  sessions/cache keep reconnecting, new entries need fresh queue. Worldd restart loses
  cache: a new worldd process may rebind an unexpired chain, otherwise expired/old UUID
  continues unverified until fresh queue.
- **Remaining gap - ownership:** persona at issue remains client-declared (section 1.3):
  stored character/persona/world consistency, not authenticated account ownership. Real
  ownership needs a signed authenticated persona/account identity at queue issue bound into
  the ticket. On a private server with trusted friends this is safe against stale, guessed,
  replayed, wrong-character/world tickets and accidental cross-character use; a malicious
  friend editing headers can still claim another instance persona.
- **Not done:** VerifiedCharacter-keyed position/inventory restore; one-active-session
  policy; same-process menu re-entry live measurement.

The live observe/enforce procedure and attack list are in
`research/pending/character-identity.md`.
