---
id: finding-2026-10-26-field-offset-trap
date: 2026-10-26
title: Field trap: an offset must be constant per segment and differ between segments; keys show no separating byte
status: current
replaced_by:
evidence: [capture, inference]
builds: []
wires: []
functions: []
cards: []
runs: []
source: research/atlas/meanings.md:2945-2958
---

### The trap, written down because it cost a pass

An offset is only a candidate field when it is **constant inside every segment and differs
between them**. Applying that rule strictly to the 20 windows that share the modal
`(283, 91)` shape yields **9** offsets — and all 9 differ only for `idle-before`, the first
window, which is a position drift at the start of the run. Zero of them separate the keys.
That is the honest answer for key-driven input: at this level of the protocol, pressing
`q` or `tab` is **not** distinguishable in the idle body. Whatever distinguishes them is
either in the 15-byte UI block or in the encoding of the record, not in a per-key byte.

A second trap, in the same family: a `0xa39` payload has its type marker at offset **24**,
not 0, because the client wraps it in its own container. Reading only offset 0 reports
zero records for a type that is present 20 times.
