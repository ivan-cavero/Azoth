---
id: pending-probe-safe-shutdown
title: Move the probes that are still useful to safe_shutdown
area: client-tools
priority: later
state: done
blocked_by:
system:
sources: [docs/archive/logs/roadmap.md:78]
---

Finished when no probe kept for 1.460 ends with a bare `session.detach()`.

## Notes

- 2026-12-23: the 114 probes for client 1.400 were deleted. Of the 27 left, 14 still end with a bare `session.detach()`, 18 lack `require_build` and 26 lack `choose_client`. (`reverse/probes/README.md`)
- Most probes call `session.detach()` directly, which can crash the client later through frida-agent.dll execute-after-unload. Use `_paths.safe_shutdown()` as frida-player-position.py does. State when collected: 57 files under reverse/probes and scripts still contain session.detach(); 25 mention safe_shutdown. (`docs/archive/logs/roadmap.md:78`)

## Closed

- 2026-12-23: the 24 probes left in `reverse/probes/client/` call `require_build`, `choose_client` and `safe_shutdown`, and none ends with a bare `session.detach()`. Checked in the source, by compiling them and by running each with `--help`. Only `frida-call-rate.py` has run against the game since the change.
