---
id: run-20261225-new-character-prologue
date: 2026-12-25
title: New character creation, queue and world entry with the private client; FTUE not played and queue token carries the old CharacterId
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 47d9414f56e61f4022f4fad5a931d3b68c6deb6dcc98b83d7b784ae6733e297e
folder: .azoth/logs/runs/run-20261225-new-character-prologue
findings: [finding-2026-12-25-new-character-prologue-live]
---

## Question

Create a brand-new character through the private client, enter the world with it and follow the
prologue/FTUE into the initial zone. Record the accepted HTTP forms, inputs (0x635, 0xafe), server
messages/state, quests/objectives, inventory/gear, what the server lacks to finish the prologue, and
what must be stored for a future database.

## Setup

- Project D:\Dev\Azoth, private client 97f17df3..., local Rust gateway 04123cab... (release) and
  worldd 47d9414f... (debug), Caddy; EFM_AGENT=prologue-live. Easy Anti-Cheat absent before and after.
- Services were stopped before the run; started with efm services start (gateway PID 18548, world
  PID 22692, Caddy PID 4252) and stopped after closing A.
- Temporary gateway overrides for persistence (the gateway has no character store):
  .azoth/gateway/mock_discovery/characters.json = {"Character": {new CharacterMetadata, CharacterId
  33333333-3333-4333-8333-333333333333, Name NuevoDev, WorldId ...0004, FtueCompleted false,
  IsFreshStart true, NormalizedName nuevodev}} for POST create, and getlogininfo.json listing the old
  Azoth_Dev (1111...) plus NuevoDev. Both removed after the run (61-overrides-final.txt: empty).
- No Frida, no memory read/write, no server code change. UI flow: menu Crear personaje -> ESTANDAR
  -> Si -> intro -> arquetipo default Soldado -> apariencia default -> nombre NuevoDev -> mundo
  Monarch's Bluffs -> Continuar.
- Logs/artifacts: .azoth/logs/runs/run-20261225-new-character-prologue/ (screenshots 10-50, actions.txt,
  39-n98/111/112/113-*.json, 39-n111-CharacterCreationParams.json, 39-traffic-creation-and-entry.jsonl,
  41-worldlog-session-full.txt, 46-Game.log-final, 51-metrics.txt, 52-Game.log-timeline.txt,
  53-traffic-retry.jsonl).

## Result

- Validator: POST .../worlds/000...0004/characters/validator/jwt/omni?channelId=... with
  {"ValidateCharacterBody":{"Name":"NuevoDev"}}; 200 {"valid":true} -> green check (~2 s).
- Create: POST .../worlds/000...0004/characters/jwt/omni?channelId=... with
  {"CreateCharacterRequest":{"CharacterCreationParams":<base64+zlib JSON, 3.3 kB>,"ClientCapabilities":[],
  "Name":"NuevoDev","SkipFtue":false,"SteamAppId":1063730,"SteamAuthTicket":<2048 chars>}}; 200
  {"Character":{...PascalCase CharacterMetadata...}} accepted; the client immediately enqueued the new
  CharacterId 3333... . Decoded params: currency 0, visualsBlob (binary appearance), position 0,0,0,
  currentLevel 0, worldId ...0004; embedded strings NuevoDev, Compania de NuevoDev, PlayerMale, Male,
  face29, skin05, hairstyle10m, facialhair09m, haircolor16, eyecolor12, scar6, tactoocolor1,
  Archetype_Soldier, gloves/shirt/hat/boots/pants.
- Queue: POST /prod/game/login/queue/v2/jwt/omni?... LoginQueueRequest carried
  CharacterId 3333..., WorldId ""; 200 LoginQueueResponse returned CharacterId 1111... (old
  placeholder), WorldId ...0001, WorldName "everfall", RepAddress 127.0.0.1:9000, RefreshInterval 1.
  Refresh POST /prod/game/login/queue/v2/<ticket>/jwt/omni?tokenVersion=10 returned Position 0,
  QueueName "eu-central-1", Token with the same old CharacterId 1111... and world ...0001 everfall.
  Create click to queue ~4 s, to world connection ~5 s, visible world ~16 s.
- World entry: Game.log says Queuing login ... character (3333...) then Character ID: 1111... and
  loading NewWorld_VitaeEterna (not FTUE); registration answered character_id=11111111-...; world log
  actor=00112233445566778899aabbccddeeff. Client logged SocialComponent RequestGetPlayer for empty
  characterId and the known GridTracking RMIDispatch error. HUD showed the captured level-65 state
  (quests Something Rotten..., Un robo inquietante, Regar la semilla, Introduccion a las facciones,
  Los pretorianos desaparecidos, El poder de los dioses), position 9343.196,2787.624; Tab showed
  captured gear/backpack, attributes and weight 86.3/1239.5. There was no FTUE island/prologue.
- Objectives: at 19:31:44.460-467 the client sent msg.objectives-update-tracked-objectives three
  times; server journal: Accepted, Accepted, Corrected(Dropped {duplicates 0, unknown 6}), each with
  retained=[] application=unverified.
- Inputs: channel-1 records were 0x635 only. First idle 19:31:44.907 (len 94, marker none, samples 0),
  then steady 0x635 (body 283/311 bytes, marker 91, samples 5). W 2 s + D 1 s moved the character
  (moving state 82 verbose samples, 19:34:09-19:34:10; positions x 9341.25..9346.26, y 2775.82..2790.10;
  server movement-ready/live/decision authority=client accepted). Inventory Tab and key 1 + left click
  only changed 0x635 payload/marker (99/121/112); no 0xafe QueueAction record was seen in that window.
- Anomaly: world log is silent for peer 27000 from 19:36:02.688 to 19:36:33.409 (30.72 s); client
  logged Unexpected client disconnect transportError 4 at 19:36:12.604 and showed ERROR DE CONEXION
  (4) Reconectando; auto-retry at 19:36:33.692 sent the same new CharacterId 3333... to the queue,
  got the old 1111... token, registered peer 27001 as actor 0a1b... and character 1111..., then client
  logged connection_player_timeout at 19:38:36 (error 52). Clicking OK returned to title. Server
  closed 27000 silent 30 s at 19:37:03 (871 reliable records resent in flight) and 27001 at 19:39:06.
  Cause not measured.

## Not tested

- Server validation/duplicate/name-error responses for validator and create; ListWorlds; FTUE
  world/beach (server has no FTUE content); pressing OK/reconnect flow beyond returning to title.
- 0x635 while actually moving for longer routes; 0xafe skill/interact triggers; quest/NPC dialogue;
  weight sheathed vs unsheathed (secondary, left pending); source of the 30 s silence/disconnect.
