---
id: finding-2026-10-26-interaction-contract-per-surface
date: 2026-10-26
title: The interaction contract derives each UI surface's requests from the client binary, not guesswork
status: current
replaced_by:
evidence: [live, static-data, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: []
cards: []
runs: []
source: research/atlas/meanings.md:2022-2038
---

## The interaction contract: what the client asks for, per surface

Measured 2026-10-26 on build `30fe6461…` (1.460.6033.6024067), live, in world, with
the player possessed. Evidence: `.azoth/tmp/segments-interact.json` and
`.azoth/tmp/segments-panels.json` (the labelled plans),
`research/derived/interact-segments.json` and `research/derived/panels-segments.json`
(per-window type counts), `research/derived/interact-field-map.json` (the byte map), and
`research/derived/input-contract.json` (the client's own bindings and message families).

This section exists because "what does the client expect" was being asked with two wrong
instruments. `field-differential --segments` asks *which byte offset changed*, and on a
live session motion dominates every answer. A hand-curated list of surfaces asks *what I
think the game contains*, and the first version of that list missed the map, the journal,
the social panel, guilds, season rewards, tokens, emotes, the warboard, raids, equipment
sets, fishing and housing. The client already knows its own surfaces; both instruments
below derive from the binary instead of guessing.
