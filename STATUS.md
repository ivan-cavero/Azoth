# Status

Everfall is a private New World server. This page says where it stands and the one
next step. Numbers: `tools\blood.ps1 records report`. Everything left to do:
`tools\blood.ps1 records pending`.

## What works (checked 2026-12-25)

- The Rust server (`server/`, binary `everfall-worldd`) takes a 1.460 client from
  character select into the world, with a fixed 20 ms tick.
- The player walks, and the server checks speed and teleports.
- Two clients play at once, each with its own actor. One can be frozen without
  touching the other, and they draw each other where they stand.
- **Each client shows the other as they are**: steps, runs, attacks, block, crouch, lying down, jumps, dodges,
  climbs, falls, inventory and the weapon in the hand come from the player's own actions, 90 to 180 ms late at a steady 20 frames per second.
  In the open the place is mostly within 0.2 u ([run](research/runs/run-20261224-movement-set.md)).
- **Others see the animations of the weapon a player holds**, of every kind ([run](research/runs/run-20261225-weapon-animations.md)).
- **A player changes its gear while it plays**, from a small backpack of its own with perks we choose, and the
  other sees it ([run](research/runs/run-20261225-change-gear.md)).
- **Everfall Console** (`efm`): Clients, Preview (all clients), Map, Server and Sessions; service control.
- **Internal web** (`platform/intranet/`): progress, stability/error-rate and server-health charts
  (peak players, tick latency), dictionary, records, search and JSON endpoints for AI.
- The gateway and world list come from the Rust gateway; no Python service is needed.

## What does not

- Others do not see a player swim, aim, shoot or reload, and every dodge looks like that of a medium load:
  [remote-motion-actions-gaps](research/pending/remote-motion-actions-gaps.md).
- With the camera held close by a wall the place is about 1 u off until the player stops
  ([camera-distance](research/pending/camera-distance.md)). Buildings have no height data.
- A client crashed 122 ms after another player rejoined; a client back at the menu after its AFK
  timeout cannot re-enter until restarted. Clean `efm close` removed the session, but the
  other client [still drew the body 38.75 s later](research/runs/run-20261226-live-close-rejoin.md)
  ([client-rejoin-crash](research/pending/client-rejoin-crash.md),
  [menu-reenter-stuck](research/pending/menu-reenter-stuck.md),
  [peer-close-ghost](research/pending/peer-close-ghost.md)).
- Items are not kept: they start again at each entry. All players have the same face and level.
- Everything was measured on a private patched copy, not on the stock client.

## Goal now

One complete server, system by system, starting with movement:
[movement-set](research/pending/movement-set.md). Zones, layers and 10,000 players come later
([server-capacity](research/pending/server-capacity.md)).

## Next step, in this order (agreed 2026-12-25)
1. The load worked out by the server, and the dodges by load: now all look medium ([movement-set](research/pending/movement-set.md)).
2. Others see aim, shots and reload of ranged and magic weapons ([gaps](research/pending/remote-motion-actions-gaps.md)).
3. A client that stays at the loading screen ([loading-stuck](research/pending/loading-stuck.md)).
4. A player's panel in the console ([manager-player-inspector](research/pending/manager-player-inspector.md)).
5. Study, then one piece for abilities, cooldowns and reloads ([server-side-abilities](research/pending/server-side-abilities.md)).
6. The first real hit: a sword on an enemy that stands still ([server-side-hits](research/pending/server-side-hits.md)).

In the background: the [map of the whole client](research/pending/client-map.md).

## Rules for this phase

- The server sends only bytes that have a name and a reason in a concept card.
- Never send a datagram because a capture contained it.
- One step at a time. What was measured goes to `research/`, not here.
