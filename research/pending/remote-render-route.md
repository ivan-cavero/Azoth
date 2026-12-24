---
id: pending-remote-render-route
title: Find how the client itself decides to draw a remote player
area: replication
priority: next
state: done
blocked_by:
system:
sources: [docs/archive/logs/status.md:63, research/docs/state-application.md:172]
---

Finished when a remote body is drawn with no writes to client memory.

## Notes

- Find what creates the 0x70-byte records with descriptor +0x30, comparing the other-8 GDEs with remoteplayer.dynamicslice GUID a660.... State when collected: Next (c); docs/archive/logs/status.md:57 says the client creates no such records for the remoteplayer slice. (`docs/archive/logs/status.md:63`)
- Either register the real GDE+0x20 listener (vtable 0x149f78720, installed by FUN_1468798b0) with correct owner/descriptor, or use a slice the client already registers. Borrowing other-8 context is forbidden (P0g). State when collected: Depends on locating the metadata-owner record creator. (`docs/archive/logs/status.md:63`)
- The 12 remoteplayer GDE+0x20 lookups are NULL. Find who creates the 0x70 B metadata-owner records (descriptor +0x30) read by FUN_1468798b0, which installs listener vtable 0x149f78720. State when collected: Bodies draw only with the two-write shim; STATUS Next (c) lists the real route. (`research/docs/state-application.md:172`)
- 2026-12-24: the two bits are written by SkinnedMeshComponent's visibility handlers on vtable 0x147f677a8 (comp+0xf8): slot_3 0x140d59030 sets rn+0x277 and rn+0x40 bit 0x10 (also via recompute 0x140bbabd0); slot_2 0x140d5a0f0 clears/sets CCCharInstance+0xcf0 bit 0x2000. Both take a bool computed in the controller chain 0x14485ea40 from the renderNode event payload; local gets 1, remote 0. This is separate from FUN_1468798b0/metadata listener; no named replicated state sets it yet. See finding-2026-12-24-render-visibility-handlers and run-20261224-render-route-b. Current live session (worldd started 05:03Z) has session actor=(none) for both peers, so remote-actor enter/move cannot be tested until worldd is started with actors.

- 2026-12-24, after the state clock fix: one input still hides the body. `0x14485c420` hides it
  while `CCCharInstance+0xd50` is 0. Only `0x146e62ec0` sets that byte, and it does not run for the
  remote body. Next: find what calls it for the local body and not for the remote one.

## Closed

- 2026-12-24: client A draws B with no writes to client memory (`run-20261224-remote-drawn`). The
  body was hidden because every state was too old for the client's clock
  (`finding-2026-12-24-remote-state-clock`). With states it accepts, the client sets the ready
  byte itself. The metadata listener in the notes above was not needed.
