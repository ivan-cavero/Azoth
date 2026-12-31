---
id: pending-chat-subscription
title: Match the chat subscription (0x55) to a live record
area: social
priority: later
state: dropped
blocked_by:
system:
sources: [research/docs/INTERACTION-DECOMP-PLAN.md:63, research/findings/2026-10-28-chat-addsubscription-0x55-layout.md]
---

Finished when the channel field is named from a recorded message.

## Notes

- 0x55 is decoded statically as 20 bytes (head plus u32). Type a message in chat, capture a record and name the channel field. State when collected: The atlas row at 2659 is partial, with no live record. (`research/docs/INTERACTION-DECOMP-PLAN.md:63`)
- Open question from `finding-2026-10-28-chat-addsubscription-0x55-layout`: What `field_c` represents; the text says the field meanings are unnamed.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
