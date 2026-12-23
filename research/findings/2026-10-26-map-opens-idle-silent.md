---
id: finding-2026-10-26-map-opens-idle-silent
date: 2026-10-26
title: The map renders fully and sends nothing idle, yet its family carries 105 client→server messages
status: current
replaced_by:
evidence: [live, capture, static-data]
builds: []
wires: []
functions: []
cards: []
runs: []
source: research/atlas/meanings.md:2184-2202
---

### The map opens, draws, and — while idle — asks for nothing

This had to be checked before "none" could be reported, because a key that misses and a
panel with nothing to ask look identical in a log. Measured: pressing `m` renders the
complete town map with its legend, icons and filters, and the client emits **no message at
all** in that window.

That is not evidence the map is local. The map's *geometry* is local — it is drawn from
world state the replay already delivered — but the map's *contents* are not: the family
behind it carries **105** client→server messages, including
`TerritoryInteractorComponentServerFacet` (43), `TerritoryDetectorComponentServerFacet`,
and `GroupsComponentServerFacet_RequestPing` `0x967` / `RequestTargetPing` `0xda2` for the
party marks. And the log proves the client speaks them: `AttemptTerritoryUnlock` `0x8f9`
and `AttemptTerritoryExit` `0x1910` were both sent in earlier sessions on this machine.

The reading that survives both measurements: **the map draws from replicated state and
asks for updates on the events it cares about.** A server needs to deliver the world state
and to answer the territory and party-mark messages; it does not need a "get map" endpoint.
