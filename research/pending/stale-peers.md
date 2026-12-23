---
id: pending-stale-peers
title: Remove a client that disappeared without saying goodbye
area: server-core
priority: next
state: done
blocked_by:
system:
sources: [docs/archive/logs/status.md:29, research/atlas/meanings.md:4793, research/docs/state-application.md:102, docs/plans/worldd-restructure.md:99]
---

Finished when a killed client is removed after a time limit, and a new one can connect from the same port.

## Notes

- A force-killed client sends no close_notify, leaving a stale peer to which worldd keeps resending in-flight records. State when collected: Also docs/archive/logs/status.md:53. Uncommitted server.rs change replaces a peer on a new ClientHello, but no idle timeout was confirmed. (`docs/archive/logs/status.md:29`)
- worldd kept the session of a closed client on port 27000, so the next client got a connection error until restart. State when collected: An uncommitted server.rs change replaces the peer on a new ClientHello, with a unit test; I found no live confirmation. (`research/atlas/meanings.md:4793`)
- Force-killing New World sends no close_notify, so a stale worldd peer remains and keeps receiving resends. State when collected: Only a ClientHello from the same address replaces it, and that change is uncommitted; no idle eviction was found. (`research/docs/state-application.md:102`)
- Peers without close_notify are kept forever, which leaks memory. The plan leaves it for later. State when collected: No idle eviction was found in everfall-net or everfall-worldd. (`docs/plans/worldd-restructure.md:99`)

## Closed

- 2026-12-23: commit faed62fb drops a peer silent for 30 s and replaces a connected peer on a new ClientHello (`server/crates/everfall-net/src/server.rs`). `cargo test -p everfall-net --locked -- silent client_hello` passed both tests. The notes above predate that commit. Confirmed live the same day: a force-killed client was dropped after 30 s and a new one entered (`research/runs/run-20261223-frida-cost.md`).
