---
id: pending-character-identity
title: Verify which character is entering before the spawn
area: identity
priority: normal
state: open
blocked_by:
system: world-entry
sources: [research/docs/character-identity.md, run-20261225-new-character-id-live, run-20261225-new-character-prologue, run-20261226-gateway-character-store, run-20261227-identity-ticket-match, run-20261227-login-order-live, run-20261227-one-session-per-character, run-20261227-identity-observe-live]
---

Finished when worldd knows the character's server-verified identity before sealing the
spawn baseline, rejects forged, expired, reused and another player's tickets before
spawn, and position, inventory and progress can be keyed by (world_id, character_id).

## Announced-login race fixed (2026-12-27)

- The shared-character real-client crashes came from two concurrent title-screen
  `/tokens` claims both removing `next-logins/1` on Windows; both got instance 1 /
  `Azoth_Dev`. Fixed in `identity.rs` by serializing `take_announced_login` with a
  static mutex; concurrent regression test and evidence are in
  `run-20261227-instance-character` and
  `finding-2026-12-27-announced-login-race-shared-character`. Gateway unknown/missing
  persona fallbacks (persona/character/world) remain documented there.

## Live closure and open follow-ups (2026-12-27)

- Live validation of 08d88527 + ba7a91cf on origin/main ba7a91cf
  ([run](../runs/run-20261227-leave-crash-fix-validation.md),
  [isolation](../runs/run-20261227-leave-crash-isolation.md)): duplicate-character rule and own-character
  skip hold; 6 fresh pairs + 10 min two real + sim no crash. Temporary untracked worlds.json put all on
  world 001 for validation; no code switch added.
- Login order live ([run](../runs/run-20261227-login-order-live.md), origin/main 8a261293):
  6/6 fresh pairs got the right characters A Azoth_Dev / B Azoth_Dev_2 and world registrations
  matched; B after restart kept Azoth_Dev_2 6/6 with no duplicate loop; B same-process character
  screen re-entry kept its character; gateway down gave a clear fast error; killing efm during a
  B start left no turn leak. Swapped login closed. The title-screen fallback with shared saved
  token and expired lease was not live-tested.
- One session per character 6d3296fe live ([run](../runs/run-20261227-one-session-per-character.md)):
  living A + 30 sim retries on A's character gave 30/30 duplicate-refused with A unaffected; a
  refused real client showed Popup_OnConnectionFail_MainMenu, retried every ~2.1 s (18 refusals per
  trial) and entered by itself 0.94/1.76 s after the holder left; A minimised 2 min had longest
  inbound gap 53 ms. A 5 s cut resumed; a 15 s cut exposed open defect
  [reconnect-without-v3](../pending/reconnect-without-v3.md).
- Observe live ([run](../runs/run-20261227-identity-observe-live.md)): 5/5 entries reported
  ticket-match=refreshed, character-match=yes, world-match=yes, verified=no, elapsed_ms=0: A, B,
  A same-process menu re-entry, A after 15 s cut via menu, and A after 5 min menu idle.
- Open: live enforce run (observe only so far) and the verified-ticket one-session/enforce yield
  rule; position/inventory restore keyed VerifiedCharacter.
## What is implemented (2026-12-27)

- **Measured fact:** in three real entries (A, B, A fresh process after menu), V3
  `client_signature` carried the refreshed queue ticket id; character and world matched
  (`run-20261227-identity-ticket-match`, ticket-match=refreshed, character-match=yes,
  world-match=yes, elapsed_ms=0). Same-process menu re-entry measured in run-20261227-identity-observe-live.
- **Ticket ids:** dashed UUID-v4-shaped ids from `everfall_net::random_bytes`
  (OpenSSL `rand_bytes`); gateway depends on everfall-net only; `check_rust_boundaries`
  allows everfall-gateway as the second documented dependent and keeps openssl out of
  the gateway.
- **Gateway check:** separate loopback listener only while `EVERFALL_IDENTITY_COMPARE` is
  set (for example `127.0.0.1:8081`; not Caddy's main port). Requires custom header
  `X-Everfall-Identity-Compare: 1`, shared secret header
  `X-Everfall-Identity-Secret: <secret>` from `EVERFALL_IDENTITY_SECRET` (never logged),
  and exact Host `<listener ip:port>`. Body: `ticket=<32hex>` (the V3 session UUID) and
  optional `worldd=<16hex>` process id. Response returns the character and world bound to
  the ticket; the client's declared values are not sent and are only compared by worldd.
  `compare` is non-consuming; `redeem` consumes the chain once per worldd process. If
  the listener port is occupied, gateway logs a warning and stays running with the check
  unavailable.
- **Worldd modes:** `EVERFALL_IDENTITY_MODE=off|observe|enforce` (default off), with
  `EVERFALL_IDENTITY_DIAGNOSTIC=<gateway loopback ip:port>` and
  `EVERFALL_IDENTITY_SECRET=<same secret>` required for observe/enforce.
  - **off:** no worker, no check.
  - **observe:** compare (non-consuming), compare bound values with V3 declarations and
    log only; no VerifiedCharacter stored; entry bytes unchanged.
  - **enforce:** redeem (single-use); on success a `VerifiedCharacter` is built from the
    gateway-bound character/world (never from declared ids) and stored on the session.
    On guessed/expired/reused/mismatch/timeout, no VerifiedCharacter is stored; entry
    **continues without restoring** (no clean refusal is measured; continue never hangs
    entry and leaves bytes unchanged). Entry bytes are also unchanged in enforce.
- **Non-blocking:** one worker, bounded queue 4, 250 ms overall HTTP deadline, response
  cap 512 B/body 256 B; tick only enqueues; results drained with `try_recv` in the main
  loop. A late result only attaches to the same peer generation and V3 registration.
- **Expiry and reuse design:**
  - Initial queue ticket TTL 30 s (measured queue->V3 max ~2.2 s). Client refreshes
    before V3; V3 carries the refreshed id. Both ids share one chain; either can be
    compared or redeemed, the earlier stays Superseded.
  - Redeem marks the whole chain with the worldd process id. Same worldd asking again
    gets `reused`; a different worldd process may rebind an unexpired chain (worldd
    restart within TTL).
  - Retransmitted V3: RepSession answers/processes V3 once; duplicates do not answer
    again or submit a second check; existing VerifiedCharacter stays.
  - Reconnect repeating an old session UUID after >30 s (same worldd process): old peer
    is gone (10 s close), worldd's in-memory cache keeps only the latest verified UUID per
    (world, character), matches V3 declared values and reuses the cached VerifiedCharacter
    without calling gateway. The entry is dropped 90 s after the session ends (measured
    close-to-reconnect: 2.1 s network cut, 62.8 s idle menu re-entry; 90 s covers the
    longest with ~27 s margin), is bounded to 256 entries, evicts ended entries first,
    and refuses a new entry when all 256 are connected so a connected player is not evicted.
    An old UUID is not a cache hit while the
    character has a newer one, connected or recently disconnected.
  - Second connection with the same ticket while the first lives: cache is skipped while
    another live peer holds the UUID; same worldd redeem returns `reused`; second
    connection gets no VerifiedCharacter (first keeps its identity). One active verified
    session policy is not yet implemented; a later rule can complete this.
  - Gateway restart: tickets lost; already verified worldd sessions and the cache (until
    its retention limit) survive (reconnects in same worldd still verify); new entry needs
    a fresh queue ticket.
  - Worldd restart: cache lost; new worldd id can rebind an unexpired redeemed chain;
    after TTL expiry a reconnect repeating old UUID gets `expired` and continues without
    VerifiedCharacter until a fresh queue.
- **Remaining gap - account ownership:** at issue time persona is still client-declared
  (`X-Azoth-Instance`, unsigned JWT `sub`, path or announced-login file; section 1.3).
  Character existence/persona/world are consistent with that declared persona, not proof
  of the account. Real account ownership needs an authenticated, signed persona/account
  identity bound to the token at queue issue and verified by gateway/worldd. Safe on a
  private server with trusted friends for: stopping stale/wrong/other-character/world
  tickets, replay, and accidental cross-character use; a malicious friend who edits
  client headers can still claim another instance's persona.
- **Not done:** restore of position/inventory keyed by VerifiedCharacter; one active
  session per verified character; live enforce run.
- **Duplicate live sessions (2026-12-27):** inside one worldd the key is the character alone. A
  living session (last inbound datagram <=1500 ms ago) stays and a newcomer is refused; a session
  silent >1500 ms is dead and is replaced at once. There is no enforce yield exception: any living
  session, verified or unverified, stays at V3. With verification off (or an unverified timed-out
  session) a stranger can occupy a character only while its owner is away (silent >1500 ms), and
  while the stranger stays alive the returning owner is refused. **Condition blocking enforce:**
  because the ticket check arrives after the V3 answer, enforce still needs a rule that lets a
  verified newcomer replace an unverified living session only after its check succeeds; without it
  a stranger without a ticket can hold a character and refuse its verified owner. Ticket replay
  one-active-session policy is the separate pending item above.

## Live procedure

Set the same secret and port in the shell that starts `efm` so gateway and worldd inherit
them. Choose a free loopback port other than gateway 8080 (example 8081).

Observe:
```powershell
$env:EVERFALL_IDENTITY_COMPARE = "127.0.0.1:8081"
$env:EVERFALL_IDENTITY_SECRET = "change-me-local-secret"
$env:EVERFALL_IDENTITY_MODE = "observe"
$env:EVERFALL_IDENTITY_DIAGNOSTIC = "127.0.0.1:8081"
efm services start
efm start A
efm enter A
Select-String -Path .azoth\logs\world.log -Pattern 'identity: '
```
Expected gateway log `[gw] identity compare listening 127.0.0.1:8081` (if occupied:
`[gw] warning: identity compare listener unavailable ...`, gateway still runs and check
is unavailable, observe logs `status=failed`). Expected world line:
`identity: mode=observe status=ok ticket-match=refreshed character-match=yes world-match=yes verified=no elapsed_ms=0`.
Entry bytes are unchanged.

Enforce: same settings with `$env:EVERFALL_IDENTITY_MODE = "enforce"`; after
`efm services start` / `efm enter A`, expected:
`identity: mode=enforce status=ok ticket-match=refreshed character-match=yes world-match=yes verified=yes elapsed_ms=0`
on first entry; reconnect after >30 s in the same worldd logs
`identity: mode=enforce status=cache-hit verified=yes elapsed_ms=0`. A wrong/guessed/
expired/replayed ticket logs `verified=no` and entry continues without restoring.
Never print the secret, ticket or UUIDs.

## Acceptance criteria (next)

- VerifiedCharacter used by position/inventory restore keyed (world_id, character_id),
  with one-active-session policy for verified characters.
- Same-process menu re-entry live measured and observe run recorded; enforce live run pending.
- Real account ownership design if the trusted-friends limitation is insufficient.
