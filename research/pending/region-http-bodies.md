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
