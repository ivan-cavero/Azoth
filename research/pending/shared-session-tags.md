---
id: pending-shared-session-tags
title: Name the tag and the shared blocks repeated across entry messages
area: protocol
priority: later
state: dropped
blocked_by:
system:
sources: [research/findings/2026-10-25-shared-session-nonce.md, research/findings/2026-10-25-identity-block-and-tag.md, research/findings/2026-11-02-three-pre-selfident-rungs.md]
---

Finished when the 65 03 tag and the 32 and 36 byte blocks have a meaning proven by their reader.

## Notes

- Open question from `finding-2026-10-25-shared-session-nonce`: Whether the `65 03 00 00` tag is a version or protocol tag is only a candidate and remains unnamed.
- Open question from `finding-2026-10-25-identity-block-and-tag`: What are the 36-byte shared block and the `58 61 78 14` tag, which "nobody" knows yet?
- Open question from `finding-2026-11-02-three-pre-selfident-rungs`: What do the 32-byte run and the shared 36-byte run in `0x40a`/`0x1be` mean, given no handler has been read?

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
