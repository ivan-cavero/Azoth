---
id: run-20261225-login-character
date: 2026-12-25
title: Login, character list, character creation and test-character deletion in the private client
result: confirmed
build: 97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c
client: private-patched
server: 47d9414f56e61f4022f4fad5a931d3b68c6deb6dcc98b83d7b784ae6733e297e
folder: .azoth/logs/runs/run-20261225-login-character
findings: []
---

## Question

What does login, the world/character list, character creation (appearance, name rules and
visible errors) and deletion of a test character look like on the private client against
the local gateway, and which HTTP requests/responses does the client accept?

## Setup

Private client `97f17df3…` against the existing Rust gateway (`04123cab…`, PID 6324) and
Caddy; world server not started. `EFM_AGENT=en-vivo`. Easy Anti-Cheat absent; no Frida, no
memory write, no server code change. Temporary gateway discovery overrides
(`characters.json`, `getlogininfo.json`) stood in for the missing persistence during
create/list/delete and were removed afterwards. Full report: `.azoth/tmp/prioridad/en-vivo.md`.

## Result

- Launch to character select (A2): process 15:20:54.7Z, channel JSON 15:21:07Z, tokens/creds
  15:21:16Z, configs 15:21:16-18Z, entitlements 15:21:18Z; Space at 15:22:08.3Z triggered
  `getlogininfo` and the menu was visible in ~2 s (75.8 s from launch).
- Character list comes from `getlogininfo` (`worlds` lowercase + `LoginInfoList` PascalCase
  with `Worlds` and `Characters`); polled every 60 s. No `GET /characters` for listing.
- Name UI: min 3, field caps at 15 (silent); "Este nombre es demasiado corto.";
  `Ab_c` gives "Este nombre contiene demasiados números o caracteres no admitidos.";
  letters with accents, digits, space, hyphen, dot and apostrophe accepted in tests.
  Valid names POST `.../characters/validator/jwt/omni` with
  `ValidateCharacterBody{Name}`; `{"valid":true}` accepted after ~2 s.
- Create: POST `/prod/game/worlds/{worldId}/characters/jwt/omni?channelId=…` with
  `CreateCharacterRequest` (CharacterCreationParams base64+zlib JSON, Name, SkipFtue,
  SteamAppId, SteamAuthTicket 2048 chars). The gateway's bare array caused
  `FALLO EN LA CONEXIÓN` and a stuck black screen; `{"Character":{…PascalCase…}}` was
  accepted. Appearance choices changed only the compressed `CharacterCreationParams` blob.
- After accepted create the client enqueued automatically: `LoginQueueRequest` carried the
  new CharacterId and empty WorldId; refresh returned Position=0, QueueName eu-central-1 and
  the old placeholder CharacterId 1111… (gateway bug).
- Delete: menu `Borrar personaje` → modal → `DELETE /prod/game/characters/{id}/jwt/omni`
  (no body) accepted 200; confirm needed a 1500 ms hold in our probes. Test character
  `AbcTest1` (`2222…`) was created and deleted; existing `Azoth_Dev` untouched.

## Not tested

ListWorlds/region dropdown; validator false and server error texts (bad words, duplicate,
length, limits); queue wait screen; real world entry with the new character; all appearance
categories; stock client; Frida/memory.
