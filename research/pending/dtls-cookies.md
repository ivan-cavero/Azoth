---
id: pending-dtls-cookies
title: Check the client's address before starting the DTLS handshake
area: server-core
priority: normal
state: open
blocked_by:
system:
sources: [docs/plans/worldd-restructure.md:30]
---

Finished when the server sends a cookie first, and the real client still connects.

## Notes

- Named as out of scope for the restructure, together with idle eviction and interest management. State when collected: Deferred by the plan; I did not find a later change for it. (`docs/plans/worldd-restructure.md:30`)
