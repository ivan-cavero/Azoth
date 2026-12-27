---
id: run-20261227-instance-character
date: 2026-12-27
title: Why two real clients sometimes entered with the same Azoth_Dev character
result: confirmed
build: 5b5ff6b73dafa8f9c5b47e0fb929002d15f6a8bb4cd0e29b0c3f74f28459dee9
client: private-patched
server: e24ecb3df6d35c1c15d5bf3353a7f41f64a8ceb6b250f5adadc452b779841ad8
folder: .azoth/logs/runs/run-20261227-instance-character
findings: [finding-2026-12-27-announced-login-race-shared-character]
---

## Question

Why did real client B sometimes enter with A's character (11111111-... Azoth_Dev) while
20 later clean cycles had Azoth_Dev and Azoth_Dev_2? Follow efm instance/persona/login
files, gateway instance resolution/seeds/queue, and what the game remembers between runs;
find every similar silent gateway fallback (persona, character, world).

## Setup

Analysis read-only on the main checkout (no live client, no service or file changes there).
Evidence: gateway redacted traffic log `.azoth/gateway/traffic.jsonl.1` and world slices
under the two runs; no tokens, tickets or account data are quoted. Code and fix in a new
detached worktree at origin/main 214bf094.
No game client or efm run; gateway debug binary SHA-256 5b5ff6b7..., worldd debug
binary SHA-256 e24ecb3d... (same worktree with the gateway fix). Both clients in the
past runs were private-patched 1.460 97f17df3.

## Result

### Cause: Windows concurrent announcement claim gave both clients instance 1

1. `efm start A` writes empty `.azoth/gateway/mock_discovery/next-logins/1`; `efm start B`
   writes `next-logins/2` (`platform/client-manager/src/client.rs::announce_login`).
2. Both game clients exchange Omni tokens automatically at the title screen before
   `efm enter` presses anything. Gateway HTTP is one thread per connection, so the two
   POST `/games/new-world/tokens` run concurrently.
3. `identity.rs::take_announced_login` read the same waiting list [1,2] in both threads,
   sorted oldest first, then called `fs::remove_file(path).ok()?`. On Windows two
   concurrent `remove_file` calls on one path can both return Ok (measured 1764 of 2000
   paired races). Both threads therefore returned Some(1); file 2 stayed unused.
4. `app.rs` token route passed announced "1" as `header_instance` to
   `InstanceRegistry::reserve`; the header branch returns 1 without deduplication, so
   both responses got instance 1, historical persona
   `amzn1.developerPersonaId.fc906c07-42a2-2dd1-f59f-9c56cf4f212c` and historical
   fallbackToken. Later `getlogininfo`/characters/queue map that persona to instance 1's
   seed character `11111111-1111-1111-1111-111111111111` / `Azoth_Dev`.
5. Evidence: at 2026-12-26T21:16:04Z both `/tokens` entries have persona historical;
   getlogininfo at 21:16:18Z and 21:16:38Z both list Azoth_Dev 11111111-...; world slice
   `1a2-world-slice.log` answers both peers (27000 at 21:16:22.1939623Z, 27001 at
   21:16:41.4547915Z) with character_id=11111111-1111-1111-1111-111111111111. Same for
   the 20:55 pair and the 00:34:45 setup pair. Good pair 21:28:01Z tokens got one
   historical and one `amzn1.developerPersonaId.instance2`; getlogininfo 21:28:36Z
   listed Azoth_Dev_2 0a3b7422-...; world/setup at 00:34 vs 00:39 same split.
   Exact excerpts are in `evidence.txt` in this run folder.
6. Regression test reproduces the wrong character first: concurrent
   `take_announced_login` with files 1,2 got [1,1] and both character 11111111-... in
   round 0 before the fix.

### Bad vs good starts

- Same order (`efm start A`, `efm start B`, then `efm enter A`, `efm enter B`) and same
  scripts; both pairs were fresh processes. No profile wipe or difference: `temp-a` and
  `temp-b` are reused directories and savedata is shared by every client. Forced-kill
  bad pairs at 20:55/21:16 and good pair at 21:27 shared gateway PID 7064 and same
  efm/profile; observer comparison good M1/B1 and bad M2 setup all restarted services
  the same way. Direct `efm enter` only presses Play/space from the title/menu; the
  character was already fixed by the title-screen `/tokens` exchange. No clone folders
  are used by this manager (one private Bin64, per-slot TEMP). Difference is the race:
  when tokens calls overlap in the claim, both remove file 1; when serialized, one gets
  1 and the other 2.

### Gateway fallbacks found (persona, character, world)

- Persona: `identity.rs::persona_for_instance(None|<=1)` returns historical
  `AZOTH_PERSONA` (instance 1); `app.rs::request_instance` returns None for invalid/missing
  header or unknown JWT persona and routes then call `persona_for_instance(None)` ->
  instance 1; `credentials.rs` falls back to historical persona when no persona/path/
  override; `InstanceRegistry::reserve_at` treats unknown/absent fallback token subject
  as a fresh lease (lowest free slot, lone caller gets 1) and poisoned mutex gets 1.
- Character: `everfall_identity::character_for_instance(None|<=1)` returns
  11111111-... and name default; used by `registry.rs::seed_character`/`characters_for`,
  `characters.rs` placeholder/list seed, and `queue.rs::resolve_identity` when
  `CharacterId` is missing (`request_character.unwrap_or(seed_id)`). Unknown explicit
  CharacterId already errors `unknown-character`; missing one silently takes seed 1.
- World: `registry.rs::queue_fields` falls from unknown requested worldId/region to
  first ACTIVE world (named or global), then first world of any status, then defaults
  `127.0.0.1:9000`, AZOTH_WORLD_ID, "dev"; `registry.rs::getlogininfo_doc` with no
  regional worlds uses first ACTIVE world globally or an empty world object and binds
  the seed to `worlds[0]`; `worlds_for_region` returns all worlds for unknown region;
  world/login metadata fill missing id/name/region/address with Azoth defaults.
- Observed cause was not the unknown-instance fallback: both callers explicitly got
  announced instance 1. The fallbacks above remain as documented behavior.

### Fix and checks

- `server/crates/everfall-gateway/src/identity.rs`: static `ANNOUNCED_LOCK: Mutex<()>`
  held by `take_announced_login`, so the read/sort/remove claim is one atomic step in the
  gateway; first caller gets 1, second gets 2.
- Test `concurrent_announced_logins_get_distinct_instances_and_characters` in
  `tests/identity.rs`: 100 concurrent rounds, asserts distinct characters/instances
  [1,2]. Added before the fix: failed round 0 with [1,1] / 11111111-...; after fix:
  `cargo test -p everfall-gateway concurrent_announced_logins_get_distinct_instances_and_characters`
  passed 1/1.
- Server workspace (only Rust workspace touched): `cargo fmt --check` exit 0;
  `cargo clippy -j 4 --workspace --all-targets -- -D warnings` exit 0;
  `cargo test -j 4 --workspace` 623 passed, 0 failed.

## Not tested

- No live game client or efm start after the fix (other agent holds the main checkout);
  serialized claim is covered by the concurrent unit test and source path.
- No efm change: `efm enter` does not report the entered character and does not fail on
  duplicate character (cause is in gateway).
- No change to the historical unknown-instance fallbacks; only the concurrent duplicate
  claim was fixed.