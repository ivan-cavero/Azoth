---
id: pending-probe-safe-shutdown
title: Move the probes that are still useful to safe_shutdown
area: client-tools
priority: later
state: open
blocked_by:
system:
sources: [docs/archive/logs/roadmap.md:78]
---

Finished when no probe kept for 1.460 ends with a bare `session.detach()`.

## Notes

- Most probes call `session.detach()` directly, which can crash the client later through frida-agent.dll execute-after-unload. Use `_paths.safe_shutdown()` as frida-player-position.py does. State when collected: 57 files under reverse/probes and scripts still contain session.detach(); 25 mention safe_shutdown. (`docs/archive/logs/roadmap.md:78`)
