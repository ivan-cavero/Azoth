---
id: finding-2026-12-26-stop-list-removes-the-remote-player
date: 2026-12-26
title: A stop list in a normal state bundle removes the remote player's entity, body and name, and any free interest id can be used
status: current
replaced_by:
evidence: [live]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x8, 0xa8]
functions: [0x14175dbe0, 0x141734880, 0x14178fbc0, 0x141718de0]
cards: [msg.replication-control, msg.client-remove-entry, flow.presence]
runs: [run-20261226-live-stop-removal]
source: live test with two private clients
---

## Measured

- The bundle carries the observer's own record 1 (gear and backpack, same change number) and a list with one interest
  id. The client calls the stop handler with that id, and the stop handler calls the GDE removal in the same or the next
  millisecond. The slot is then empty, and the body and the name are gone from the screen.
- It works while the observer walks. The observer is not moved and its gear does not change.
- Sending the actor again with the same id draws it once, with its name and gear.
- The id is ours to choose: 90 and 127 both work. 90 was only the id in the captured session.

This confirms live what the static findings proposed
([trigger](2026-12-26-remote-actor-visual-removal-trigger.md),
[bundle](2026-12-26-state-bundle-flags-and-piggyback-stop.md)).

## Server consequence

- To take an actor away: first a bundle with its id in the stop list, then `ClientRemoveEntryMsg` (0xa8). 0xa8 alone
  leaves the body and the name.
- Each remote actor of an observer needs its own id. With one id for all, stopping one would stop whichever was drawn.
- The standalone `ReplicationControl` (0x9) is not needed for this, so its sequence number is still unproven.

## Limits

Private client, two players. Three at once, ids above 127, pause entries and an empty payload were not tested.
