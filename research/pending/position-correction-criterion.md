---
id: pending-position-correction-criterion
title: Rewrite the acceptance criterion for correcting a position mid-session
area: docs
priority: normal
state: dropped
blocked_by:
system:
sources: [docs/archive/logs/roadmap.md:209]
---

Finished when the roadmap no longer asks for something that replicated state cannot do.

## Notes

- The criterion that the client accessor reports a position changed mid-session is unreachable via replicated state. Re-scope or drop it; lines 133 and 596-597 still state it. State when collected: ROADMAP 596-597 still says acceptance for correction is unchanged, contradicting lines 209-221. (`docs/archive/logs/roadmap.md:209`)

## Closed

- 2026-12-23: dropped. There is no `docs/ROADMAP.md` to rewrite; the roadmap survives only as the closed log `docs/archive/logs/roadmap.md`, and no other pending item or `STATUS.md` asks for this criterion. The finding in the note (replicated state cannot change the accessor's position mid-session) stays here.
