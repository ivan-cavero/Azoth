---
id: pending-presence-header
title: Decode the 16-byte header and the tail of the presence message
area: protocol
priority: normal
state: open
blocked_by:
system:
sources: [STATUS.md:63, research/atlas/meanings.md:86]
---

Finished when both have named fields, and the Rust server can write the message.

## Notes

- The presence registry was corrected to wire 121, but its 16-byte header remains opaque. State when collected: STATUS Next states the header is opaque. (`STATUS.md:63`)
- Wire 121 (0x79), reader FUN_146a6b3e0: 16-byte head is opaque, count payload and tail semantics unknown, 56-59 B floor inferred. The facet apply consumer was not reached. No Rust emission. State when collected: Row is partial; STATUS says the 16-byte header is opaque. (`research/atlas/meanings.md:86`)
