---
id: pending-manager-services
title: Show the health of the services and start the missing ones
area: client-manager
priority: normal
state: open
blocked_by:
system:
sources: [docs/plans/client-manager.md:228]
---

Finished when the manager reports gateway, Caddy, names and world, and starts what is missing in order.

## Notes

- Check the 34 host names, IPv4/IPv6 listeners, TLS trust, gateway and world. Offer a preset that starts missing services in dependency order. State when collected: The README requires python ef.py dev to be running already. (`docs/plans/client-manager.md:228`)
