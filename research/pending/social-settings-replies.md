---
id: pending-social-settings-replies
title: Answer the title, streamer-mode and crossplay requests
area: social
priority: later
state: dropped
blocked_by:
system:
sources: [research/docs/AFTER-INGAME.md:45, research/findings/2026-11-09-0x1033-two-title-vectors.md]
---

Finished when the Rust server answers the three from its own state.

## Notes

- 0x102f expects 0x1033; 0x102e and 0x192c were answered by replay. Author all three from server state. State when collected: The Rust dispatcher does not reference these messages. (`research/docs/AFTER-INGAME.md:45`)
- Open question from `finding-2026-11-09-0x1033-two-title-vectors`: What the second vector's selection means (held now, unlocked, displayed) is not measured.
- Open question from `finding-2026-11-09-0x1033-two-title-vectors`: The client's own member names would need live unmarshal and were not read.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
