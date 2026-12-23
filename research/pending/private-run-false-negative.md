---
id: pending-private-run-false-negative
title: Replace the render check in private-run.py that always fails
area: client-tools
priority: normal
state: open
blocked_by:
system:
sources: [docs/archive/logs/status.md:27, research/docs/state-application.md:124, research/findings/2026-11-03-tracked-completed-objective-layouts.md]
---

Finished when the verdict uses a signal that is present when the world renders, or the script is retired in favour of `efm`.

## Notes

- private-run.py expects `[WARNING] Slice:` lines, which stay at 0 on this build even when town, HUD and player render. State when collected: scripts/session/private-run.py:431 still defines SLICE_MARKER as '[WARNING] Slice:'; repeated at STATUS 29, 33, 35, 45. (`docs/archive/logs/status.md:27`)
- private-run.py reports 'never started streaming' from 0 Slice: warnings although world and HUD render. The verdict needs another signal. State when collected: Described repeatedly as a known false negative; no fix commit was seen. (`research/docs/state-application.md:124`)
- Open question from `finding-2026-11-03-tracked-completed-objective-layouts`: Why does the `Slice:` log remain 0 despite the rendered UI?
