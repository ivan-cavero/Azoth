---
id: pending-manager-player-inspector
title: Click a player on the console's map to see what the server knows of it
area: client-manager
priority: normal
state: open
blocked_by:
system: admin
sources: [user request 2026-12-25]
---

On the map of the Everfall Console a click on a player opens a panel, live, with what the server holds:

1. Worn items with icon and name, the weapon in the hand, and the load.
2. The backpack: items, quantities, weight, places used of 500.
3. Position, posture, what its body does, stamina, delay of its connection.
4. Later, when the server has them: health, loaded shots, cooldowns, effects.

How: the server gives one player on request, when a panel is open, and not all of them every second. Reading must never
hold the world tick. Names and icons come from the catalogue the intranet uses.

Only to look. Giving or taking items is not wanted for now (owner, 2026-12-25).
Local only, as the console is today.

## Progress

- 2026-12-26: Console inspector reads every field the existing world log already carries and the map side panel shows a scrollable per-player panel. No server change and no live run.
- Files: `platform/client-manager/src/server.rs` (new parsed fields: `character_id`, `last_ms`, `height`, `motion`, `remote_at_ms`, `movement` summary/decision/load gate; `efm players` JSON gains them through `Serialize`), `platform/client-manager/src/view/map.rs` (sections Identity/Place/Movement/Vitals/Items; tests for the view model), `platform/client-manager/src/main.rs`, `platform/client-manager/src/demo.rs` (demo player fields).
- Tests in `platform/client-manager`: `cargo test` (100 passed, 15 e2e passed, 5 ignored), `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`.
- Read from: world log lines `registration answered: character_id=...`, `session actor=...`, `remote-actor enter/move/motion`, `movement-ready`, `movement-live`, `movement-held/desync`, `movement-decision`, `movement-simulation-summary`, `aoi:`, `input: verbose`; session files and client port map remain the slot/client source.
- Explicitly unknown because no source exposes them yet (grey `Unknown` rows with a help note): posture, equip load, health, stamina, score, worn/held items, backpack, weight. The server wardrobe knows outfit/load but the log does not write them; no per-player server state endpoint exists yet.
- Remains: server must log or serve outfit/load, posture, vitals, effects and backpack (and a one-player-on-request endpoint per this item); then add icons/names from the intranet catalogue and verify live with both clients.
