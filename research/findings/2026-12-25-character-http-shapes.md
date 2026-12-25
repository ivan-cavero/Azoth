---
id: finding-2026-12-25-character-http-shapes
date: 2026-12-25
title: The client expects PascalCase JSON for characters, validation, login info and world list, and exact error names
status: current
replaced_by:
evidence: [decompile]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x1474ee560, 0x1474ee710, 0x1474e26d0, 0x1474e35a0, 0x1474e1820, 0x1474e5920, 0x1474e5750, 0x1474e5270, 0x146415610, 0x14641b1b0, 0x1464537f0, 0x142eac8d0]
cards: []
runs: []
source: .azoth/tmp/prioridad/login-personajes.md (static analysis of build 30fe6461)
---

## Measured

Character HTTP routes and bodies built by the client:

- Create: POST /prod/game/worlds/{worldId}/characters with root CreateCharacterRequest and fields
  CharacterCreationParams (string), Name (string), SkipFtue (bool), SteamAppId (int), SteamAuthTicket (string).
  Response must contain Character (CharacterMetadata in PascalCase, e.g. CharacterId, Name, PersonaId, WorldId,
  FtueCompleted, MustRename). Create returns the character id through its RPC callback.
- Validate name: POST /prod/game/worlds/{worldId}/characters/validator with ValidateCharacterBody { Name }.
  The RPC callback returns bool; the exact response body parser is not confirmed.
- Delete: DELETE /prod/game/characters/{characterId}. Patch: PATCH /prod/game/characters/{id}.
- GetLoginInfo: root LoginInfoList with Characters, Worlds, RecommendedWorlds, MaxAccountCharacters and other fields.
  Worlds and CharacterMetadata use PascalCase; the UI also reads lower-case worlds/recommendedWorlds.
- ListWorlds: response root ListWorldsResponseBody with PascalCase Worlds and RecommendedWorlds. The current gateway
  returns camelCase, which may be a latent mismatch.
- Queue: LoginQueueResponse fields include Position, QueueName, TicketId, Token. QueueName is matched against
  DEFAULT000, FTUE000 and FTUE/BEACH90xx locations; the gateway's eu-central-1 is not in that table and so gives an
  empty location. A new character in the official capture went FTUE_V2_CC -> FTUE_V2 -> NewWorld_VitaeEterna with
  QueueName FTUE000.
- Error strings the character creator compares exactly: ALREADY_EXISTS, NameNotAvailableError, NameValidationError,
  NameLengthError, NameUsingBadWordsError. Name-validation states include Valid, TooShort, TooLong,
  InvalidCharacters, BadWords, MultipleSpaces, Throttled.

## For the server

Match the PascalCase roots and fields the parsers read; return CharacterMetadata from create, validate names with
the client's exact error texts, persist create/delete, and do not copy the current placeholder array or {"valid":true}.
The exact min/max name rules and the response body of validate/delete were not found yet.

## Not known

Exact name length/character rules; Validate/Delete/Patch response body and HTTP status handling;
CharacterCreationParams content; what selects FTUE versus open world in 1.460.
