---
id: pending-wrong-notes
title: Correct three notes that are known to be wrong
area: docs
priority: normal
state: open
blocked_by:
system:
sources: [docs/archive/logs/lyshine-ui.md:37, research/atlas/meanings.md:85, research_notes/Plan para acelerar Everfall/estado.md:9]
---

Finished when each one is corrected when `meanings.md` is migrated, and the finding says what changed.

## Notes

- Measured header is [u8 0][u32 BE 3], 5 bytes. client-functions.json::uicanvas_binary_layout still records an 8-byte header with two u32 values, and lacks the close-tag rules. State when collected: research/atlas/client-functions.json:509 still says [u32 0x00000000][u32 BE 3]. (`docs/archive/logs/lyshine-ui.md:37`)
- The state-stream.body row still says 'client accepts none', which predates the four-variant rotation. Record the A1 result and the remaining limit: direct fragment application is unproven. State when collected: Row text contradicts STATUS.md run A1 and was not updated. (`research/atlas/meanings.md:85`)
- services/AGENTS.md denied the server existed. meanings.md line 67 and contributor-loop.md also still say there is no Rust workspace. State when collected: The last two still say so in the text I read; I did not recheck services/AGENTS.md. (`research_notes/Plan para acelerar Everfall/estado.md:9`)
