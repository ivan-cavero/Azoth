---
id: run-20261225-new-character-id-live
date: 2026-12-25
title: New character enters the world with its own CharacterId through the fixed gateway queue
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 74e2264e02a1e6b791f14be6fc02daeb9527995cecf6e1de9a6464c2ac07b8eb
folder: .azoth/logs/runs/run-20261225-new-character-id-live
findings: [finding-2026-12-25-new-character-prologue-live]
---

## Question

With the fixed gateway (queue takes the requested CharacterId/world and keeps them on
refresh), does a newly created private-client character with a different CharacterId enter
through the queue as that id and the correct region world, and does the world server register
that id instead of the old 11111111-... placeholder?

## Setup

- Project D:\Dev\Azoth. Private client 97f17df3... (EAC absent; no Frida), fixed Rust gateway
  74e2264e... (release, manual PID 14372 on 127.0.0.1:18080), worldd 47d9414f... (debug, PID
  28012, log .azoth/logs/world.log), temporary Caddy config
  21-Caddyfile-18080.json (PID 25936). GRW.exe PID 26676 held 8080 and was left alone.
- Client A was already running at the character menu (PID 9080), holder free. EFM_AGENT
  new-character-id-live took the holder and drove the UI: Crear personaje -> ESTANDAR -> Si ->
  intro skipped with space -> Soldado (default) -> appearance defaults -> name NuevaCheck ->
  Continuar -> world Everfall -> Continuar. actions.txt has each posted input.
- Temporary gateway overrides (removed after the run): .azoth/gateway/mock_discovery/characters.json
  returned CharacterMetadata{CharacterId 44444444-4444-4444-8444-444444444444, Name NuevaCheck,
  WorldId ...0001, FtueCompleted false, IsFreshStart true}; getlogininfo.json listed the old
  Azoth_Dev 1111... and world Everfall ...0001.
- Artifacts: 20-override-*.json, 21-Caddyfile-18080.json, 25-menu.png, 27-39 UI screenshots,
  42-world.png, 43-traffic-since-baseline.jsonl, 44-queue-evidence.txt (+ copied payloads),
  45-worldlog-registration.txt, 46-worldlog-session.log, 47-Game.log, 48-49 status/cleanup.

## Result

- Create (traffic n=383): POST /prod/game/worlds/00000000-0000-4000-8000-000000000001/characters/jwt/omni
  with CreateCharacterRequest{Name NuevaCheck, SkipFtue false, ...}; 200 Character.CharacterId
  44444444-4444-4444-8444-444444444444 (override), WorldId ...0001. Game.log:
  "Queuing login for world () and character (44444444-4444-4444-8444-444444444444)".
- Initial queue (traffic n=384): POST /prod/game/login/queue/v2/jwt/omni?channelId=...&tokenVersion=10
  with LoginQueueRequest{CharacterId 4444..., WorldId ""}; 200 LoginQueueResponse CharacterId
  44444444-4444-4444-8444-444444444444, WorldId 00000000-0000-4000-8000-000000000002, WorldName
  "windsward", RepAddress 127.0.0.1:9000, RefreshInterval 1. Not the old 1111... / everfall ...0001.
- Refresh (traffic n=385): POST /prod/game/login/queue/v2/<ticket>/jwt/omni?tokenVersion=10 200;
  Token CharacterId 44444444-4444-4444-8444-444444444444, WorldId ...0002, WorldName "windsward" -
  same identity as the enqueue. Windsward is the gateway registry world for region gru-prod (client
  shows SA East); character metadata override still had WorldId ...0001 (fra-prod), so serving the
  character's own WorldId remains the open persistence/world-selection work.
- Client and world: Game.log "LogEnvironmentString: Character ID: 44444444-4444-4444-8444-444444444444".
  World log 22:33:11Z: session actor=00112233445566778899aabbccddeeff (peer 127.0.0.1:27000);
  "registration answered: character_id=44444444-4444-4444-8444-444444444444". No 1111... registration.
  Client reached in_world at 9343.196,2787.624 (42-world.png); still loaded NewWorld_VitaeEterna and
  the captured level-65 HUD/quests, and Game.log still logs RequestGetPlayer for empty characterId.
  FTUE/prologue did not run.

## Not tested

- Persistence for create/getlogininfo/delete (overrides stood in); character-owned state and FTUE
  world/queue selection/prologue.
- Non-empty LoginQueueRequest.WorldId path live: the client sent WorldId ""; the fixed non-empty
  world selection is covered by the gateway unit test, not this live run.
- Server error shapes, Frida/probes, or anything on GRW.exe (foreign process left running).
