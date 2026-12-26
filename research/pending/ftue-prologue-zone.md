---
id: pending-ftue-prologue-zone
title: Serve the FTUE/prologue and a character's own initial zone
area: world
priority: next
state: open
blocked_by:
system: tutorial
sources: [research/findings/2026-12-25-new-character-prologue-live.md]
---

Finished when a new character (FtueCompleted false, SkipFtue false) enters its own FTUE/initial zone
with its own id, appearance, level 1 state and quests, and can complete the prologue through
objectives/NPC interaction.

## Notes

- Live 2026-12-25 ([finding](../findings/2026-12-25-new-character-prologue-live.md),
  [run](../runs/run-20261225-new-character-prologue.md)): creating NuevoDev (3333...) works with the
  {"Character":...} override and auto-enqueues, but the gateway queue token returns the old
  CharacterId 11111111... and world ...0001 everfall, so the client loads NewWorld_VitaeEterna and
  registers as the old character. Worldd replays the captured level-65 open-world baseline at
  9343.196,2787.624 with six captured quests and default wardrobe; no FTUE_V2/prologue occurs.
  Client UpdateTrackedObjectives x3: Accepted, Accepted, Corrected(Dropped unknown 6); no server
  quest progress. Appearance in CharacterCreationParams is not used by the world server.
- Server fix 2026-12-25 (gateway, tests in
  [run](../runs/run-20261225-new-character-id-gateway-tests.md)): the initial
  `LoginQueueRequest.CharacterId` is used in the queue ticket and its refresh keeps the
  CharacterId/world of the issued TicketId (in-memory per gateway process); a non-empty
  `LoginQueueRequest.WorldId` names the registry world, else the gateway's region-selected
  world is used. Requests without CharacterId still fall back to `character_for_instance`. No
  persistence was added.
- Live fix 2026-12-25 (gateway 74e2264e,
  [run](../runs/run-20261225-new-character-id-live.md)): queue and refresh returned the new character
  44444444-... and region world ...0002 windsward, Game.log showed Character ID 44444444-..., and
  worldd registered character_id=44444444-.... It still loaded NewWorld_VitaeEterna with the captured
  level-65 state; the metadata override world ...0001 was not served.
- Server fix 2026-12-25 (gateway tests in
  [run](../runs/run-20261226-gateway-character-store.md), sources in working tree):
  `CharacterStore` persists created characters at `<discovery_dir>/character-store.json`;
  create returns `{"Character":...}` metadata, getlogininfo merges the instance seed with stored
  characters of that persona, delete removes/tombstones, and `/characters` lists them. Queue now
  uses the stored character's own `WorldId` and `PersonaId` when `LoginQueueRequest.WorldId` is
  empty (explicit request WorldId still wins). Unit tests cover create/list/restart, own-world
  queue + refresh + delete, and seed delete tombstone. Live client not rerun by this task.
- Still missing: worldd still replays the captured level-65 open-world baseline and ignores
  FtueCompleted/SkipFtue and the character's stored world/appearance; no FTUE map/zone, level 1
  spawn/position, inventory/gear or quest state is served; FTUE world/queue selection
  (`FTUE000/FTUE` vs OpenWorld) and objective tracking/NPC steps remain; appearance from
  `CharacterCreationParams` is not stored yet.
