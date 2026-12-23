---
name: everfall-next
description: >-
  Report Everfall's single next step from STATUS.md and the pending list.
  Use when the user asks what is next, where the project is going, or
  "por dónde vamos". Does not start the work.
---

# Next step

1. Read `STATUS.md` and run `tools/blood.ps1 records pending`. The items marked `next` in `research/pending/` are the candidates.
2. Reply with what is true now, the one next step, and what you will not do.
3. Stop. Wait for hazlo or vamos.

When they continue, load the skill for that step: `everfall-decompile`, `everfall-live`, or `everfall-meaning`. Load `protocols` if the step names a field. Do not load `everfall-server` while the fields it needs are unknown.
