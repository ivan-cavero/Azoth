---
id: pending-wrong-notes
title: Correct the .uicanvas header note that is known to be wrong
area: docs
priority: later
state: dropped
blocked_by:
system:
sources: [docs/archive/logs/lyshine-ui.md:37, research/atlas/meanings.md:85, docs/archive/acceleration-plan-2026-12-19/estado.md:9]
---

Finished when `research/atlas/client-functions.json::uicanvas_binary_layout` records the measured 5-byte header and the close-tag rules, and a finding says what changed.

## Notes

- Measured header is [u8 0][u32 BE 3], 5 bytes. client-functions.json::uicanvas_binary_layout still records an 8-byte header with two u32 values, and lacks the close-tag rules. State when collected: research/atlas/client-functions.json:509 still says [u32 0x00000000][u32 BE 3]. (`docs/archive/logs/lyshine-ui.md:37`)
- The state-stream.body row still says 'client accepts none', which predates the four-variant rotation. Record the A1 result and the remaining limit: direct fragment application is unproven. State when collected: Row text contradicts STATUS.md run A1 and was not updated. (`research/atlas/meanings.md:85`)
- services/AGENTS.md denied the server existed. meanings.md line 67 and contributor-loop.md also still say there is no Rust workspace. State when collected: The last two still say so in the text I read; I did not recheck services/AGENTS.md. (`docs/archive/acceleration-plan-2026-12-19/estado.md:9`)
- 2026-12-23: the other two notes no longer need work. `research/atlas/meanings.md` is gone, and a search of the atlas and runbooks finds neither 'client accepts none' nor 'no Rust workspace'. Only the first note is left.

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
