---
id: pending-manager-server-control
title: Manage the Everfall server from the client manager
area: client-manager
priority: later
state: open
blocked_by:
system:
sources: [platform/client-manager/README.md]
---

Finished when the server can be started, stopped and restarted, and its state read, from both the
`efm` window and its command line.

## Notes

- The user asked for a server manager inside the client manager. `efm services status|start|stop` does it
  from the command line (tested live on 2026-12-24); the window and a restart are missing.
- Related: pending-lab-commands-to-rust.
