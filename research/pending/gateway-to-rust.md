---
id: pending-gateway-to-rust
title: Move discovery, identity and queue from Python to Rust
area: gateway
priority: normal
state: done
blocked_by:
system:
sources: [user request 2026-12-22, docs/plans/worldd-restructure.md:30, docs/plans/client-manager.md:232]
---

Finished when a client enters the world with no Python service running, failures included.

## Notes

- The restructure left the channel and region processes out of scope. State when collected: No channel or region crate exists in server/crates; Python still serves both. (`docs/plans/worldd-restructure.md:30`)
- Document the contracts in meanings.md first, migrate in stages compared against the reference, and retire Python only when equivalent, including failure paths. State when collected: These routes are still served by services/gateway in Python. (`docs/plans/client-manager.md:232`)

## Closed

- 2026-12-23: the client enters the world with `everfall-gateway` and no Python service running (`research/runs/run-20261223-gateway-rust.md`). The Python gateway was deleted.
