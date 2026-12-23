---
id: finding-2026-10-25-identity-block-and-tag
date: 2026-10-25
title: `0x40a`, `0x1be` and `0x65c` share a 36-byte block and the same `58 61 78 14` tag
status: current
replaced_by:
evidence: [capture, inference]
builds: []
wires: []
functions: []
cards: []
runs: []
source: research/atlas/meanings.md:1886-1902
---

### The 36-byte identity block and the `58 61 78 14` tag

`0x40a` and `0x1be` are both 76 bytes and differ only in their first 40; bytes
40..76 are **byte-identical**, and the same 36 bytes appear inside `0x65c` at
offset 57. The layout is the same in all three:

```
[4-byte tag 58 61 78 14][32 bytes][36-byte shared block]
```

`0x40a`: tag at 4, block at 40. `0x1be`: tag at 4, block at 40. `0x65c`: tag at
21, block at 57. The 36-byte block is
`cb d4 a1 8a 40 42 c7 ee a4 62 98 c7 49 9b a8 26 ef 53 39 aa 29 70 e2 83 fc f3
4b 6f 8f 07 86 d6 8b f3 ae 45`, and the tag is the same 4 bytes in all three. A
private server that echoes a captured record keeps these consistent for free; one
that composes messages has to know what they are, and nobody does yet.
