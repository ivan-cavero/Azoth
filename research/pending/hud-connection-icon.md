---
id: pending-hud-connection-icon
title: Find what keeps the HUD connection icon from turning red
area: ui
priority: normal
state: open
blocked_by:
system:
sources: [.azoth/NIGHT-PLAN.md:82]
---

Finished when the writer of +0xAA8 is known, and the server causes it.

## Notes

- The cable icon compares now with obj+0xAA8, read in FUN_14486c740; nothing was seen writing the field, so it turns red. Find the writer by class. State when collected: The journal dump records that the writer was still not found; I found no later resolution. (`.azoth/NIGHT-PLAN.md:82`)
