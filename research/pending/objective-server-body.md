---
id: pending-objective-server-body
title: Get a server body with tracked objectives and pin flags set
area: objectives
priority: later
state: blocked
blocked_by: it needs a capture that our replay cannot produce
system:
sources: [docs/archive/logs/1.460-frontier.md:64]
---

Finished when the partial layouts are checked against that body.

## Notes

- T23: obtain a type 3857 ObjectivesReplicatedState body with group 1 members trackedObjectives/completedObjectives and pin flags populated, to promote the partial layouts to measured. The replay rig cannot produce it. State when collected: Owner-gated. Run F showed the private client accepts the authored replacement, but meanings.md still marks the layout partial, with no observed server body. (`docs/archive/logs/1.460-frontier.md:64`)
