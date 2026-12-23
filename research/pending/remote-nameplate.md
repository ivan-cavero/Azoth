---
id: pending-remote-nameplate
title: Decode and send the name over a remote player
area: replication
priority: next
state: open
blocked_by:
system:
sources: [docs/archive/logs/status.md:63, research/docs/state-application.md:184]
---

Finished when the client shows the name the server sent.

## Notes

- Follow xrefs of vtable 0x1482d31f0, the caller of factory 0x143e99f40, and the PlayerNameTagComponentReplicatedState layout (type 100, GUID 1774c5d5-...). It is absent from record 90 and spawn. State when collected: Next (b); docs/archive/logs/status.md:59: factory 0 calls, layout undecoded, no safe cap=1. (`docs/archive/logs/status.md:63`)
- PlayerNameTagComponentReplicatedState type 100 (GUID 1774c5d5) is absent from record 90 and spawn, with an undecoded layout. Factory 0x143e99f40 has 0 calls; its only reference is vtable 0x1482d31f0. State when collected: STATUS Next (b) lists it. (`research/docs/state-application.md:184`)
