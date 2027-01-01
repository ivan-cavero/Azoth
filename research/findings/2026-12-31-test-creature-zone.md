---
id: finding-2026-12-31-test-creature-zone
date: 2026-12-31
title: A server-owned test creature stands in the spawn zone, walks a fixed route and is shown to two clients as one remote actor per observer
status: current
replaced_by:
evidence: [live, inference]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x8, 0xa4, 0xa8]
functions: []
cards: [flow.presence, codec.alc-replicated-state, codec.remote-player-identity]
runs: [run-20261231-creature-live]
source: live two-client run-20261231-creature-live on 2026-12-31, with world log and both probes; server changes in everfall-sim/everfall-worldd
---

## Question

Can the server own a repeatable test creature in one zone, show it to nearby observers, keep its
identity across leave/re-enter, stand and then move it, and reset it without damage?

## Answer

Yes for the server test creature. It reuses the measured remote-player state record (record 90,
`RemoteActorTemplate`) as a placeholder body named `Test Creature`; the client renders it like a
remote player until a real creature slice is decoded.

- `everfall-sim` owns `TestCreature`: a two-point route on open ground near spawn
  (`9343.6,2789.3` to `9347.5,2789.5`), 1.5 m/s, 3 s standing before the first move and 1.5 s at
  each end, ping-pong, `reset` back to the origin behind the first stand. Zone radius is 20 u.
- `everfall-worldd` gives it fixed actor `TESTCREATURE0001` (hex
  `54455354435245415455524530303031`), fixed character id, and a ground height from terrain.
  The world tick advances it; `refresh_remote_actors` adds it only for live peers within the
  zone, through the same 0xa4 / record-90 / stop / 0xa8 path as remote players.
- The local control command `creature <token> reset` and `efm creature reset` reset it at the
  origin; no damage exists yet, so reset is position/phase only and keeps the same actor GUID.

## Result of the live run

- Both A and B saw the same `Test Creature` actor (world log `remote-actor enter ... actor=5445...
  name=Test Creature` for both peers); probes on both show one body on the route.
- After `efm creature reset`, both probes show it at `9343.59,2789.29,z 87.46` for 3 s, then
  stepping to `9347.49,2789.49,z 87.55` over about 2.6 s, standing 1.5 s and returning; the two
  clients' positions match within ~0.1 m at the sampled points.
- A walked to `9353.79,2766.32` (25.1 u from the zone centre): world log `remote-actor leave ...
  (peer 127.0.0.1:27001)`. A returned to `9338.1,2798.3` (10.4 u): `remote-actor rejoin ...
  (peer 127.0.0.1:27001)` then `enter` with the same actor GUID.
- `efm creature reset` printed `Test creature reset`; the log recorded `test-creature reset`;
  identity and actor entry stayed unchanged.

## Limits

- The body is the remote-player slice, so visually a player-like humanoid, not a game creature
  model. A real creature slice GUID and its component set are still unknown (see
  finding-2026-12-26-gde-metadata-replicated-state).
- No damage, health, death, respawn, loot or AI; reset is not "after damage".
- One zone (spawn) and one fixed route; movement is server-authored, not a creature controller.
