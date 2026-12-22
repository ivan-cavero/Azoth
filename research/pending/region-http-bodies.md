---
id: pending-region-http-bodies
title: Recover the region HTTP bodies we never captured
area: gateway
priority: normal
state: open
blocked_by:
system:
sources: [research/atlas/meanings.md:77]
---

Finished when each route has a body derived from the client's parser or from a capture.

## Notes

- flow.region.captured-body: worlds/list, characters list/create, validator (envelope and verdict key) and link/unlink identity have no captured body. Capture from official servers, or derive from client parsers. State when collected: Row says these have no captured body; no later capture was found. An official capture is the direct route. (`research/atlas/meanings.md:77`)
