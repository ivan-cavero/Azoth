---
id: run-20261220-two-actors-b
date: 2026-12-20
title: Can two clients play at once as two different actors?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: 
folder: .azoth/logs/runs/run-20261220-two-actors-b
findings: []
---

## Question

Do two clients keep separate actors, movement and freezes?

## Setup

Two private clients with `EVERFALL_PEER_ACTORS`. The server hash was not written down.

## Result

- Both reached `InGame` with their own actor. The `0x635` heads differed and there was no `ActorMismatch`.
- Only the client in the foreground moved (22.9939 u), the other stayed still.
- Freezing peer 27001 stopped only its stream, and it recovered.

## Not tested

- Seeing each other.
- Separate characters: both used the same gateway `character_id`.
- Client 2 needed a manual click on play.

## Photos

- shot-client1.small.jpg: Client 1
- shot-client2.small.jpg: Client 2
