---
id: finding-2026-12-25-new-character-prologue-live
date: 2026-12-25
title: A new character enters the world as the old queue CharacterId with the captured level-65 state; FTUE is not played
status: current
replaced_by:
evidence: [live]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x635, 0xafe, 0x651, 0x65c, 0x663]
functions: []
cards: []
runs: [run-20261225-new-character-prologue]
source: run-20261225-new-character-prologue
---

## Measured (private client 97f17df3, Spanish UI, local gateway 04123cab, worldd 47d9414f, EAC absent)

- Accepted HTTP forms: validator POST
  /prod/game/worlds/{worldId}/characters/validator/jwt/omni?channelId=... with
  ValidateCharacterBody{Name} -> 200 {"valid":true}; create POST
  /prod/game/worlds/{worldId}/characters/jwt/omni?channelId=... with
  CreateCharacterRequest{CharacterCreationParams (base64+zlib JSON), ClientCapabilities:[],
  Name, SkipFtue:false, SteamAppId:1063730, SteamAuthTicket (2048 chars)} -> 200
  {"Character":{PascalCase CharacterMetadata}}; queue POST
  /prod/game/login/queue/v2/jwt/omni?channelId=...&tokenVersion=10 with LoginQueueRequest
  {CharacterId, ClientCapabilities:[], IsTrialOwner, SteamAppId, SteamAuthTicket, WorldId:""} and
  refresh POST /prod/game/login/queue/v2/{ticketId}/jwt/omni?tokenVersion=10 with
  {ClientCapabilities:[]} -> 200 LoginQueueResponse.
- Creation params decoded: currency 0, visualsBlob (binary appearance), position {0,0,0},
  currentLevel 0, worldId ...0004; embedded strings name, "Compania de NuevoDev", PlayerMale, Male,
  face29, skin05, hairstyle10m, facialhair09m, haircolor16, eyecolor12, scar6, tactoocolor1,
  Archetype_Soldier, gloves/shirt/hat/boots/pants.
- Gateway identity/world bugs: the create response returned new CharacterId 3333... and the client
  enqueued 3333..., but the gateway queue token hardcoded the old placeholder CharacterId
  11111111-... and world ...0001 everfall (from the registry) while create/getlogininfo used world
  ...0004 Monarch's Bluffs. The client logged Character ID 1111..., the client loaded
  NewWorld_VitaeEterna instead of an FTUE map, and world registration recorded character_id 1111...
  The client also logged SocialComponent RequestGetPlayer for empty characterId.
- The world server replays the captured actor/player state on every entry: spawn 9343.196,2787.624,
  level 65, captured tracked-quest HUD (six quests), default wardrobe inventory (Tab: weight
  86.3/1239.5, attributes, gear) and ignores FtueCompleted/SkipFtue. The new character is therefore
  already in the open-world town; no FTUE_V2 island, prologue steps, NPC interaction or quest updates
  occur.
- Objectives: client sent UpdateTrackedObjectives 3 times; server journal Accepted, Accepted,
  Corrected(Dropped unknown 6), retained=[]; no server objective response/progress.
- Inputs: channel-1 0x635 only (idle ~30 Hz with 283/311-byte body, marker 91, samples 5; moving
  after W/D with samples 5, idle 5227/moving 82 verbose samples); server accepted client
  movement/position (x 9341.25..9346.26, y 2775.82..2790.10). Inventory Tab and key 1 + left click
  only altered 0x635 marker/payload; no 0xafe QueueAction was observed.
- Anomaly: 30.7 s world-log silence (19:36:02.688-19:36:33.409) preceded client transportError 4
  (19:36:12.604) and reconnect; peer 27001 re-registered the old CharacterId, timed out at
  connection_player_timeout (error 52) at 19:38:36; 871 reliable records piled up in flight.

## For the server (and persistence)

- Return queue/login token CharacterId = the selected/created character, and WorldId/WorldName from
  the character (or FTUE queue world), not the placeholder. Use the same persona/character id on
  getlogininfo, queue token, Game.log and registration. Return QueueName the client table knows
  (FTUE000/FTUE or the chosen world) and persist create/getlogininfo/delete (overrides were only a
  stand-in).
- To finish the prologue/FTUE the server needs actual FTUE world selection/spawn (FTUE_V2/FTUE
  queue), character-owned level/position/inventory/equipment/objectives/appearance from
  CharacterCreationParams + DB, the FTUE quest/objective state, NPC/interaction/quest responses, and
  tracked-objective state that understands the client's IDs (currently 6 unknown dropped). At present
  only captured open-world baseline replay exists.
- Data to store/serve: CharacterMetadata fields (CharacterId, Name, NormalizedName, PersonaId,
  WorldId, Created/Modified/NameModified dates, FtueCompleted, IsFreshStart, rename/transfer flags),
  appearance (visualsBlob strings), character state (worldId, position, level, quests/objectives,
  inventory/gear/perks, coins, attributes), queue ticket CharacterId/world/QueueName, actor GUID
  session mapping, and objective tracking state.

## Update, 2026-12-25 (server fix, tests only)

- Gateway fix: queue and token take `LoginQueueRequest.CharacterId` (empty/missing still falls back
  to the per-instance placeholder); refresh keeps the CharacterId/world of the ticket issued at
  enqueue (in memory, not persisted); a non-empty `LoginQueueRequest.WorldId` selects that registry
  world, otherwise the gateway's region world. Tests verify a new CharacterId 3333... is returned on
  initial queue, refresh and world registration and is not the old 1111... id
  ([run](../runs/run-20261225-new-character-id-gateway-tests.md)). Not yet checked live again.
- Still open: gateway persistence for create/getlogininfo/delete, character-owned state, FTUE
  world/queue selection and prologue/objectives.

## Update, 2026-12-25 (live fix confirmed)

- Live rerun with gateway 74e2264e: UI creation returned new CharacterId 44444444-...; initial queue
  and its refresh both returned CharacterId 44444444-... and WorldId ...0002 windsward (the gateway's
  region world for gru-prod/SA East, not the old everfall ...0001), and world registration answered
  character_id=44444444-.... Client logged Character ID 44444444-... and entered the world
  ([run](../runs/run-20261225-new-character-id-live.md)). The temporary character metadata override
  still said WorldId ...0001, so the server does not yet serve a character's own WorldId; the client
  still loaded NewWorld_VitaeEterna with the captured level-65 baseline and no FTUE/prologue.

## Not known

- Server error response shapes for validator/create/duplicate/name errors; ListWorlds; FTUE world
  ids/map; cause of the 30 s world-log silence and reconnect timeout; 0xafe trigger.
