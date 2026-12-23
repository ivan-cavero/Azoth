---
id: finding-2026-10-26-keys-arrive-ui-works
date: 2026-10-26
title: Keys reach the client and local UI works with no server round-trip
status: current
replaced_by:
evidence: [live]
builds: []
wires: []
functions: []
cards: []
runs: []
source: research/atlas/meanings.md:2272-2293
---

### The keys DO arrive, and the UI DOES work

This had to be ruled out before any negative above could be written, because "no traffic"
and "the harness pressed into the void" look identical in a log.

| Check | Result |
| --- | --- |
| `bmp-diff` before/after `tab` | **78.22% of pixels changed**, motion ratio 0.99x |
| the inventory panel | renders, item grid populated from the replay |
| a click on a gem | opens its tooltip with `Soltar`/`Dividir`/`Enlazar al chat` |
| a double-click on the weapons row | no visible change, no typed message |
| the character panel | renders **239 attribute points available**, with `+` buttons per attribute |
| a click on a `+` | no counter change, no typed message |
| `m` | renders the full town map, no typed message |

So: the window takes focus, `SendInput` scan codes reach it, panels open, and local UI works
with **no server round-trip at all**. Equipping and spending a point emitted nothing and
changed nothing — consistent with both being server-confirmed, but that is the
**hypothesis**, not the measurement. The measurement is "no typed request, and no visible
change from a click at that coordinate"; whether the click landed on the `+` is not proven,
so the attribute result is recorded as **partial**, not measured.
