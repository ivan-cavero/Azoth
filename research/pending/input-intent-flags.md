---
id: pending-input-intent-flags
title: Read which keys are held from the 0x635 input
area: movement
priority: normal
state: done
blocked_by:
system: movement
sources: [docs/archive/logs/roadmap.md:589]
---

Finished when a recorded walk decodes to the keys that were pressed.

## Notes

- Decode which keys are held from the 0x635 body, which so far gives orientation and position. Needed only for the server to originate movement. State when collected: action_list_input.rs keeps the body opaque, and the card still types input_frames as opaque. (`docs/archive/logs/roadmap.md:589`)

## Closed

- 2026-12-24: the frames carry one bit per action, and the replayed walks decode to the keys that were
  pressed (`finding-2026-12-24-input-frames-carry-the-actions`).
