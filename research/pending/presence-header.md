---
id: pending-presence-header
title: Decode the 16-byte header and the tail of the presence message
area: protocol
priority: later
state: dropped
blocked_by:
system:
sources: [docs/archive/logs/status.md:63, research/atlas/meanings.md:86, research/UNNAMED.md, research/findings/2026-10-25-presence-addactor-type-121.md]
---

Finished when both have named fields, and the Rust server can write the message.

## Notes

- The presence registry was corrected to wire 121, but its 16-byte header remains opaque. State when collected: STATUS Next states the header is opaque. (`docs/archive/logs/status.md:63`)
- Wire 121 (0x79), reader FUN_146a6b3e0: 16-byte head is opaque, count payload and tail semantics unknown, 56-59 B floor inferred. The facet apply consumer was not reached. No Rust emission. State when collected: Row is partial; STATUS says the 16-byte header is opaque. (`research/atlas/meanings.md:86`)
- Open question from `research/UNNAMED.md`: The `count_payload` and tail semantics of the presence payload remain unknown.
- Open question from `finding-2026-10-25-presence-addactor-type-121`: Are the leading 16 bytes of the presence message an ActorGuid? The facet "never interprets those bytes" and no 16-byte comparison exists in an actor context.
- Open question from `finding-2026-10-25-presence-addactor-type-121`: What are the remaining fields of the add-actor message beyond the fixed 16-byte head?

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
