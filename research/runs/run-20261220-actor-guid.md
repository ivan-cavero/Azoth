---
id: run-20261220-actor-guid
date: 2026-12-20
title: Does the client adopt the actor id the server assigns?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: 
folder: .azoth/logs/runs/run-20261220-actor-guid
findings: []
---

## Question

Is the client tied to the captured actor GUID, or does it take the one we send?

## Setup

One private client (SHA-256 `97f17df3...`). Actor `00112233445566778899aabbccddeeff`. The server hash was not written down.

## Result

- The client logged `Player Actor: 00112233445566778899AABBCCDDEEFF`. The captured GUID never appeared.
- The new GUID came back in the `0x635` input.
- Walking worked: 1,401 positions adopted, none held.

## Not tested

- Why another GUID leaves the client on a black screen.
- A stock client.

## Photos

- shot-world.small.jpg: In the world with the new id
- shot-journal.small.jpg: Journal open
