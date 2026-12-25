---
id: finding-2026-12-24-others-play-a-player-late
date: 2026-12-24
title: The camera distance is the player's own setting, and how late a client shows others depends on how often their states come
status: current
replaced_by:
evidence: [live, inference]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: [0x635]
functions: []
cards: [msg.action-list-receive-input-from-client, codec.alc-replicated-state]
runs: [run-20261224-input-timeline]
source: run-20261224-input-timeline
---

## Measured

- The wheel sets the camera distance in whole units from 2 to 5, and the camera gets there in about
  a second. A client can enter with another distance: 2.2 was seen. No member of `0x635` tells it.
- The orbit point is 1.66 u above the feet when standing and 0.98 crouched. It lags on slopes and
  sinks about 0.2 u when a player comes to rest on one, while the feet stay.
- The camera gives a place 50 ms behind the feet.
- A client shows another player later when that player's states come less often. With 4 states per
  second at rest and 20 while moving, the delay went from 420 to 200 ms during a run and back
  after it. With 20 always, it stays between 160 and 210 ms.

## What it changes in the server

- The feet move only while the player's actions move them. At rest they stay, and the camera tells
  its distance (`server/crates/everfall-world/src/body.rs`).
- States carry the time of the player's own steps, 50 ms apart, not the time they arrived.
- Every step goes out to every observer, also when nothing changed.
- The speed check takes the feet, so turning the camera is not a movement.

## Inferred

- The client widens and narrows its buffer with the spacing of the states. Its code was not read.

## Not known

- How far a player is pushed by another body or a moving platform: neither has an action bit.
