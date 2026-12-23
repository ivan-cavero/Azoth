---
id: pending-drop-caddy-and-hosts
title: Remove Caddy and the hosts file changes
area: gateway
priority: normal
state: blocked
blocked_by: pending-client-domain-control and pending-gateway-to-rust
system:
sources: [user request 2026-12-22]
---

Finished when a client enters the world with Caddy absent and a clean hosts file, and `deploy/` is deleted.

## Notes

- Caddy only terminates TLS and routes the redirected names to the gateway. The Rust gateway has to do both itself.
- Conflicts with pending-stock-client: an unmodified client can only be redirected from outside. Keep a documented way to do that for that one test before deleting `deploy/`.
