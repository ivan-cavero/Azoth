---
id: pending-no-reply-requests
title: Decide which state each request without a reply must change
area: server-core
priority: later
state: dropped
blocked_by:
system:
sources: [docs/archive/logs/roadmap.md:103, research/docs/INTERACTION-DECOMP-PLAN.md:149]
---

Finished when each request has a card that names the replicated state it changes.

## Notes

- The state-carrying requests have no client-facet reply and the client ignores time sync, so authoritative effects must travel in the record-1 0x08 state stream. State when collected: Partly realised: tracked objectives are server-owned in the stream (run F). Settings, storage and others are not shown. (`docs/archive/logs/roadmap.md:103`)
- Attribute, Progression, ProgressionPoint, CategoricalProgression and Conversation have no reply. For each request, record which replicated state the server must change. State when collected: The plan's done rule requires it per message; the atlas often states only a general outcome. (`research/docs/INTERACTION-DECOMP-PLAN.md:149`)

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
