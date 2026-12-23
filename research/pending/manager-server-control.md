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

- The user asked for a server manager inside the client manager. Today `efm` only reads the world
  server's log; gateway, world server and Caddy are started with `python ef.py dev`.
- Related: pending-manager-services (health of the services and starting the missing ones) and
  pending-lab-commands-to-rust.
