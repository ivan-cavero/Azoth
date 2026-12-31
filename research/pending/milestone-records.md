---
id: pending-milestone-records
title: Record the milestones instead of computing them
area: docs
priority: later
state: dropped
blocked_by:
system:
sources: [platform/intranet/README.md]
---

The intranet's Activity page has no list of milestones to read. It takes every capability that is
served or understood and dates it with the first confirmed run it cites. So it cannot show a goal
that is still ahead, one that no capability describes, or why one mattered.

Finished when a person can write a milestone in one file, `records check` validates it, and
Activity shows those files.

## Notes

- A possible format: `research/progress/milestones/<date>-<slug>.md` with `id`, `date`, `title`, `state` (`reached` or `planned`) and `runs`, which must be confirmed when it is reached.
- `research/KNOWLEDGE.md`, `tools/everfall-knowledge` and `platform/intranet/src/record.rs` have to change together.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
