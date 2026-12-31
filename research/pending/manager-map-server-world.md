---
id: pending-manager-map-server-world
title: Turn the Everfall Console map into a live server-world map
area: client-manager
priority: later
state: dropped
blocked_by:
system:
sources: [platform/client-manager/README.md, platform/client-manager/src/view/map.rs, platform/client-manager/src/chart.rs, platform/client-manager/src/server.rs]
---

Finished when the Map page can show every kind of server entity where the server says it is, with its
state, timers and actions, without the manager guessing anything it was not told.

## Today

Supported from the world server's existing log lines, read by `src/server.rs`:

- **Players.** Position from `input: verbose state=… x=… y=… yaw=… pitch=… (peer 127.0.0.1:PORT)`
  (the character's feet are 3 units ahead of the camera and 0.5 to its right), connection from
  `Connected` and `Closed: …` / `close_notify` / `movement-disconnect: …`, actor from
  `session actor=…`, character name from `remote-actor enter actor=… name=…` (only when another
  client is near), view range from `aoi: radius=… ready_actors=…`, and rejected movement from
  `movement-held: …` / `movement-desync: …` cleared by `movement-decision: action=accept`.
- **Map model and layout.** Marks are keyed by `EntityKind` + `EntityId` (`src/chart.rs`); today
  the only kind is `Player`. Layers carry their own visibility: `Paths` and `Views` can be
  switched off in the toolbar, `Players` stays on. The side panel lists entities and shows the
  selected one's details. The camera uses world x to the right and y up, with pan, wheel and keys,
  zoom, fit-all, a grid, a scale bar and world coordinates under the pointer. A place older than
  3 s is marked stale (dashed ring, "last heard …"); an entity without a place is listed but never
  drawn at an invented spot.

## What the server must log or expose

For every entity kind below the server needs a stable id and its own world coordinates in the same
x/y plane, plus a server timestamp on every entry. A snapshot of current entities (on connect, or a
read-only query) and append-only change lines are enough for the manager to follow without guessing.
Entities that are private to a player must say so, so the map shows only what that client could see.

| Kind | Fields and events the server must provide |
| --- | --- |
| **Resource nodes** | node id; resource/template id; x, y, z; state `available` or `depleted`; respawn delay and `ready_at` on the server clock; spawned/depleted/ready events. |
| **Items and world objects** | object id; item id, count and quality; x, y, z; owner/visibility (shared or per player); state on ground / taken / in use; `spawned_at` and `expires_at`; pickup/despawn events with who took it. |
| **NPCs** | actor id; NPC/template id; name and title; faction/kind; x, y, z, yaw; activity (idle, walking, vendor, trainer, quest …); interaction options; spawn and despawn events. |
| **Mobs** | actor id; species/template id; level; x, y, z, yaw; motion/animation state; health, shield and stamina only if the player can see them; aggro/target actor id; alive/dead; respawn timer; throttled movement and spawn, aggro, damage, death, despawn events. |
| **Spawn timers** | spawner/POI id; what it spawns (kind + template id); position or area id; min/max interval; state `empty`, `active`, `depleted`; `next_spawn_at` in server time (or a base timestamp plus remaining seconds); last spawn time; events on spawn, kill and depletion. The manager only counts down from server time; it never invents a timer. |
| **Interactables and control points** | object/territory id; kind (chest, door, station, fast travel, shrine, fort, territory); x, y, z; owner/faction; state (open/closed, locked, captured); available actions; interaction result events. |
| **World and server state** | world id/name, server build, uptime, tick and loaded regions, so the map can say which world and moment it shows. |

**Actions from the map** (interact, spawn, despawn, teleport, pause, restart a service) need more than a
log: a guarded request/response channel or command endpoint on the world server, authenticated for the
local operator, that validates a named entity id and action and logs the accepted or rejected result.
Clicking a mark must only ever select or ask; it must not send a write by itself.

## Out of scope today

- No server changes in the map task: the manager only reads what is already logged (players) and does
  not draw placeholders for kinds the server does not report yet.
- No interaction or server-control commands from marks until the guarded endpoint exists.
- No terrain, minimap art, game assets or z-axis camera; the chart stays a schematic 2D x/y plane.
- No timers computed from client observations and no stale entity silently left looking live.

## Order when the server data exists

1. World server writes the snapshot/change lines or endpoint for one kind (spawners and resource nodes
   are the smallest useful pair).
2. Manager adds a parser, an `EntityKind` variant and its layer toggle; the existing selection panel
   and stale rule apply unchanged.
3. Only after a kind's data is verified live, its readable actions are added through the guarded
   endpoint.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
