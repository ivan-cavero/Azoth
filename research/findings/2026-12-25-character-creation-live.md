---
id: finding-2026-12-25-character-creation-live
date: 2026-12-25
title: Live character creation accepts min 3 and max 15 characters, needs {"Character":...} and the list comes from getlogininfo
status: current
replaced_by:
evidence: [live]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: []
functions: []
cards: []
runs: [run-20261225-login-character]
source: run-20261225-login-character
---

## Measured (private client 97f17df3, Spanish UI, local Rust gateway; world server stopped)

- Launch to character select took 75.8 s in a clean run: channel JSON +12.3 s, tokens and creds +21.3 s,
  configs/entitlements +23.3 s, then a Space press triggered getlogininfo and the menu appeared in about 2 s.
- The character list comes from LoginInfoList.Characters in getlogininfo; it is polled every 60 s. The client
  never called GET /characters to list. The world/region selector comes from worlds and LoginInfoList.Worlds;
  ListWorlds was not called in this run.
- Name UI rules: minimum 3 characters; the field silently truncates at 15; "Este nombre es demasiado corto."
  and for Ab_c "Este nombre contiene demasiados números o caracteres no admitidos." (underscore rejected).
  Accented letters, digits, single space, hyphen, dot and apostrophe were accepted in tests. Local errors send
  no HTTP. Locally valid names POST to .../characters/validator/jwt/omni with ValidateCharacterBody {Name},
  and the gateway's {"valid":true} was accepted as green.
- Create: POST .../worlds/{worldId}/characters/jwt/omni?channelId=... with CreateCharacterRequest
  (CharacterCreationParams base64+zlib JSON with appearance, Name, SkipFtue=false, SteamAppId, SteamAuthTicket).
  Appearance changes only change the compressed blob. The bare array from the current gateway causes
  "FALLO EN LA CONEXIÓN" and a stuck black screen; {"Character":{...PascalCase...}} was accepted and the client
  enqueued automatically with the new CharacterId.
- Queue: LoginQueueRequest sent the new CharacterId and empty WorldId; the refresh returned Position=0,
  QueueName eu-central-1 and the old placeholder CharacterId 1111... in Token (gateway bug).
- Delete: menu Borrar personaje -> modal (confirm needed a 1500 ms hold in our probes) -> DELETE
  /prod/game/characters/{id}/jwt/omni without body; 200 accepted. Test character AbcTest1 (2222...) was
  created and deleted; existing Azoth_Dev was untouched.

## For the server

Persist characters and serve them in LoginInfoList.Characters; return {"Character": CharacterMetadata} on
create; enforce 3..15 characters and the allowed character set, and keep exact error names; use the new
CharacterId and world in the queue token. ListWorlds and the false/error validator shapes were not measured.
