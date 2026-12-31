---
id: pending-full-corpus
title: Extract every function of the current client
area: reverse
priority: later
state: dropped
blocked_by:
system:
sources: [docs/archive/logs/roadmap.md:606]
---

Finished when each of the 335,546 functions of 1.460 is decompiled or listed as failed.

## Notes

- Deferred: a full 423k-function decompilation is started only explicitly through `everfall-ghidra corpus`; setup never starts it. State when collected: Explicitly deferred; whether a corpus exists for the current build was not verified. (`docs/archive/logs/roadmap.md:606`)
- 2026-12-23: there is no `corpus/` folder under `reverse/builds/30fe6461…/` on this machine.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
