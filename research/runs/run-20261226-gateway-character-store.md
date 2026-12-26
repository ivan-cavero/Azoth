---
id: run-20261226-gateway-character-store
date: 2026-12-26
title: Gateway persists created characters, lists them in getlogininfo and serves the character's own world in the queue
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server:
folder: .azoth/logs/runs/run-20261226-gateway-character-store
findings: [finding-2026-12-25-new-character-prologue-live, finding-2026-12-25-character-creation-live]
---

## Question

After the live new-character runs, can the gateway replace the stand-in character
overrides with a persistent store for validator/create/getlogininfo/list/delete, and
does a created character keep its own `CharacterId`, `PersonaId` and `WorldId` through
the login queue and a gateway restart?

## Setup

- D:/Dev/Azoth shared checkout, gateway sources only (`server/crates/everfall-gateway/**`);
  no live client, no service started, no commit. Existing queue ticket fix was already
  in the working tree.
- `CharacterStore` in `server/crates/everfall-gateway/src/character_store.rs` writes
  `<discovery_dir>/character-store.json` with `characters` (PascalCase
  `CharacterMetadata` records) and `deleted` ids.
- Routes:
  - `POST /prod/game/worlds/{worldId}/characters...` parses
    `CreateCharacterRequest{Name, SkipFtue}`, stores a new UUID4 `CharacterMetadata`
    (`NormalizedName`, `PersonaId`, path `WorldId`, `FtueCompleted = SkipFtue`,
    `IsFreshStart = !SkipFtue`) and answers `{"Character": ...}`.
  - `GET getlogininfo` returns the instance's computed seed character plus the
    stored characters of that persona; stored characters keep their own `WorldId`.
  - `DELETE /prod/game/characters/{id}...` removes the record and remembers the id
    so the default seed stays gone; `GET /characters` lists the seed plus stored
    characters in the old array shape.
  - Queue uses the stored character's `WorldId` when `LoginQueueRequest.WorldId` is
    empty (`LoginQueueRequest.WorldId` still wins when present), and the stored
    `PersonaId`; refresh keeps the same identity as before.
- Logs: `.azoth/logs/runs/run-20261226-gateway-character-store/` (`cargo-test.txt`,
  `cargo-clippy.txt`, `cargo-fmt.txt`).

## Result

- `cargo test -p everfall-gateway`: 41 lib tests + 1 main test passed, 0 failed.
- `cargo clippy -p everfall-gateway --all-targets --all-features -- -D warnings`: clean.
- `cargo fmt -p everfall-gateway -- --check`: clean.
- New tests:
  - `tests::gateway::create_persists_character_and_getlogininfo_lists_it`: create
    answers `{"Character":...}` with the new id, name, normalized name, persona,
    world ...0004, `FtueCompleted=false`, `IsFreshStart=true`; getlogininfo lists the
    seed and the created character; `/characters` includes it; the record survives a
    gateway restart.
  - `tests::gateway::created_character_uses_its_own_world_in_the_queue_and_can_be_deleted`:
    created in world ...0004, queued with empty `WorldId` under a fra-prod host, ticket
    and refresh both return the new CharacterId, world ...0004 (`monarchs-bluffs`) and
    persona; delete returns 200 and removes it from getlogininfo.
  - `tests::gateway::delete_removes_the_default_seed_and_keeps_it_gone_across_restart`:
    deleting the computed seed id keeps getlogininfo `Characters` empty after restart.
- Backwards compatibility: an empty store still serves the computed local seed
  (`11111111-...` / `Azoth_Dev`) on getlogininfo and queue; existing gateway tests
  (including requested-world and region-world queue paths) stay green. The
  `characters.json`, `characters_validator.json`, `getlogininfo.json` and `queue.json`
  overrides still work for the shape harness.

## Not tested

- Live client rerun; no client or service was started or restarted.
- Worldd still replays the captured level-65 open-world baseline and does not read the
  character store, so no FTUE world/map, level 1 spawn, appearance, inventory or
  prologue objectives are served yet.
- Create/validator error response shapes for duplicate or invalid names, appearance
  from `CharacterCreationParams`, Patch/rename, and FTUE queue name (`FTUE000/FTUE`)
  were not added because their wire shapes are unmeasured.
