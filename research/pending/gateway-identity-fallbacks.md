---
id: pending-gateway-identity-fallbacks
title: Stop gateway identity and world fallbacks from silently choosing another client
area: identity
priority: normal
state: open
blocked_by:
system:
sources: [research/docs/character-identity.md, server/crates/everfall-gateway/src/identity.rs, server/crates/everfall-gateway/src/registry.rs, server/crates/everfall-gateway/src/routes/queue.rs, run-20261227-login-order-live]
---

One pending item for the gateway fallbacks left unchanged when `efm enter` started
checking the registered character. Ranked by how much harm each silent choice can do.

1. **Caller with no known identity gets instance 1's persona and character** (highest harm:
   another client can receive A's character and crash when both are shown).
   - `identity.rs::persona_for_instance(None|<=1)` -> historical `AZOTH_PERSONA`, and
     `everfall_identity::character_for_instance(None|<=1)` -> `11111111-...` / `Azoth_Dev`.
   - `app.rs::request_instance` returns `None` for a missing/invalid
     `X-Azoth-Instance` or unknown JWT persona; `getlogininfo`, queue and character routes
     then call `persona_for_instance(None)` -> instance 1.
   - `routes/credentials.rs` falls back to `AZOTH_PERSONA`.
   - What should happen instead: require a known instance/persona (header, issued token
     subject or announced login); if it is unknown, return a clear error or allocate a
     fresh distinct identity — never bind the caller to instance 1/A implicitly.
2. **Queue request with no CharacterId picks the instance seed** (can pick A's seed or
   the wrong character for the persona).
   - `routes/queue.rs::resolve_identity`: `character_id = request_character.unwrap_or(&seed_id)`.
   - What should happen instead: require `CharacterId` (or accept the seed only when it
     is explicitly named); validate it belongs to a known persona and return a clear
     error otherwise.
3. **Unknown world/region resolves to another world or hard-coded Azoth defaults**
   (wrong world or world mismatch; least immediate harm, but hidden).
   - `registry.rs::queue_fields`: unknown requested world -> first ACTIVE world for the
     region, then first ACTIVE world globally, then first world of any status, then
     `127.0.0.1:9000` / `AZOTH_WORLD_ID` / `dev`.
   - `registry.rs::getlogininfo_doc` with no regional worlds uses the first ACTIVE world
     globally (or an empty object) and binds the seed to `worlds[0]`;
     `worlds_for_region` returns all worlds for an unknown region; metadata fills missing
     fields with Azoth defaults.
   - What should happen instead: resolve the requested world/region explicitly; if it is
     unknown/unavailable, return a clear error or an explicitly configured fallback (and
     say so in the response/log), never silently choose another region's world or the
     built-in Azoth defaults.

No fallback behavior is changed here; `efm` now reports the server-registered
character, warns when it differs from the slot's seed character, and fails on a
duplicate, untied port or missing registration.

Login turn ownership is now deterministic in efm: one start at a time clears leftover turns,
announces only its own slot, launches, and waits until the gateway claims that turn
(45 s limit, clear login_timeout error that closes the launched client). The gateway still
has no per-request caller identity, so the ranked fallbacks above remain open. A client
returning to the title screen later with no turn still goes through `reserve` with its
saved fallback token (its own instance if it carries one) or the lowest free lease slot
(normally instance 1); the shared profile can therefore still swap/duplicate it.


Live 2026-12-27 ([run login-order-live](../runs/run-20261227-login-order-live.md)): 6/6 fresh pairs got Azoth_Dev and Azoth_Dev_2, B after restart kept its own character 6/6, same-process character screen re-entry kept its character, gateway-down gave a clear error and kill-efm left no turn leak. The fallback conditions above remain open; the shared-token + expired-lease title fallback was not live-run.
