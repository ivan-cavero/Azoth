---
id: pending-client-profile-isolation
title: Give each client its own settings, savedata and Game.log
area: client-manager
priority: next
state: open
blocked_by:
system:
sources: [docs/archive/logs/status.md:41, docs/plans/client-manager.md:120]
---

Finished when two clients run with different settings and separate logs, and each keeps them after a restart in reversed order.

## Notes

- Client 1 shares and locks Game.log, so client 2 writes no log of its own and worldd.log is the only per-peer evidence. State when collected: Repeated at docs/archive/logs/status.md:45; run-second-client.py calls the sharing unavoidable. (`docs/archive/logs/status.md:41`)
- P0.2: prove separate settings, savedata, logs and identity for A/B, then a trio, with reversed restarts. Evaluate separate Windows users first, then Sandboxie Plus, then a VM. State when collected: The manager README says all clients share one settings profile in APPDATA. (`docs/plans/client-manager.md:120`)
