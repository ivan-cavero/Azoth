---
id: pending-manager-server-control
title: Manage the Everfall server from the client manager
area: client-manager
priority: later
state: done
blocked_by:
system:
sources: [platform/client-manager/README.md]
---

Finished when the server can be started, stopped and restarted, and its state read, from both the
`efm` window and its command line.

## Notes

- The user asked for a server manager inside the client manager. `efm services status|start|stop` does it
  from the command line (tested live on 2026-12-24); the window and a restart are missing.

## Closed

- 2026-12-24: the Server page of the window and `efm services start|stop|restart|status|logs` do the same,
  through `change` in `platform/client-manager/src/services.rs`. Unit tests cover the order, the refusals
  and the arguments a restart keeps, and `tests/e2e.rs` presses the buttons with fixed data.
- Measured live: `status`, `logs` and `players` against the running services. `start` and `stop` were
  tested live before this change.
- Not tested live: `restart`, one service alone, and any of the window's buttons, because two clients were
  using the services.
