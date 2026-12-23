---
id: pending-client-character
title: Give each client its own character when several run
area: identity
priority: next
state: open
blocked_by:
system:
sources: [docs/archive/logs/status.md:63, research/docs/state-application.md:152]
---

Finished when two clients opened together always get different characters, also after a restart.

## Notes

- Shared savedata fallback tokens collide and the client does not send X-Azoth-Instance. Add a usable signal or per-instance profile. State when collected: Next (e); commit 384c3eeb allocates distinct fresh logins, but STATUS says shared fallback tokens still collide. (`docs/archive/logs/status.md:63`)
- The client sends no X-Azoth-Instance, and shared savedata fallback tokens collide, so two live clients can get the same persona and character. Needs a per-instance profile or another signal. State when collected: STATUS Next (e) still lists it; the manager README says clients share one settings profile. (`research/docs/state-application.md:152`)
