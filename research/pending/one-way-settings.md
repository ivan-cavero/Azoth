---
id: pending-one-way-settings
title: Accept the settings and interface messages that need no reply
area: server-core
priority: later
state: dropped
blocked_by:
system:
sources: [research/docs/AFTER-INGAME.md:62]
---

Finished when each message in the list has a card and a handler.

## Notes

- Write a card and handler per row: 0x9d3, 0x10b0, 0x101a, 0x187c, 0x187f, 0x3e6, 0x12f6, 0xf82, 0x183 and 0x5c. Most need no reply. State when collected: The Rust dispatcher references 0xa95, 0xa39, 0x8f9, 0x5b2 and 0xf37, not these rows. (`research/docs/AFTER-INGAME.md:62`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
