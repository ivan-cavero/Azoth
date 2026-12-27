# Status

Everfall is a private New World server. This page says where it stands and the one
next step. Numbers: `tools\blood.ps1 records report`. Everything left to do:
`tools\blood.ps1 records pending`.

## What works (checked 2026-12-26)

- The Rust server (`server/`, binary `everfall-worldd`) takes a 1.460 client from
  character select into the world, with a fixed 20 ms tick.
- The player walks, and the server checks speed and teleports.
- Two clients play at once, each with its own actor. One can be frozen without
  touching the other, and they draw each other where they stand.
- **A duplicate character login no longer crashes a client**: one live session per character and serialized announced logins, validated live with 6 fresh pairs and 10 min with two real clients + sim ([run](research/runs/run-20261227-leave-crash-fix-validation.md)).
- **Each client shows the other as they are**: steps, runs, attacks, block, crouch, lying down, jumps, dodges,
  climbs, falls, inventory and the weapon in the hand come from the player's own actions, 90 to 180 ms late at a steady 20 frames per second.
  In the open the place is mostly within 0.2 u ([run](research/runs/run-20261224-movement-set.md)).
- **Others see the animations of the weapon a player holds**, of every kind ([run](research/runs/run-20261225-weapon-animations.md)).
- **A player changes its gear while it plays**, from a small backpack of its own with perks we choose, and the
  other sees it ([run](research/runs/run-20261225-change-gear.md)).
- **A player who leaves disappears from the other screen**, and comes back once ([run](research/runs/run-20261226-live-stop-removal.md)).
- **A player sent to the menu for inactivity, or who loses the network, enters again** without restarting the game
  ([idle](research/runs/run-20261226-idle-reentry.md), [cuts](research/runs/run-20261226-network-cuts.md)).
- **Everfall Console** (`efm`): Clients, Preview (all clients), Map, Server and Sessions; service control.
- **Internal web** (`platform/intranet/`): progress, stability/error-rate and server-health charts
  (peak players, tick latency), dictionary, records, search and JSON endpoints for AI.
- The gateway and world list come from the Rust gateway; no Python service is needed.

## What does not

- Others do not see a player swim, aim, shoot or reload, and every dodge looks like that of a medium load:
  [remote-motion-actions-gaps](research/pending/remote-motion-actions-gaps.md).
- With the camera held close by a wall the place is about 1 u off until the player stops
  ([camera-distance](research/pending/camera-distance.md)). Buildings have no height data.
- Fresh real pairs swapped A/B characters in 4/6 runs; the 1500 ms living-session rule that should stop the
  swapped B-return kick loop is unit-tested only, not live-tested ([character-identity](research/pending/character-identity.md)).
- A third player cannot enter ([third-actor](research/pending/third-actor-entry-stuck.md)), and a player who returns
  starts at the spawn point ([position](research/pending/reentry-position-not-kept.md)).
- Items are not kept: they start again at each entry. All players have the same face and level.
- Everything was measured on a private patched copy, not on the stock client.

## Goal now

One complete server, system by system. Every goal, in order and with checks: [ROADMAP](research/ROADMAP.md).

## Next step, in this order (updated 2026-12-27)
1. Live-test the 1500 ms one-session rule, finish swapped login (4/6 pairs), then live test verified identity ([character-identity](research/pending/character-identity.md)).
2. Beside it, faster research and tests: tooling, scenarios, inspector, one simulated client checked against a real one.
3. Entering and coming back without getting stuck ([loading-stuck](research/pending/loading-stuck.md)), then movement
   and equipment ([movement-set](research/pending/movement-set.md), [gaps](research/pending/remote-motion-actions-gaps.md)).
4. A zone with a test creature ([zone-test-mob](research/pending/zone-test-mob.md)).
5. Only then real combat ([server-side-hits](research/pending/server-side-hits.md)).
Later: load tests, zones and layers, Linux, our own launcher.

## Rules for this phase

- The server sends only bytes that have a name and a reason in a concept card.
- Never send a datagram because a capture contained it.
- One step at a time. What was measured goes to `research/`, not here.
