---
id: pending-message-cards
title: Write a card and a byte fixture for every message
area: protocol
priority: later
state: dropped
blocked_by:
system:
sources: [docs/archive/logs/roadmap.md:22, docs/archive/logs/1.460-frontier.md:54, research/findings/2026-11-09-0x16a0-stops-at-service-types.md]
---

Finished when every wire type the client registers has a card, and the count is computed.

## Notes

- Add more ladder and presence ontology concepts and raise their confidence past `bytes` using live layouts. State when collected: Checkbox unchecked. Cards now read layout/semantics (e.g. flow.presence.json 'layout'), but completeness is not proven. (`docs/archive/logs/roadmap.md:22`)
- T13: each of the remaining messages (spec S2 says 1,148) needs one ontology card plus one byte fixture so the generator can emit its codec. State when collected: Task table says pending; ontology/concepts holds only a small subset of messages. (`docs/archive/logs/1.460-frontier.md:54`)
- Open question from `finding-2026-11-09-0x16a0-stops-at-service-types`: The nested RequestContext and the optional service-type bodies remain unresolved.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
