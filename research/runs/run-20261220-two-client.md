---
id: run-20261220-two-client
date: 2026-12-20
title: Can two clients move, and be frozen, independently of each other?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: dd2fa7b6e4f6e1a69a26957accbe5a381d291488542844c33401c055b5a9a621
folder: .azoth/logs/runs/run-20261220-two-client
findings: []
---

## Question

With two clients on one server, does the input or the freeze of one affect the other?

## Setup

Two private clients (SHA-256 `97f17df3...`) as peers 27000 and 27001 on one
`everfall-worldd`, 70-record ladder.

## Result

| Step | Peer 27000 | Peer 27001 |
| --- | --- | --- |
| W held 4.5 s in client 1 | moved 22.9939 u | 0 of 110 samples moving |
| W held 4.5 s in client 2 | 0 of 110 samples moving | moved 22.9939 u |
| Position of 27001 forced for 615 ms | kept receiving its stream | frozen, then resumed |
| Position of 27000 forced for 608 ms | frozen, then resumed | not affected |

Violations accumulate for the whole session. Provoking a peer again after it had
recovered led to a disconnect at 20.

## Not tested

- Seeing the other player: no entity was replicated between them.
- Separate identities: both used the same gateway `character_id`.
- A stock client, or more than two clients.

## Photos

- shot-client1.small.jpg: Client 1 in the world
- shot-client2-now.small.jpg: Client 2 in the world
