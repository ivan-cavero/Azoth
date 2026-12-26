---
id: pending-simulated-clients
title: Check simulated players against a real client
area: ops
priority: next
state: open
blocked_by:
system:
sources: [user request 2026-12-26]
---

Finished when one simulated client matches a real one in connection, entry, movement rate, acknowledgements, range
exit, reconnect and clean close, with the differences in traffic and timing written down, and a real client sees it.
Keep server-only load apart from networked player counts. Scaling is in [server-capacity](server-capacity.md).
