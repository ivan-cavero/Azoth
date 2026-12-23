---
id: pending-movement-violation-reset
title: Decide whether movement violations reset after a player recovers
area: movement
priority: normal
state: open
blocked_by:
system: movement
sources: [docs/archive/logs/status.md:39, research/docs/state-application.md:68]
---

Violations add up for the whole session and disconnect at 20, even if the player
recovered in between. A long session with a few lag spikes could end in a disconnect.

Finished when the policy is decided, written in `everfall-sim`, and a test covers two
separate episodes in one session.
