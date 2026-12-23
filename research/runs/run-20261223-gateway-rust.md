---
id: run-20261223-gateway-rust
date: 2026-12-23
title: Does the client enter the world with the Rust gateway?
result: confirmed
build: 30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033
client: private-patched
server: 95de1a2a6f5c00db89f83529a54312d368fa62163245c3b3c22921ff69c9cd2c
folder: .azoth/logs/runs/run-20261223-gateway-rust
findings: []
---

## Question

Can `everfall-gateway` replace the Python gateway without the client noticing?

## Setup

One private client, `everfall-worldd`, Caddy, and `everfall-gateway.exe` (SHA-256
`0e08c22f1f1d1b175790be8d7e7bdea9eaa7f0a19a443ccb80969c1c4d89c061`) on port 8080. No Python
service was running.

## Result

| Measured | Python | Rust |
| --- | --- | --- |
| Client in the world after launch | 48.7 to 60.9 s | 50.0 s |
| Working memory | 29 MB | 7 MB |
| Requests per second on `/healthz` | 5,123 | 11,934 |

435 of 435 requests got the same answer from both, ignoring dates, clocks, random ids and
tokens. The Rust gateway used 0.2 s of CPU in its first 73 s. The Python one had used 959 s
in about 17 minutes; the likely cause is an endless loop while it shortened a long news
document for its log, not confirmed.

The client asks for four shop pages and the catalog, and both gateways answer 404.

## Not tested

- Several clients at once.
- A long session.
