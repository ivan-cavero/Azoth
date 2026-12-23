---
id: finding-2026-11-09-vtable-slot-roles-corrected
date: 2026-11-09
title: The message-object vtable slots are +0x58 APPLY, +0x60 WRITER, +0x68 READER, not the earlier inverted labels
status: current
replaced_by:
evidence: [decompile]
builds: [30fe6461f929ba44178376a72f0765dc5da28ccba20e5006a60a229babd74033]
wires: []
functions: [0x1408787b0, 0x14087af30, 0x1416bd7c0]
cards: []
runs: []
source: research/atlas/meanings.md:3175-3202
---

## The message-object vtable slots, named the right way round (2026-11-09)

The name-accessor walk gives an object vtable, and that vtable's three interesting slots
were being read backwards in this campaign. The atlas had already settled them on
2026-10-29 for `0xf37` and `0xda2` and the convention is written down there: the MARSHAL
thunk is `0x1414c0730`, whose body is `mov rax,[rdx]; jmp [rax+0x60]`, so

| Slot | What it is |
| --- | --- |
| `+0x58` | **APPLY** - resolves a manager singleton through `FUN_1416bd7c0` and copies the value in. It never touches the stream. |
| `+0x60` | **WRITER** - serializes the object onto the stream, through `stream+0x40` and the write primitives. |
| `+0x68` | **READER** - deserializes the body off the stream, through `FUN_1408787b0` and `FUN_14087af30`. |

The 2026-11-09 batch called `+0x58` the writer and `+0x60` the reader, which is wrong on
both counts: `+0x58` is the apply handler and `+0x60` is the writer. Sixteen cards carried
that inversion and are now corrected, and a scripted audit (`no role word contradicts its
measured slot role`) runs over them so the cards cannot drift back.

**The measured layouts were never affected**, which is why the codecs did not change: every
field order in those cards came from decompiling the `+0x60` function - the writer - and
the `+0x68` reader was decompiled as well and agrees field for field. The mistake was in
the vocabulary, not in the bytes. This is worth stating plainly because it is the kind of
error a sample can never catch: the layout round-trips perfectly either way.

The tell, if a future card needs it: a `+0x58` slot takes **one argument** (the object) and
its body contains no `stream` write; `+0x60` and `+0x68` take `(object, stream)` and
`(object, out, stream)` respectively. Anything else is a different slot.
