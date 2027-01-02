# Status

Everfall is a private New World server. This page says where it stands and the one
next step. Numbers: `tools\blood.ps1 records report`. Everything left to do:
`tools\blood.ps1 records pending`.

## What works (checked 2026-12-28)

- The Rust server (`server/`, binary `everfall-worldd`) takes a 1.460 client from character select into the world, with a fixed 20 ms tick.
- The player walks, and the server checks speed and teleports.
- Two clients play at once, each with its own actor. One can be frozen without touching the other, and they draw each other where they stand.
- **Characters are unique and each client keeps its own**: 6/6 fresh pairs got the right characters (not swapped); announced logins are serialized; refused clients retry ~2.1 s and enter when the place frees; tickets matched refreshed 5/5 in observe, including same-process menu, cut and 5 min idle ([order](research/runs/run-20261227-login-order-live.md), [one session](research/runs/run-20261227-one-session-per-character.md), [observe](research/runs/run-20261227-identity-observe-live.md)).
- **Every admitted player gets a usable actor GUID**: live bit-flip 4/4 and six generated actors entered; odd/zero configured GUIDs are refused and generated ones are even ([parity](research/runs/run-20261227-actor-guid-parity.md)).
- **Each client shows the other as they are**: steps, runs, attacks, block, crouch, lying down, jumps, dodges, climbs, falls, inventory and the weapon in the hand come from the player's own actions, 90 to 180 ms late at a steady 20 frames per second. In the open the place is mostly within 0.2 u ([run](research/runs/run-20261224-movement-set.md)).
- **Others see the animations of the weapon a player holds**, of every kind ([run](research/runs/run-20261225-weapon-animations.md)).
- **Other players' weapons, casts, shots, reloads, dodges and lunges match live** ([run](research/runs/run-20261228-final-live.md)); the greatsword put-away fix came after that run and is not seen live.
- **A player changes its gear while it plays**, from a small backpack of its own with perks we choose, and the other sees it ([run](research/runs/run-20261225-change-gear.md)).
- **A player who leaves disappears from the other screen**, and comes back once ([run](research/runs/run-20261226-live-stop-removal.md)).
- **A player sent to the menu for inactivity, or who loses the network, enters again** without restarting the game ([idle](research/runs/run-20261226-idle-reentry.md)). After a 15 s cut it comes back by itself and can walk about 5 s later ([run](research/runs/run-20261228-slow-network-entry-live.md)).
- **A server-owned turkey** spawns in zone, walks, resets, shows PAVO's Vitals bar; `efm creature damage N` and reset change/restore it ([run](research/runs/run-20261231-creature-live.md), [test9](research/runs/run-20270101-turkey-test9.md), [test13](research/runs/run-20270101-turkey-test13.md)).
- **Everfall Console** (`efm`): Clients, Preview (all clients), Map, Server, Sessions and Arsenal (places, routes, scenarios, recent results); service control.
- **Internal web** (`platform/intranet/`): progress, stability/error-rate and server-health charts (peak players, tick latency), dictionary, records, search and JSON endpoints for AI.
- The gateway and world list come from the Rust gateway; no Python service is needed.

## What does not

- Others do not see a player swim. Aims, shots and put-aways look right live. Dodges, melee attacks and the place after them did not: [fixed in replay](research/findings/2026-12-28-owner-path-in-moves.md), not seen live yet ([gaps](research/pending/remote-motion-actions-gaps.md)).
- With the camera held by a wall the place can be up to 0.65 u off in replay ([camera-distance](research/pending/camera-distance.md)). The server has no walls, and buildings no height data.
- Known limit: after a 30 s cut the client gives up before the network is back and does not return ([long-cut](research/pending/long-cut-reconnect.md)).
- A player who returns starts at the spawn point ([position](research/pending/reentry-position-not-kept.md)); items are not kept, and all players have the same face and level.
- Server limits and efm hints remain small open items ([session/crowd](research/pending/session-and-crowd-limits.md), [efm](research/pending/efm-refusal-and-relay.md), [late in_world](research/pending/efm-in-world-late-after-reconnect.md)).
- Everything was measured on a private patched copy, not on the stock client.

## Goal now

One complete server, system by system. Every goal, in order and with checks: [ROADMAP](research/ROADMAP.md).

## Next step, in this order (updated 2027-01-01)
1. Weapon actions follow [the owner's rules](research/findings/2026-12-28-owner-action-rules.md) and [path](research/findings/2026-12-28-owner-path-in-moves.md) live with the movement kit: [run](research/runs/run-20261231-movement-fix.md), [fix2](research/runs/run-20261231-movement-fix2.md), [fix3](research/runs/run-20261231-movement-fix3.md), [rules](research/findings/2026-12-31-movement-kit-live-rules.md); stop before saved position (user's decision).
2. Beside it, faster research and tests: tooling, scenarios, inspector, one simulated client checked against a real one.
3. Entering and coming back without getting stuck ([loading-stuck](research/pending/loading-stuck.md)), then movement and equipment ([movement-set](research/pending/movement-set.md), [gaps](research/pending/remote-motion-actions-gaps.md)).
4. A zone with a test creature ([zone-test-mob](research/pending/zone-test-mob.md)): done.
5. Only then real combat ([server-side-hits](research/pending/server-side-hits.md)).
Later: load tests, zones and layers, Linux, our own launcher.

## Rules for this phase

- The server sends only bytes that have a name and a reason in a concept card.
- Never send a datagram because a capture contained it.
- One step at a time. What was measured goes to `research/`, not here.
