---
id: pending-voice-registration
title: Decide what a private server answers about voice chat
area: social
priority: later
state: dropped
blocked_by:
system:
sources: [research/docs/AFTER-INGAME.md:48, research/findings/2026-11-09-0x1067-vivox-credentials.md]
---

Finished when the decision is written and the client gets an answer that it accepts.

## Notes

- 0x66b expects 0x1067, which carries Vivox credentials. Decide what a private server returns. State when collected: Cards exist for both messages, but there is no Rust handler. (`research/docs/AFTER-INGAME.md:48`)
- Open question from `finding-2026-11-09-0x1067-vivox-credentials`: The one-byte service_flag remains layout-only; whether it means voice enabled is not measured.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
