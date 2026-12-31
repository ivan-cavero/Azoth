---
id: pending-alc-position-update-bits
title: Find which position field a movement update really sets
area: replication
priority: later
state: dropped
blocked_by:
system:
sources: [research/findings/2026-12-19-spawn-baseline-extents-and-remote-actor-partial.md, research/findings/2026-10-26-alc-delta-format-measured.md]
---

Finished when a raw update payload shows which position bit is set and where its scale comes from.

## Notes

- Open question from `finding-2026-12-19-spawn-baseline-extents-and-remote-actor-partial`: Client-side reader trace for the remote ALC `worldPosAbs` field remains unverified.
- Open question from `finding-2026-10-26-alc-delta-format-measured`: Which bit the update record actually sets (worldPosRel versus worldPosAbs) remains a hypothesis.
- Open question from `finding-2026-10-26-alc-delta-format-measured`: Whether the +0x88 quantization scale comes from the wire's `quantization` field is plausible but unproven.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
