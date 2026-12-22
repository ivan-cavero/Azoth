---
id: pending-input-restricted-station
title: Test in-world input while the user is using the computer
area: client-manager
priority: normal
state: open
blocked_by:
system:
sources: [research/atlas/meanings.md:4688]
---

Finished when a run in the world, with the user typing elsewhere, shows no input crossing in either direction.

## Notes

- The restricted WinSta0 handle (no WINSTA_WRITEATTRIBUTES) was measured in one startup run only. Repeat in world while the user is using their own input. State when collected: The section says one run, no in-world or concurrent input test; line 4795 still lists user devices in world as untested. (`research/atlas/meanings.md:4688`)
