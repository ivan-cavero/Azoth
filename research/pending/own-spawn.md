---
id: pending-own-spawn
title: Build the player's spawn and settings from our own data
area: world-entry
priority: next
state: open
blocked_by:
system:
sources: [docs/archive/logs/roadmap.md:23, docs/archive/logs/status.md:63, research/docs/state-application.md:156]
---

Finished when the client enters with no captured spawn body.

## Notes

- Replace the captured spawn seed (48 fragments, about 46 KB) with a snapshot composed from domain state once the fragment map is verified. State when collected: ladder.rs still builds from captured bodies (`from_captured`); only identity is sealed (seal_spawn_identity). (`docs/archive/logs/roadmap.md:23`)
- Replace captured spawn and config values with the server's own. State when collected: Next (e) lists 'own spawn/config'; the ladder still builds from captured bodies. (`docs/archive/logs/status.md:63`)
- Replace the captured spawn and configuration with server-authored values. State when collected: STATUS Next (e) still lists own spawn/config. (`research/docs/state-application.md:156`)
