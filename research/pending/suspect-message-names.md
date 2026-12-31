---
id: pending-suspect-message-names
title: Check the names of 0xf7f and 0x446
area: protocol
priority: later
state: dropped
blocked_by:
system:
sources: [research/docs/AFTER-INGAME.md:51, research/findings/2026-11-09-cull-limit-pct.md]
---

Finished when both names come from the client's own registry. The 0xf7f half is answered by finding-2026-11-09-cull-limit-pct.

## Notes

- The table gives client-facet names to client-to-server messages. Resolve both with `everfall-re message-names`. State when collected: The atlas has a later section on 0xf7f; I did not confirm that it settles the names, or that 0x446 is resolved. (`research/docs/AFTER-INGAME.md:51`)
- Open question from `finding-2026-11-09-cull-limit-pct`: Whether the 0x64 byte is truly a percentage rather than a raw count rests on the name and one sample.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
