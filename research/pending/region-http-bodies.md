---
id: pending-region-http-bodies
title: Recover the region HTTP bodies we never captured
area: gateway
priority: normal
state: open
blocked_by:
system:
sources: [research/atlas/meanings.md:77]
---

Finished when each route has a body derived from the client's parser or from a capture.

## Notes

- flow.region.captured-body: worlds/list, characters list/create, validator (envelope and verdict key) and link/unlink identity have no captured body. Capture from official servers, or derive from client parsers. State when collected: Row says these have no captured body; no later capture was found. An official capture is the direct route. (`research/atlas/meanings.md:77`)

## Progress (2026-12-25)

- Done (static, build 30fe6461, [finding](../findings/2026-12-25-character-http-shapes.md)): client parsers give the
  expected roots and fields: CreateCharacterRequest, Character, ValidateCharacterBody, LoginInfoList,
  ListWorldsResponseBody (PascalCase), DELETE /prod/game/characters/{id}, and exact error strings. The current
  gateway returns camelCase for worlds/list and placeholder array/{"valid":true} for characters.
- Not checked: exact Validate/Delete/Patch response bodies and status codes, the name min/max/character rules and
  CharacterCreationParams content; the official HTTP capture was not made in this session.
- Next question: find the parser/structure of Validate and Deactivate responses and the local name validation rules
  (follow 0x14643b1b0 / 0x1474ee710 / 0x142eac8d0), and confirm FTUE versus open world choice in 1.460.
- Live 2026-12-25 ([finding](../findings/2026-12-25-character-creation-live.md), [run](../runs/run-20261225-login-character.md)):
  getlogininfo lists characters and worlds (polled 60 s); create needs {"Character":...} PascalCase (bare array
  triggers connection-error popup and stuck black screen); validator {"valid":true} accepted; UI name min 3,
  truncates at 15, allows accents/digits/single space/hyphen/dot/apostrophe but not underscore; DELETE without
  body accepted 200; queue refresh returns the old CharacterId and eu-central-1 (gateway bugs).
- Not checked: ListWorlds call, validator false and server error bodies, queue wait screen, real entry with a new
  character, Patch/rename, FTUE vs OpenWorld.
- Next question: what does the client accept from the validator when invalid, and from create/delete errors?
  Live: try a duplicate/invalid/too-long server response and the region dropdown (ListWorlds); then a new character
  entry and queue with Position>0.

- Live prologue 2026-12-25 ([finding](../findings/2026-12-25-new-character-prologue-live.md),
  [run](../runs/run-20261225-new-character-prologue.md)): accepted bodies observed end to end:
  validator ValidateCharacterBody{Name} -> {"valid":true}; create CreateCharacterRequest with
  ClientCapabilities:[], CharacterCreationParams (base64+zlib JSON), Name, SkipFtue:false,
  SteamAppId 1063730, SteamAuthTicket 2048 chars -> {"Character": CharacterMetadata PascalCase};
  queue LoginQueueRequest{CharacterId,ClientCapabilities:[],IsTrialOwner,SteamAppId,SteamAuthTicket,
  WorldId:""} and refresh {ClientCapabilities:[]} -> LoginQueueResponse Position 0, QueueName
  eu-central-1, Token with old placeholder CharacterId 11111111... and world ...0001 everfall.
  Client accepted all; CharacterCreationParams decoded (currency 0, visualsBlob, position 0, level 0,
  worldId ...0004, embedded appearance/Archetype_Soldier strings).
- Not checked: server validator false / create duplicate/name-error bodies and status codes, delete
  errors, ListWorlds response; QueueName table / FTUE000 vs open world; Queue wait screen.
- Next question: capture/derive exact validator false and create/delete error envelopes the client
  displays, then ListWorlds/FTUE queue world selection.
