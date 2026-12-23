---
id: pending-old-analysis-archive
title: Check whether old analysis output still has to be archived
area: ops
priority: later
state: open
blocked_by:
system:
sources: [docs/archive/logs/roadmap.md:36]
---

Finished when `ef.py migrate` has run here, or it is removed as no longer needed.

## Notes

- After the active game and decompiler processes close, run `python ef.py migrate`; keep old analysis output as an archive and start new work in the executable-hash workspace. State when collected: The command exists in ef.py; whether it was run here was not verified. (`docs/archive/logs/roadmap.md:36`)
