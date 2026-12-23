---
id: finding-2026-10-25-5b2-tracked-objectives-name
date: 2026-10-25
title: 0x5b2 is ObjectivesComponentServerFacet_UpdateTrackedObjectives; adjacency had stripped it
status: current
replaced_by:
evidence: [decompile]
builds: []
wires: [0x5b2, 0xa4d]
functions: []
cards: []
runs: []
source: research/atlas/meanings.md:1632-1641
---

### `0x5b2` keeps its original name

`0x5b2` is `ObjectivesComponentServerFacet_UpdateTrackedObjectives` (GUID
`298436a9-06d0-4bda-8dd9-0708b36e7374`). The 2026-10-14 note that stripped this
name was itself the adjacency defect: the string
`ObjectivesComponentServerFacet_UpdateTrackedObjectives` at `.rdata` `0x82547a8`
is followed by two GUIDs, `55a7d1e9-…` (wire `0xa4d`) at `0x82547e0` and
`298436a9-…` at `0x8254808`, and adjacency cannot say which one owns the string.
The registration hook can, and it says `0x5b2`.
