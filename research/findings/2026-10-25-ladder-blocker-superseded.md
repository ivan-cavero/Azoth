---
id: finding-2026-10-25-ladder-blocker-superseded
date: 2026-10-25
title: The ladder blocker is not the Carrier connection; rung 15 and 17 pass on 1.460
status: superseded
replaced_by: finding-2026-10-26-rung-17-passed-wall-never-bundle
evidence: [decompile, live]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: []
cards: []
runs: []
source: research/atlas/meanings.md:3932-3944
---

## What actually blocks the ladder

**Superseded 2026-10-26** by *Rung 17 is passed, and the wall was never the
bundle*. The Carrier actor game connection is not the live blocker: rung 15
closed itself on 1.460 with no forced gate, and rung 17 reaches `InGame` with the
world rendered. The connection test `[carrier+0xA0] == 2` (getter
`0x145A934A0`) is how rung 15 is left, which is a transport detail, not a message.

What this path still owes is the rung-17 body named just above: the
self-identification record's field order and the meaning of its vector, and the
`server_version` the lab still declares wrong. `STATUS.md` carries the live next
step.
