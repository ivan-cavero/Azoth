---
id: finding-2026-11-02-three-pre-selfident-rungs
date: 2026-11-02
title: The capture sends `0x15d`, `0x40a`, `0x1be` before `0x65c`; this server sent none
status: current
replaced_by:
evidence: [capture, inference]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x1469a5fa0, 0x1469a6050]
cards: [flow.world-entry, flow.world-entry.rung.calendar-connected, flow.world-entry.rung.coatlicue-timing, flow.world-entry.rung.ping]
runs: []
source: research/atlas/meanings.md:1923-1948
---

### The three pre-self-ident rungs, carded and ordered

The capture's first records after the registration answer are `0x15d` (seq
`0x02`), `0x40a` (seq `0x04`), `0x1be` (seq `0x05`) and only then the `0x65c`
self-identification record (seq `0x06`). This server sent none of the three, which
is why they are the prime suspect for the client stalling at
`WaitingForActorGameConnection` (state 15). All three bodies parse end to end from
the committed corpus and round-trip through their generated codecs, so each card
is `confidence: layout` with `measured` fields and `candidate` status:

| Rung | Card | Body | Evidence per field |
| --- | --- | --- | --- |
| `0x15d` | `flow.world-entry.rung.ping` | 8 B: `00 03` + 48-bit tick | 3 of 3 measured; tick `known`, prefix `layout-only` |
| `0x40a` | `flow.world-entry.rung.calendar-connected` | 72 B: tag + 32 B + 36 B | 3 of 3 measured; tag `known`, runs `layout-only` |
| `0x1be` | `flow.world-entry.rung.coatlicue-timing` | 72 B: tag + 32 B + 36 B | 3 of 3 measured; tag `known`, runs `layout-only` |

The names are not guesses: `CalendarConnectedMsg` and
`CoatlicueTimingConfigurationConnectedMsg` are resolved twice (the registration
walk and the contiguous `.rdata` GUID order that the wrappers `0x1469a5fa0` and
`0x1469a6050` `lea`), and `PingMsg` comes from the same type table. What stays
unnamed is what the records *do*: no handler for `0x40a`/`0x1be` has been read, so
their 32-byte run and the shared 36-byte run are carried as fixed runs and the
cards do not claim a meaning for them. The ladder sends the three in the capture's
order, at the reference's pace: the heartbeat first and then about once a second,
the two connected notices once each, 30 ms apart, as `from_captured` requires.
