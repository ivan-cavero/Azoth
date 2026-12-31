---
id: pending-input-controllers
title: Prove that a physical controller stays with the user
area: client-manager
priority: later
state: dropped
blocked_by:
system:
sources: [research/atlas/meanings.md:4749, docs/plans/client-manager.md:141, research/findings/2026-12-22-private-desktop-launch-negative-control.md]
---

Finished when in the world, a connected controller drives only the user's application, also after reconnecting it.

## Notes

- XInput9_1_0 is loaded, but polling, button delivery, hotplug effects, other-application access and in-world isolation are unproven. The GamepadsEnabled runtime value (reference 0x146392DDC) is unknown. State when collected: Controller runs at 4749-4778 are splash-only and disclaim these conclusions. (`research/atlas/meanings.md:4749`)
- With another app in front, confirm it keeps the controller, no client reacts to it, and automated actions never reach that app, including after reconnecting. State when collected: The atlas tests are splash-only and draw no isolation conclusion. (`docs/plans/client-manager.md:141`)
- Open question from `finding-2026-12-22-private-desktop-launch-negative-control`: Do the user's physical devices interfere while in world?

## Closed

- 2026-12-30: deferred backlog in pending triage (priority later); not obsolete. Reopen when its phase starts.
