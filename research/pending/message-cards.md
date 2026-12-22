---
id: pending-message-cards
title: Write a card and a byte fixture for every message
area: protocol
priority: normal
state: open
blocked_by:
system:
sources: [docs/ROADMAP.md:22, odd/tasks/1.460-frontier.md:54]
---

Finished when every wire type the client registers has a card, and the count is computed.

## Notes

- Add more ladder and presence ontology concepts and raise their confidence past `bytes` using live layouts. State when collected: Checkbox unchecked. Cards now read layout/semantics (e.g. flow.presence.json 'layout'), but completeness is not proven. (`docs/ROADMAP.md:22`)
- T13: each of the remaining messages (spec S2 says 1,148) needs one ontology card plus one byte fixture so the generator can emit its codec. State when collected: Task table says pending; ontology/concepts holds only a small subset of messages. (`odd/tasks/1.460-frontier.md:54`)
