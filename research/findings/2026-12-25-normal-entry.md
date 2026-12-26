---
id: finding-2026-12-25-normal-entry
date: 2026-12-25
title: A normal world entry finishes InGame about 1.4 s after registration and shows the world about 7.1 s later, while ACKing
status: current
replaced_by:
evidence: [live]
builds: [97f17df315aef97bed1303bb9d57330be67e9e0c9e22acb59dde68de837b743c]
wires: []
functions: []
cards: []
runs: [run-20261225-normal-entry]
source: run-20261225-normal-entry
---

Two clean entries (A and B) of the private client into the local Rust server repeated the same protocol timing:

- Registration response to the client `InGame` log line took about 1.3 to 1.4 s.
- `InGame` to the visible world took about 7.09 s; the client kept ACKing the server's periodic state stream
  (7 chunks about every 250 ms) about every 52 ms with no resend. So a stuck `loading_world` happens after
  `InGame`, not before.
- All 55 records of the entry plan were ACKed with no `resent:`; up to 18 were briefly in flight because ACKs
  arrive together about every 104 ms. The 18 in flight and the 1114-byte chunks are normal, not a resend.
- The client logged one non-blocking missing facet (`GridTrackingComponentClientFacet_UpdatePhasing`) in both
  entries.

Next comparison with a stuck entry: record whether client ACKs stop right after `InGame`, which envelopes stay
unacknowledged, and whether the earlier "22 reliable records" are the same.
